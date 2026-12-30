mod child;
mod process;
mod protocol;

use anyhow::{Context, Result};
use protocol::{Command, Message};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use taprelay_core::{
    command::{CommandPhase, QueuedCommand},
    hid::Profile,
    passthrough::{InputLink, MAX_INPUT_AGE, Packet},
    ports::BackendError,
    state::{Snapshot, Target, TransportActivity},
};
use tokio::sync::{oneshot, watch};

pub use child::run as run_child;

const NATIVE_STALL_TIMEOUT: Duration = Duration::from_secs(30);
const PROGRESS_INTERVAL: Duration = Duration::from_secs(1);

enum Control {
    Select(Option<String>),
    Pair(String),
    Refresh,
    Restart,
    Resume,
    Send(QueuedCommand, oneshot::Sender<Result<(), BackendError>>),
}

pub struct Handle {
    commands: mpsc::SyncSender<Control>,
    state: watch::Receiver<Snapshot>,
    link: InputLink,
    revision: Arc<AtomicU64>,
    invalidation: Arc<AtomicU64>,
    stopping: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<Result<(), Unstopped>>>,
    unconfirmed: Option<Box<dyn WorkerProcess>>,
}

struct Unstopped {
    process: Box<dyn WorkerProcess>,
    error: anyhow::Error,
}

fn retire_generation(revision: &AtomicU64, generation: u64) -> bool {
    revision
        .compare_exchange(
            generation,
            generation + 1,
            Ordering::AcqRel,
            Ordering::Acquire,
        )
        .is_ok()
}

impl Handle {
    pub fn start(remembered: Option<Target>) -> Result<Self> {
        Self::start_with(remembered, process::Native)
    }

    fn start_with<E: Execution>(remembered: Option<Target>, execution: E) -> Result<Self> {
        let revision = Arc::new(AtomicU64::new(1));
        let invalidation = Arc::new(AtomicU64::new(0));
        let (link, input) = InputLink::channel(revision.clone());
        let (commands, control) = mpsc::sync_channel(16);
        let (updates, state) = watch::channel(Snapshot::default());
        let stopping = Arc::new(AtomicBool::new(false));
        let mut supervisor = Supervisor {
            execution,
            process: None,
            control,
            input,
            updates: updates.clone(),
            link: link.clone(),
            revision: revision.clone(),
            invalidation: invalidation.clone(),
            stopping: stopping.clone(),
            profile: Profile::MediaOnly,
            mapping_fallback: false,
            publish: true,
            selected: None,
            remembered,
            snapshot: Snapshot::default(),
            native_generation: None,
            native_selected: None,
            pairing: None,
            blocked_native: None,
            arm: None,
            armed: false,
            capture_request: 0,
            switching_since: None,
            native_progress: 0,
            progress_since: None,
            pending: BTreeMap::new(),
            next_id: 0,
        };
        let worker = thread::Builder::new()
            .name("taprelay-bluetooth-supervisor".into())
            .spawn(move || {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| supervisor.run()))
                    .unwrap_or_else(|_| {
                        supervisor.finish(Err(anyhow::anyhow!("Bluetooth supervisor panicked")))
                    })
            })?;
        link.set_worker(worker.thread().clone());
        Ok(Self {
            commands,
            state,
            link,
            revision,
            invalidation,
            stopping,
            worker: Some(worker),
            unconfirmed: None,
        })
    }

    fn request(&self, command: Control) -> Result<()> {
        if let Err(error) = self.commands.try_send(command) {
            let message = "Bluetooth supervisor queue unavailable";
            if let mpsc::TrySendError::Full(Control::Send(command, reply)) = error
                && command.phase == CommandPhase::Release
            {
                self.invalidate_generation(command.generation);
                let _ = reply.send(Err(BackendError::Unavailable(message.into())));
                return Ok(());
            }
            anyhow::bail!(message);
        }
        self.link.wake();
        Ok(())
    }

    fn invalidate_generation(&self, generation: u64) {
        // Reserve invalidation outside the bounded queue. Reporting a rejected
        // release via its receipt keeps runtime from invalidating a second time.
        if retire_generation(&self.revision, generation) {
            self.link.end();
            self.schedule_invalidation(generation + 1);
        }
    }

    fn schedule_invalidation(&self, generation: u64) {
        self.invalidation.fetch_max(generation, Ordering::Release);
        self.link.wake();
    }

    fn change(&self, command: Control) -> Result<u64> {
        self.link.end();
        let generation = self.revision.fetch_add(1, Ordering::AcqRel) + 1;
        if let Err(error) = self.request(command) {
            // The previous session is retired even if its replacement cannot be queued.
            self.schedule_invalidation(generation);
            return Err(error);
        }
        Ok(generation)
    }
}

impl crate::platform::Transport for Handle {
    fn stop_and_wait(&mut self) -> Result<()> {
        if let Some(process) = &mut self.unconfirmed {
            process.stop()?;
            self.unconfirmed.take();
            return Ok(());
        }
        self.link.end();
        self.stopping.store(true, Ordering::Release);
        self.link.wake();
        let worker = self
            .worker
            .as_ref()
            .context("No Bluetooth supervisor to confirm shutdown")?;
        let until = Instant::now() + Duration::from_secs(3);
        while !worker.is_finished() {
            anyhow::ensure!(
                Instant::now() < until,
                "Bluetooth service owner has not stopped"
            );
            thread::sleep(Duration::from_millis(5));
        }
        match self
            .worker
            .take()
            .unwrap()
            .join()
            .map_err(|_| anyhow::anyhow!("Bluetooth supervisor panicked"))?
        {
            Ok(()) => Ok(()),
            Err(Unstopped { process, error }) => {
                self.unconfirmed = Some(process);
                Err(error)
            }
        }
    }
    fn input_link(&self) -> Option<InputLink> {
        Some(self.link.clone())
    }
    fn snapshot(&mut self) -> Option<Snapshot> {
        match self.state.has_changed() {
            Ok(false) => None,
            Ok(true) => Some(self.state.borrow_and_update().clone()),
            Err(_) => {
                // A closed watch can still contain an unread terminal error.
                let mut last = self.state.borrow_and_update().clone();
                taprelay_core::devices::revoke_session(&mut last);
                last.service = false;
                last.broadcasting = false;
                last.last_error
                    .get_or_insert_with(|| "Bluetooth worker stopped; retry to restart".into());
                Some(last)
            }
        }
    }
    fn is_finished(&self) -> bool {
        self.worker
            .as_ref()
            .is_none_or(|worker| worker.is_finished())
    }
    fn refresh(&self) -> Result<()> {
        self.request(Control::Refresh)
    }
    fn restart(&self) -> Result<u64> {
        self.change(Control::Restart)
    }
    fn resume(&self) -> Result<u64> {
        self.change(Control::Resume)
    }
    fn select(&self, id: String) -> Result<u64> {
        self.change(Control::Select(Some(id)))
    }
    fn pair(&self, id: String) -> Result<()> {
        self.request(Control::Pair(id))
    }
    fn disconnect(&self) -> Result<u64> {
        self.change(Control::Select(None))
    }
    fn invalidate(&self) {
        let state = self.state.borrow();
        if state.ready || self.link.ready() || self.link.epoch() != 0 {
            self.invalidate_generation(state.generation);
        }
    }
    fn send(&self, command: QueuedCommand) -> Result<oneshot::Receiver<Result<(), BackendError>>> {
        let (reply, result) = oneshot::channel();
        self.request(Control::Send(command, reply))?;
        Ok(result)
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.link.end();
        self.stopping.store(true, Ordering::Release);
        self.link.wake();
        if let Some(worker) = self.worker.take() {
            let until = Instant::now() + Duration::from_secs(2);
            while !worker.is_finished() && Instant::now() < until {
                thread::sleep(Duration::from_millis(5));
            }
            if worker.is_finished() {
                let _ = worker.join();
            }
        }
    }
}

struct Pending {
    generation: u64,
    phase: CommandPhase,
    created: Instant,
    reply: oneshot::Sender<Result<(), BackendError>>,
}

trait WorkerProcess: Send {
    fn send(&self, command: Command) -> Result<()>;
    fn receive(&self) -> Result<Option<Message>>;
    fn check(&mut self) -> Result<()>;
    fn stop(&mut self) -> Result<()>;
}

trait Execution: Send + 'static {
    type Worker: WorkerProcess + 'static;
    #[cfg(target_os = "macos")]
    fn live_profile_switch(&self) -> bool {
        false
    }
    fn start(&mut self, initial: Command) -> Result<Self::Worker>;
    fn now(&self) -> Instant;
    fn wait(&mut self, duration: Duration);
}

struct Supervisor<E: Execution> {
    execution: E,
    process: Option<E::Worker>,
    control: mpsc::Receiver<Control>,
    input: mpsc::Receiver<Packet>,
    updates: watch::Sender<Snapshot>,
    link: InputLink,
    revision: Arc<AtomicU64>,
    invalidation: Arc<AtomicU64>,
    stopping: Arc<AtomicBool>,
    profile: Profile,
    mapping_fallback: bool,
    publish: bool,
    selected: Option<String>,
    remembered: Option<Target>,
    snapshot: Snapshot,
    native_generation: Option<u64>,
    native_selected: Option<String>,
    pairing: Option<(Target, Instant)>,
    blocked_native: Option<u64>,
    arm: Option<(u64, u64)>,
    armed: bool,
    capture_request: u64,
    switching_since: Option<Instant>,
    native_progress: u64,
    progress_since: Option<Instant>,
    pending: BTreeMap<u64, Pending>,
    next_id: u64,
}

impl<E: Execution> Supervisor<E> {
    fn run(&mut self) -> Result<(), Unstopped> {
        let result = self.run_loop();
        self.finish(result)
    }

    fn finish(&mut self, result: Result<()>) -> Result<(), Unstopped> {
        self.link.disconnect();
        self.link.set_profile_available(false);
        for (_, pending) in std::mem::take(&mut self.pending) {
            let _ = pending.reply.send(Err(BackendError::Stale));
        }
        while let Ok(command) = self.control.try_recv() {
            if let Control::Send(_, reply) = command {
                let _ = reply.send(Err(BackendError::Stale));
            }
        }
        taprelay_core::devices::revoke_session(&mut self.snapshot);
        self.switching_since = None;
        self.snapshot.service = false;
        self.snapshot.broadcasting = false;
        self.publish_snapshot();
        let stopped = self.process.take().map_or(Ok(()), |mut worker| {
            worker.stop().map_err(|error| Unstopped {
                process: Box::new(worker),
                error,
            })
        });
        if let Some(error) = stopped
            .as_ref()
            .err()
            .map(|s| &s.error)
            .or(result.as_ref().err())
        {
            let message = format!("{error:#}");
            tracing::error!(%message, "Bluetooth supervisor stopped");
            self.link.fail(message.clone());
            self.snapshot.last_error = Some(message);
            self.publish_snapshot();
        }
        stopped
    }

    fn run_loop(&mut self) -> Result<()> {
        self.replace_worker(Profile::MediaOnly, true)?;
        while !self.stopping.load(Ordering::Acquire) {
            if let Err(error) = self.step() {
                if self.stopping.load(Ordering::Acquire) {
                    break;
                }
                if self.profile == Profile::Full {
                    self.mapping_fallback =
                        self.switching_since.is_some() && self.link.mapping_epoch() != 0;
                    self.link.disconnect();
                    self.link.fail(format!("Passthrough stopped: {error:#}"));
                    self.replace_worker(Profile::MediaOnly, self.publish)?;
                } else {
                    return Err(error);
                }
            }
            let wait = if self.profile == Profile::Full
                || self.pairing.is_some()
                || self.switching_since.is_some()
                || !self.pending.is_empty()
            {
                Duration::from_millis(5)
            } else {
                // Commands, input, IPC replies and pipe failures unpark the supervisor.
                self.progress_since.map_or(PROGRESS_INTERVAL, |since| {
                    (since + NATIVE_STALL_TIMEOUT)
                        .saturating_duration_since(self.execution.now())
                        .min(PROGRESS_INTERVAL)
                })
            };
            self.execution.wait(wait);
        }
        Ok(())
    }

    fn worker(&self) -> Result<&E::Worker> {
        self.process
            .as_ref()
            .context("Bluetooth worker unavailable")
    }

    fn replace_worker(&mut self, profile: Profile, publish: bool) -> Result<()> {
        let initial = self.initial_command(profile, publish);
        if let Command::Init { remembered, .. } = &initial {
            // Preserve recovery intent even if the next owner stalls before discovery.
            self.remembered = remembered.clone();
        }
        let replacing = self.process.is_some();
        self.link.suspend();
        self.link.set_profile_available(false);
        self.revision.fetch_add(1, Ordering::AcqRel);
        self.profile = profile;
        self.publish = publish;
        self.native_generation = None;
        self.native_selected = None;
        self.native_progress = 0;
        self.progress_since = Some(self.execution.now());
        self.blocked_native = None;
        self.arm = None;
        self.armed = false;
        self.capture_request = if profile == Profile::Full {
            self.link.profile_request()
        } else {
            0
        };
        self.switching_since = (replacing && publish).then(|| self.execution.now());
        for (_, pending) in std::mem::take(&mut self.pending) {
            let _ = pending.reply.send(Err(BackendError::Stale));
        }
        self.snapshot.selected = self.selected.clone();
        self.snapshot.ready = false;
        self.snapshot.service = false;
        self.snapshot.broadcasting = false;
        self.snapshot.service_paused = !publish;
        self.snapshot.activity = if publish {
            TransportActivity::Publishing
        } else {
            TransportActivity::Idle
        };
        self.snapshot.last_error = None;
        self.publish_snapshot();
        if let Some(worker) = self.process.as_mut() {
            worker.stop()?;
        }
        self.process = None;
        if self.stopping.load(Ordering::Acquire) {
            return Ok(());
        }
        self.process = Some(self.execution.start(initial)?);
        Ok(())
    }

    fn change_profile(&mut self, profile: Profile) -> Result<()> {
        #[cfg(target_os = "macos")]
        if self.execution.live_profile_switch() && self.native_generation.is_some() {
            // macOS keeps one Full service schema. Only retire input admission
            // and re-arm a fresh generation; keep advertising and subscriptions.
            self.link.suspend();
            self.link.set_profile_available(false);
            self.revision.fetch_add(1, Ordering::AcqRel);
            self.blocked_native = self.native_generation;
            self.profile = profile;
            self.capture_request = if profile == Profile::Full {
                self.link.profile_request()
            } else {
                0
            };
            self.arm = None;
            self.armed = false;
            self.snapshot.ready = false;
            self.switching_since = Some(self.execution.now());
            for (_, pending) in std::mem::take(&mut self.pending) {
                let _ = pending.reply.send(Err(BackendError::Stale));
            }
            self.worker()?.send(Command::SetProfile(profile))?;
            self.publish_snapshot();
            return Ok(());
        }
        self.replace_worker(profile, self.publish)
    }

    fn initial_command(&self, profile: Profile, publish: bool) -> Command {
        let target = publish
            .then(|| {
                self.snapshot
                    .targets
                    .iter()
                    .find(|target| {
                        self.selected
                            .as_ref()
                            .is_some_and(|id| target.matches_id(id))
                    })
                    .or_else(|| {
                        self.remembered.as_ref().filter(|target| {
                            self.selected
                                .as_ref()
                                .is_some_and(|id| target.matches_id(id))
                        })
                    })
                    .cloned()
            })
            .flatten();
        Command::Init {
            profile,
            publish,
            selected: if target.is_some() {
                None
            } else {
                self.selected.clone()
            },
            remembered: target.or_else(|| self.remembered.clone()),
        }
    }

    fn publish_snapshot(&mut self) {
        self.snapshot.generation = self.revision.load(Ordering::Acquire);
        self.snapshot.hid_profile = self.profile;
        self.snapshot.profile_switching = self.switching_since.is_some();
        self.link.set_profile_available(
            self.publish
                && self.selected.is_some()
                && self.snapshot.ready
                && self.switching_since.is_none(),
        );
        if *self.updates.borrow() != self.snapshot {
            self.updates.send_replace(self.snapshot.clone());
        }
    }

    fn step(&mut self) -> Result<()> {
        let invalidation = self.invalidation.swap(0, Ordering::AcqRel);
        if invalidation != 0 && invalidation == self.revision.load(Ordering::Acquire) {
            self.invalidate_session()?;
        }
        for _ in 0..16 {
            match self.control.try_recv() {
                Ok(command) => self.control(command)?,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.stopping.store(true, Ordering::Release);
                    return Ok(());
                }
            }
        }
        let desired = self.desired_profile();
        if desired != self.profile
            || (desired == Profile::Full && self.capture_request != self.link.profile_request())
        {
            self.change_profile(desired)?;
        }
        for _ in 0..128 {
            let Some(message) = self.worker()?.receive()? else {
                break;
            };
            self.message(message)?;
        }
        self.process
            .as_mut()
            .context("Bluetooth worker unavailable")?
            .check()?;
        // Mappings retain the armed profile after whole-device capture ends.
        // Reopen packet admission without automatically capturing local input.
        if self.armed && self.link.mapping_epoch() != 0 {
            self.link.set_ready(self.revision.load(Ordering::Acquire));
        }
        if self.pairing.as_ref().is_some_and(|(_, since)| {
            self.execution.now().saturating_duration_since(*since) >= Duration::from_secs(30)
        }) {
            self.pairing = None;
            self.link.fail(
                "Pairing target was not found after restarting Bluetooth; refresh and try again",
            );
        }
        if self.switching_since.is_some_and(|since| {
            self.execution.now().saturating_duration_since(since) >= Duration::from_secs(30)
        }) {
            if self.profile == Profile::Full {
                anyhow::bail!("Receiver did not subscribe to keyboard and mouse within 30 seconds");
            }
            self.switching_since = None;
            self.snapshot.last_error =
                Some("Receiver did not reconnect within 30 seconds; connect again".into());
            self.publish_snapshot();
        }
        // IPC and GATT callbacks can stay responsive while a native join is stuck.
        // Only progress from the native control loop proves that it can recover.
        if self.progress_since.is_some_and(|since| {
            self.execution.now().saturating_duration_since(since) >= NATIVE_STALL_TIMEOUT
        }) {
            tracing::warn!(activity = ?self.snapshot.activity, profile = ?self.profile,
                "Native Bluetooth control loop stalled; replacing service owner");
            self.link.disconnect();
            self.link
                .fail("Bluetooth stopped responding; reconnecting automatically");
            self.replace_worker(Profile::MediaOnly, self.publish)?;
            return Ok(());
        }
        for _ in 0..256 {
            let Ok(packet) = self.input.try_recv() else {
                break;
            };
            if !self.link.accepts(&packet) || !self.armed {
                continue;
            }
            if self
                .execution
                .now()
                .saturating_duration_since(packet.captured)
                > MAX_INPUT_AGE
            {
                anyhow::bail!("Passthrough queue exceeded 250 ms");
            }
            self.worker()?.send(Command::Input {
                generation: self
                    .native_generation
                    .context("Missing Bluetooth generation")?,
                captured_ms: protocol::captured_ms(packet.captured),
                event: packet.event,
                mouse_percent: self.link.mouse_percent(),
                mouse_report_rate: self.link.mouse_report_rate(),
                reverse_scroll: self.link.reverse_scroll(),
            })?;
        }
        let expired: Vec<_> = self
            .pending
            .iter()
            .filter(|(_, pending)| {
                self.execution
                    .now()
                    .saturating_duration_since(pending.created)
                    >= Duration::from_secs(2)
            })
            .map(|(id, _)| *id)
            .collect();
        for id in expired {
            if let Some(pending) = self.pending.remove(&id) {
                self.complete_media(pending, Err(BackendError::TimedOut))?;
            }
        }
        Ok(())
    }

    fn desired_profile(&mut self) -> Profile {
        // Runtime reasserts enabled mappings on every tick. Retry a failed
        // subscription only on a new capture request or receiver selection.
        if self.link.capture_requested() {
            self.mapping_fallback = false;
        }
        if self.publish
            && self.selected.is_some()
            && !self.mapping_fallback
            && self.link.profile_requested()
        {
            Profile::Full
        } else {
            Profile::MediaOnly
        }
    }

    fn invalidate_session(&mut self) -> Result<()> {
        self.link.end();
        self.arm = None;
        self.armed = false;
        self.blocked_native = self.native_generation;
        self.snapshot.ready = false;
        self.worker()?.send(Command::Invalidate)?;
        self.publish_snapshot();
        Ok(())
    }

    fn complete_media(&mut self, pending: Pending, result: Result<(), BackendError>) -> Result<()> {
        let reset = pending.phase == CommandPhase::Release && result.is_err();
        let current = if reset {
            retire_generation(&self.revision, pending.generation)
        } else {
            pending.generation == self.revision.load(Ordering::Acquire)
        };
        if !current {
            let _ = pending.reply.send(Err(BackendError::Stale));
            return Ok(());
        }
        let _ = pending.reply.send(result);
        if reset {
            self.invalidate_session()?;
        }
        Ok(())
    }

    fn control(&mut self, command: Control) -> Result<()> {
        match command {
            Control::Select(selected) => {
                self.link.end();
                self.mapping_fallback = false;
                self.remembered = None;
                self.pairing = None;
                self.selected = selected;
                self.replace_worker(Profile::MediaOnly, self.selected.is_some())?;
            }
            Control::Restart => {
                self.link.end();
                self.mapping_fallback = false;
                self.remembered = None;
                self.pairing = None;
                self.selected = None;
                self.replace_worker(Profile::MediaOnly, true)?;
            }
            Control::Resume => {
                self.link.end();
                self.pairing = None;
                self.replace_worker(Profile::MediaOnly, self.publish)?;
            }
            Control::Refresh => self.worker()?.send(Command::Refresh)?,
            Control::Pair(id) => {
                let target = self
                    .snapshot
                    .targets
                    .iter()
                    .find(|target| target.matches_id(&id))
                    .cloned()
                    .unwrap_or(Target {
                        id,
                        ..Default::default()
                    });
                if self.native_generation.is_some() {
                    self.worker()?.send(Command::Pair(target.id))?;
                } else {
                    self.pairing = Some((target, self.execution.now()));
                }
            }
            Control::Send(command, reply) => {
                if command.generation != self.revision.load(Ordering::Acquire)
                    || !self.snapshot.ready
                    || self.switching_since.is_some()
                    || self.selected.as_deref() != Some(&command.target)
                {
                    let _ = reply.send(Err(BackendError::Stale));
                    return Ok(());
                }
                let pending = Pending {
                    generation: command.generation,
                    phase: command.phase,
                    created: self.execution.now(),
                    reply,
                };
                if self.pending.len() >= 32 {
                    return self.complete_media(pending, Err(BackendError::Stale));
                }
                self.next_id = self.next_id.wrapping_add(1);
                let sent = self.worker()?.send(Command::Media {
                    id: self.next_id,
                    generation: self
                        .native_generation
                        .context("Missing Bluetooth generation")?,
                    captured_ms: protocol::captured_ms(command.created),
                    target: self
                        .native_selected
                        .clone()
                        .context("Missing native Bluetooth target")?,
                    action: command.action,
                    down: command.phase == CommandPhase::Press,
                });
                if let Err(error) = sent {
                    let _ = pending
                        .reply
                        .send(Err(BackendError::Unavailable(error.to_string())));
                    return Err(error);
                }
                self.pending.insert(self.next_id, pending);
            }
        }
        Ok(())
    }

    fn message(&mut self, message: Message) -> Result<()> {
        match message {
            Message::NativeProgress(sequence) => {
                if sequence > self.native_progress {
                    self.native_progress = sequence;
                    self.progress_since = Some(self.execution.now());
                }
            }
            Message::Status {
                mut state,
                input_available,
            } => {
                // A cancelled in-place switch may still have a newer status
                // in flight for the previous routing mode. Do not arm it or
                // publish it as readiness for the current request.
                #[cfg(target_os = "macos")]
                if self.execution.live_profile_switch() && state.hid_profile != self.profile {
                    return Ok(());
                }
                let generation = state.generation;
                if self
                    .native_generation
                    .is_some_and(|current| generation < current)
                {
                    return Ok(());
                }
                self.native_selected = state.selected.clone();
                if let Some((wanted, _)) = &self.pairing
                    && let Some(target) = state
                        .targets
                        .iter()
                        .find(|target| target.same_device(wanted))
                {
                    self.worker()?.send(Command::Pair(target.id.clone()))?;
                    self.pairing = None;
                }
                if state.adapter_state == taprelay_core::devices::AdapterState::Unknown {
                    state.adapter_state = self.snapshot.adapter_state;
                    state.adapter = self.snapshot.adapter;
                    state.peripheral = self.snapshot.peripheral;
                }
                if self.native_generation != Some(generation) {
                    if self.link.epoch() != 0 {
                        self.link.disconnect();
                    } else {
                        self.link.suspend();
                    }
                    self.native_generation = Some(generation);
                    self.arm = None;
                    self.armed = false;
                    self.revision.fetch_add(1, Ordering::AcqRel);
                }
                if self.blocked_native == Some(generation) {
                    state.ready = false;
                } else {
                    self.blocked_native = None;
                }
                if self.selected.is_none() && self.remembered.is_some() && state.selected.is_some()
                {
                    self.selected = state.selected.clone();
                }
                if let (Some(selected), Some(native)) = (&self.selected, &self.native_selected)
                    && selected != native
                    && let Some(target) = state
                        .targets
                        .iter_mut()
                        .find(|target| target.matches_id(native))
                    && !target.matches_id(selected)
                {
                    target.aliases.push(selected.clone());
                }
                if self.selected.is_some() {
                    state.selected = self.selected.clone();
                }
                if !self.publish {
                    state.peripheral = self.snapshot.peripheral;
                }
                if self.armed && !input_available {
                    self.link.disconnect();
                    self.armed = false;
                }
                if self.profile == Profile::Full
                    && state.ready
                    && input_available
                    && self.link.profile_requested()
                    && self.capture_request == self.link.profile_request()
                    && !self.armed
                    && self.arm.is_none()
                {
                    self.worker()?.send(Command::Arm { generation })?;
                    self.arm = Some((generation, self.revision.load(Ordering::Acquire)));
                }
                if self.profile == Profile::MediaOnly
                    && (state.ready
                        || (self.selected.is_none() && state.service && state.broadcasting))
                {
                    self.switching_since = None;
                }
                self.snapshot = *state;
                self.publish_snapshot();
            }
            Message::Armed {
                generation,
                accepted,
            } => {
                if self.arm == Some((generation, self.revision.load(Ordering::Acquire))) {
                    self.arm = None;
                    if accepted
                        && self.link.profile_requested()
                        && self.capture_request == self.link.profile_request()
                    {
                        self.armed = true;
                        self.link.set_ready(self.revision.load(Ordering::Acquire));
                        self.switching_since = None;
                        self.publish_snapshot();
                    }
                }
            }
            Message::Reply { id, result } => {
                if let Some(pending) = self.pending.remove(&id) {
                    self.complete_media(pending, result.map_err(Into::into))?;
                }
            }
            Message::Failure(error) => self.link.fail(error),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
