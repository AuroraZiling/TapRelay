use super::*;
use crate::platform::Transport;
use std::{collections::VecDeque, sync::Mutex};
use taprelay_core::{command::MediaCommand, passthrough::Event};

#[test]
fn closed_watch_preserves_terminal_error_and_revokes_ready() {
    let (tx, state) = watch::channel(Snapshot::default());
    let revision = Arc::new(AtomicU64::new(1));
    let (link, _input) = InputLink::channel(revision.clone());
    let (commands, _control) = mpsc::sync_channel(1);
    let mut handle = Handle {
        commands,
        state,
        link,
        revision,
        invalidation: Arc::new(AtomicU64::new(0)),
        stopping: Arc::new(AtomicBool::new(false)),
        worker: None,
        unconfirmed: None,
    };
    tx.send_replace(Snapshot {
        ready: true,
        selected: Some("old-receiver".into()),
        service: true,
        broadcasting: true,
        last_error: Some("Apartment failed".into()),
        ..Default::default()
    });
    drop(tx);
    let state = handle.snapshot().unwrap();
    assert_eq!(state.last_error.as_deref(), Some("Apartment failed"));
    assert!(!state.ready && !state.service && !state.broadcasting);
    assert!(state.selected.is_none() && state.selected_target().is_none());
}

#[derive(Debug)]
enum Call {
    Start(usize, Command),
    Send(usize, Command),
    Stop(usize),
}

#[derive(Default)]
struct ScriptWorker {
    incoming: VecDeque<Message>,
    crash: bool,
    backpressure: bool,
    stop_error: bool,
    before_stop: Option<Box<dyn FnOnce() + Send>>,
}

struct ScriptState {
    now: Instant,
    on_clock_read: Option<Box<dyn FnOnce() + Send>>,
    wait: Duration,
    workers: Vec<ScriptWorker>,
    calls: Vec<Call>,
    fail_start: bool,
    #[cfg(target_os = "macos")]
    live_profile: bool,
}

struct Script {
    state: Arc<Mutex<ScriptState>>,
    arrived: mpsc::SyncSender<()>,
    resume: mpsc::Receiver<Duration>,
}

struct ScriptProcess {
    id: usize,
    state: Arc<Mutex<ScriptState>>,
}

impl Execution for Script {
    type Worker = ScriptProcess;

    #[cfg(target_os = "macos")]
    fn live_profile_switch(&self) -> bool {
        self.state.lock().unwrap().live_profile
    }

    fn start(&mut self, initial: Command) -> Result<ScriptProcess> {
        let mut state = self.state.lock().unwrap();
        if std::mem::take(&mut state.fail_start) {
            anyhow::bail!("scripted start failure");
        }
        let id = state.workers.len();
        state.calls.push(Call::Start(id, initial));
        state.workers.push(ScriptWorker::default());
        Ok(ScriptProcess {
            id,
            state: self.state.clone(),
        })
    }

    fn now(&self) -> Instant {
        let mut state = self.state.lock().unwrap();
        if let Some(callback) = state.on_clock_read.take() {
            callback();
        }
        state.now
    }

    fn wait(&mut self, duration: Duration) {
        self.state.lock().unwrap().wait = duration;
        self.arrived.send(()).unwrap();
        let elapsed = self
            .resume
            .recv_timeout(Duration::from_secs(10))
            .expect("test did not advance supervisor");
        self.state.lock().unwrap().now += elapsed;
    }
}

impl WorkerProcess for ScriptProcess {
    fn send(&self, command: Command) -> Result<()> {
        let mut state = self.state.lock().unwrap();
        anyhow::ensure!(!state.workers[self.id].backpressure, "scripted queue full");
        state.calls.push(Call::Send(self.id, command));
        Ok(())
    }

    fn receive(&self) -> Result<Option<Message>> {
        Ok(self.state.lock().unwrap().workers[self.id]
            .incoming
            .pop_front())
    }

    fn check(&mut self) -> Result<()> {
        anyhow::ensure!(
            !self.state.lock().unwrap().workers[self.id].crash,
            "scripted process exited"
        );
        Ok(())
    }

    fn stop(&mut self) -> Result<()> {
        let callback = self.state.lock().unwrap().workers[self.id]
            .before_stop
            .take();
        if let Some(callback) = callback {
            callback();
        }
        let mut state = self.state.lock().unwrap();
        state.calls.push(Call::Stop(self.id));
        anyhow::ensure!(!state.workers[self.id].stop_error, "scripted stop failure");
        Ok(())
    }
}

struct Harness {
    handle: Handle,
    state: Arc<Mutex<ScriptState>>,
    arrived: mpsc::Receiver<()>,
    resume: mpsc::SyncSender<Duration>,
}

impl Harness {
    fn build(fail_start: bool) -> Self {
        Self::build_with_target(fail_start, None)
    }

    fn build_with_target(fail_start: bool, remembered: Option<Target>) -> Self {
        let state = Arc::new(Mutex::new(ScriptState {
            now: Instant::now(),
            on_clock_read: None,
            wait: Duration::ZERO,
            workers: vec![],
            calls: vec![],
            fail_start,
            #[cfg(target_os = "macos")]
            live_profile: false,
        }));
        let (arrived_tx, arrived) = mpsc::sync_channel(1);
        let (resume, resume_rx) = mpsc::sync_channel(1);
        let handle = Handle::start_with(
            remembered,
            Script {
                state: state.clone(),
                arrived: arrived_tx,
                resume: resume_rx,
            },
        )
        .unwrap();
        Self {
            handle,
            state,
            arrived,
            resume,
        }
    }

    fn new() -> Self {
        let harness = Self::build(false);
        assert!(harness.settle());
        harness
    }

    fn settle(&self) -> bool {
        match self.arrived.recv_timeout(Duration::from_secs(10)) {
            Ok(()) => true,
            Err(mpsc::RecvTimeoutError::Disconnected) => false,
            Err(error) => panic!("supervisor did not reach a boundary: {error}"),
        }
    }

    fn advance(&self, elapsed: Duration) -> bool {
        self.resume.send(elapsed).unwrap();
        self.settle()
    }

    fn step(&self) {
        assert!(self.advance(Duration::ZERO));
    }

    fn snapshot(&self) -> Snapshot {
        self.handle.state.borrow().clone()
    }

    fn current(&self) -> usize {
        self.state.lock().unwrap().workers.len() - 1
    }

    fn message(&self, id: usize, message: Message) {
        self.state.lock().unwrap().workers[id]
            .incoming
            .push_back(message);
    }

    fn status(&self, generation: u64, endpoint: &str, input_available: bool) {
        self.message(
            self.current(),
            status(generation, endpoint, input_available),
        );
        self.step();
    }

    fn connected(&self) {
        self.handle.select("phone".into()).unwrap();
        self.step();
        self.status(3, "phone", false);
        assert!(self.snapshot().ready);
        assert!(!self.handle.link.begin());
    }

    fn wake(&mut self) -> (bool, Option<Target>) {
        use crate::runtime::{Runtime, worker::RuntimeHandle};
        let initial = self.snapshot();
        let selected = initial.selected.clone();
        let transport = Handle {
            commands: self.handle.commands.clone(),
            state: self.handle.state.clone(),
            link: self.handle.link.clone(),
            revision: self.handle.revision.clone(),
            invalidation: self.handle.invalidation.clone(),
            stopping: self.handle.stopping.clone(),
            worker: self.handle.worker.take(),
            unconfirmed: None,
        };
        let mut runtime = RuntimeHandle::spawn(
            Default::default(),
            move |config| {
                let mut runtime = Runtime::new(config);
                runtime.state = initial;
                runtime.set_headless_transport(Box::new(transport));
                runtime
            },
            Runtime::headless_tick,
            64,
        )
        .unwrap();
        runtime.resume().unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while runtime.busy() {
            runtime.poll();
            assert!(Instant::now() < deadline);
            thread::yield_now();
        }
        assert!(runtime.take_notice().is_none());
        assert_eq!(runtime.state.selected, selected);
        self.step();
        self.handle.stopping.store(true, Ordering::Release);
        self.resume.send(Duration::ZERO).unwrap();
        assert!(runtime.join_timeout(Duration::from_secs(3)));
        self.state
            .lock()
            .unwrap()
            .calls
            .iter()
            .rev()
            .find_map(|call| match call {
                Call::Start(
                    _,
                    Command::Init {
                        publish,
                        remembered,
                        selected,
                        ..
                    },
                ) => {
                    assert!(selected.is_none());
                    Some((*publish, remembered.clone()))
                }
                _ => None,
            })
            .unwrap()
    }

    fn full(&self) {
        assert!(self.handle.link.request_profile());
        self.step();
        assert_eq!(self.snapshot().hid_profile, Profile::Full);
        self.status(3, "phone", true);
        assert!(!self.handle.link.begin());
    }

    fn arm(&self) {
        self.message(
            self.current(),
            Message::Armed {
                generation: 3,
                accepted: true,
            },
        );
        self.step();
        assert!(self.handle.link.begin());
    }

    fn send(&self) -> oneshot::Receiver<Result<(), BackendError>> {
        self.handle
            .send(QueuedCommand::press(
                MediaCommand::PlayPause,
                "phone".into(),
                self.snapshot().generation,
                Instant::now(),
            ))
            .unwrap()
    }

    fn hold_seek(&self) -> QueuedCommand {
        self.connected();
        let generation = self.snapshot().generation;
        let mut press = self
            .handle
            .send(QueuedCommand::press(
                MediaCommand::FastForward,
                "phone".into(),
                generation,
                Instant::now(),
            ))
            .unwrap();
        self.step();
        self.message(
            self.current(),
            Message::Reply {
                id: self.media_id(),
                result: Ok(()),
            },
        );
        self.step();
        assert!(press.try_recv().unwrap().is_ok());
        QueuedCommand::release(
            MediaCommand::FastForward,
            "phone".into(),
            generation,
            Instant::now(),
        )
    }

    fn assert_seek_reset(&self, generation: u64) {
        assert!(!self.snapshot().ready);
        assert!(self.snapshot().generation > generation);
        let current = self.current();
        assert!(
            self.state.lock().unwrap().calls.iter().any(|call| {
                matches!(call, Call::Send(id, Command::Invalidate) if *id == current)
            })
        );
        self.status(3, "phone", false);
        assert!(!self.snapshot().ready);
        self.status(4, "phone", false);
        assert!(self.snapshot().ready);
    }

    fn media_id(&self) -> u64 {
        let current = self.current();
        self.state
            .lock()
            .unwrap()
            .calls
            .iter()
            .rev()
            .find_map(|call| match call {
                Call::Send(process, Command::Media { id, .. }) if *process == current => Some(*id),
                _ => None,
            })
            .unwrap()
    }

    fn stop(&mut self) -> Result<()> {
        self.handle.link.end();
        self.handle.stopping.store(true, Ordering::Release);
        let _ = self.resume.try_send(Duration::ZERO);
        if let Some(worker) = self.handle.worker.take() {
            return worker.join().unwrap().map_err(|unstopped| unstopped.error);
        }
        Ok(())
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

fn status(generation: u64, endpoint: &str, input_available: bool) -> Message {
    Message::Status {
        state: Box::new(Snapshot {
            hid_profile: if input_available {
                Profile::Full
            } else {
                Profile::MediaOnly
            },
            generation,
            ready: true,
            service: true,
            broadcasting: true,
            selected: Some(endpoint.into()),
            targets: vec![Target {
                id: endpoint.into(),
                identity: vec!["physical:phone".into()],
                ..Default::default()
            }],
            ..Default::default()
        }),
        input_available,
    }
}

#[test]
fn identity_resolution_stall_after_radio_recovery_restarts_native_owner() {
    use taprelay_core::devices::AdapterState;
    let h = Harness::new();
    let worker = h.current();
    h.message(
        worker,
        Message::Status {
            state: Box::new(Snapshot {
                adapter_state: AdapterState::Disabled,
                activity: TransportActivity::CheckingEnvironment,
                ..Default::default()
            }),
            input_available: false,
        },
    );
    h.step();
    h.message(
        worker,
        Message::Status {
            state: Box::new(Snapshot {
                adapter_state: AdapterState::Available,
                adapter: true,
                service: true,
                broadcasting: true,
                activity: TransportActivity::ResolvingDevice,
                ..Default::default()
            }),
            input_available: false,
        },
    );
    h.step();
    assert!(h.advance(Duration::from_secs(31)));
    assert!(
        h.current() > worker,
        "native identity resolution remained stuck until manual retry"
    );
}

#[test]
fn idle_supervisor_waits_for_progress_without_oversleeping_the_stall_deadline() {
    let h = Harness::new();
    let worker = h.current();
    assert_eq!(h.state.lock().unwrap().wait, PROGRESS_INTERVAL);
    let remaining = Duration::from_millis(20);
    assert!(h.advance(NATIVE_STALL_TIMEOUT - remaining));
    assert_eq!(h.current(), worker);
    assert_eq!(h.state.lock().unwrap().wait, remaining);
    assert!(h.advance(remaining));
    assert_ne!(h.current(), worker);
}

#[test]
fn repeated_status_and_duplicate_progress_cannot_hide_a_native_stall() {
    let h = Harness::new();
    h.connected();
    let worker = h.current();
    h.message(worker, Message::NativeProgress(10));
    h.step();
    for _ in 0..3 {
        h.message(worker, status(3, "phone", false));
        h.message(worker, Message::NativeProgress(10));
        assert!(h.advance(Duration::from_secs(10)));
    }
    assert_ne!(h.current(), worker);
    assert!(!h.snapshot().ready);
}

#[test]
fn native_progress_keeps_disabled_radio_and_sleeping_receiver_waits_alive() {
    use taprelay_core::devices::AdapterState;
    for (adapter_state, hid_suspended) in [
        (AdapterState::Disabled, false),
        (AdapterState::Available, true),
    ] {
        let h = Harness::new();
        let worker = h.current();
        h.message(
            worker,
            Message::Status {
                state: Box::new(Snapshot {
                    adapter_state,
                    hid_suspended,
                    ..Default::default()
                }),
                input_available: false,
            },
        );
        h.step();
        for sequence in 1..=60 {
            h.message(worker, Message::NativeProgress(sequence));
            assert!(h.advance(Duration::from_secs(10)));
            assert_eq!(h.current(), worker);
        }
    }
}

#[test]
fn stalled_startup_preserves_remembered_receiver_until_new_subscription() {
    let h = Harness::build_with_target(
        false,
        Some(Target {
            id: "old-endpoint".into(),
            identity: vec!["physical:phone".into()],
            ..Default::default()
        }),
    );
    assert!(h.settle());
    assert!(h.advance(Duration::from_secs(30)));
    assert_eq!(h.current(), 1);
    assert!(
        matches!(h.state.lock().unwrap().calls.last(), Some(Call::Start(_, Command::Init { remembered: Some(target), selected: None, .. })) if target.identity == ["physical:phone"])
    );
    h.status(3, "new-endpoint", false);
    assert!(h.snapshot().ready);
    assert_eq!(h.snapshot().selected.as_deref(), Some("new-endpoint"));
}

#[test]
fn stalled_active_session_retires_input_and_restores_the_receiver_by_identity() {
    let h = Harness::new();
    h.connected();
    h.full();
    h.arm();
    let mut receipt = h.send();
    h.step();
    let worker = h.current();
    assert!(h.advance(Duration::from_secs(30)));
    assert_ne!(h.current(), worker);
    assert!(!h.handle.link.begin());
    assert_eq!(h.handle.link.epoch(), 0);
    assert!(matches!(
        receipt.try_recv().unwrap(),
        Err(BackendError::Stale)
    ));
    h.status(3, "new-endpoint", false);
    assert!(h.snapshot().ready);
    assert_eq!(h.snapshot().selected_target().unwrap().id, "new-endpoint");
}

#[test]
fn stalled_media_session_restarts_with_physical_identity() {
    let h = Harness::new();
    h.connected();
    assert!(h.advance(Duration::from_secs(30)));
    assert!(
        matches!(h.state.lock().unwrap().calls.last(), Some(Call::Start(_, Command::Init { remembered: Some(target), selected: None, .. })) if target.identity == ["physical:phone"])
    );
}

#[test]
fn repeated_stalls_before_discovery_do_not_lose_the_recovery_target() {
    let h = Harness::new();
    h.connected();
    for _ in 0..3 {
        assert!(h.advance(Duration::from_secs(30)));
        assert!(
            matches!(h.state.lock().unwrap().calls.last(), Some(Call::Start(_, Command::Init { remembered: Some(target), selected: None, .. })) if target.identity == ["physical:phone"])
        );
        h.message(
            h.current(),
            Message::Status {
                state: Box::default(),
                input_available: false,
            },
        );
        h.step();
    }
    h.status(3, "new-endpoint", false);
    assert!(h.snapshot().ready);
}

#[test]
fn native_stall_after_explicit_disconnect_never_republishes_or_restores_receiver() {
    let h = Harness::new();
    h.connected();
    h.handle.disconnect().unwrap();
    h.step();
    assert!(h.advance(Duration::from_secs(30)));
    assert!(matches!(
        h.state.lock().unwrap().calls.last(),
        Some(Call::Start(
            _,
            Command::Init {
                publish: false,
                remembered: None,
                selected: None,
                ..
            }
        ))
    ));
}

#[test]
fn wake_restores_the_selected_receiver_by_identity() {
    let mut h = Harness::new();
    h.connected();
    let (publish, remembered) = h.wake();
    assert!(publish);
    assert_eq!(remembered.unwrap().identity, ["physical:phone"]);
}

#[test]
fn wake_during_discovery_keeps_the_pending_restore_target() {
    let target = Target {
        id: "phone".into(),
        identity: vec!["physical:phone".into()],
        ..Default::default()
    };
    let mut h = Harness::build_with_target(false, Some(target.clone()));
    assert!(h.settle());
    assert_eq!(h.wake(), (true, Some(target)));
}

#[test]
fn wake_after_explicit_disconnect_keeps_advertising_paused() {
    let mut h = Harness::new();
    h.connected();
    h.handle.disconnect().unwrap();
    h.step();
    assert!(h.snapshot().service_paused);
    assert_eq!(h.wake(), (false, None));
}

#[test]
fn replacement_retires_receipts_and_revokes_input_before_stop_then_starts_full() {
    let h = Harness::new();
    h.connected();
    let old = h.current();
    let mut receipt = h.send();
    h.step();
    let link = h.handle.link.clone();
    let state = h.handle.state.clone();
    h.state.lock().unwrap().workers[old].before_stop = Some(Box::new(move || {
        assert!(!link.ready());
        assert_eq!(link.epoch(), 0);
        assert!(!link.request_profile());
        assert!(!state.borrow().ready);
        assert!(matches!(
            receipt.try_recv().unwrap(),
            Err(BackendError::Stale)
        ));
    }));
    h.full();
    let state = h.state.lock().unwrap();
    let stop = state
        .calls
        .iter()
        .position(|call| matches!(call, Call::Stop(id) if *id == old))
        .unwrap();
    assert!(
        matches!(&state.calls[stop + 1], Call::Start(id, Command::Init { profile: Profile::Full, remembered: Some(target), selected: None, .. }) if *id == old + 1 && target.identity == ["physical:phone"])
    );
}

#[test]
fn mappings_forward_without_capture_and_capture_exit_releases_physical_input_on_the_same_profile() {
    let h = Harness::new();
    h.connected();
    h.handle.link.set_mapping_profile(true);
    h.step();
    h.status(3, "phone", true);
    h.message(
        h.current(),
        Message::Armed {
            generation: 3,
            accepted: true,
        },
    );
    h.step();
    assert!(h.handle.link.ready());
    assert_eq!(h.handle.link.epoch(), 0);
    assert!(!h.handle.link.capture_requested());
    let process = h.current();
    let output = taprelay_core::mapping::MappingOutput::Keyboard {
        usage: 0x4f,
        modifiers: 0,
    };
    for down in [true, false] {
        assert!(
            h.handle
                .link
                .submit_mapping(output, 11, down, Instant::now())
        );
        h.step();
        assert!(h.state.lock().unwrap().calls.iter().any(|call| matches!(call,
            Call::Send(id, Command::Input { event: Event::Mapping { token: 11, down: sent_down, .. }, .. })
                if *id == process && *sent_down == down)));
    }
    assert!(h.handle.link.request_profile());
    assert!(h.handle.link.begin());
    h.step();
    h.handle.link.end();
    h.step();
    assert_eq!(h.current(), process);
    assert!(h.handle.link.ready());
    assert!(!h.handle.link.capture_requested());
    assert!(
        h.state
            .lock()
            .unwrap()
            .calls
            .iter()
            .any(|call| matches!(call,
        Call::Send(id, Command::Input { event: Event::ReleasePhysical, .. }) if *id == process))
    );
    assert!(
        h.handle
            .link
            .submit_mapping(output, 12, true, Instant::now())
    );
    h.step();
    h.handle.link.set_mapping_profile(false);
    h.step();
    assert_eq!(h.snapshot().hid_profile, Profile::MediaOnly);
}

#[test]
fn failed_mapping_session_rearms_with_a_fresh_token_without_replaying_input() {
    let h = Harness::new();
    h.connected();
    h.handle.link.set_mapping_profile(true);
    h.step();
    h.status(3, "phone", true);
    h.message(
        h.current(),
        Message::Armed {
            generation: 3,
            accepted: true,
        },
    );
    h.step();
    let previous = h.current();
    let output = taprelay_core::mapping::MappingOutput::Keyboard {
        usage: 0x4f,
        modifiers: 0,
    };
    assert!(
        h.handle
            .link
            .submit_mapping(output, 12, true, Instant::now())
    );
    h.message(previous, status(3, "phone", false));
    h.message(
        previous,
        Message::Failure("Bluetooth worker input exceeded 250 ms".into()),
    );
    h.step();
    assert_eq!(
        h.handle.link.take_failure().as_deref(),
        Some("Bluetooth worker input exceeded 250 ms")
    );

    h.handle.link.set_mapping_profile(false);
    h.handle.invalidate();
    h.handle.link.set_mapping_profile(true);
    h.step();
    assert_ne!(h.current(), previous);
    h.status(3, "phone", true);
    h.message(
        h.current(),
        Message::Armed {
            generation: 3,
            accepted: true,
        },
    );
    h.step();
    assert!(h.handle.link.ready());
    assert!(!h.handle.link.capture_requested());
    assert_eq!(h.handle.link.epoch(), 0);
    assert!(
        h.handle
            .link
            .submit_mapping(output, 14, true, Instant::now())
    );
    h.step();
    let forwarded: Vec<_> = h
        .state
        .lock()
        .unwrap()
        .calls
        .iter()
        .filter_map(|call| match call {
            Call::Send(
                process,
                Command::Input {
                    event: Event::Mapping { token, .. },
                    ..
                },
            ) => Some((*process, *token)),
            _ => None,
        })
        .collect();
    assert_eq!(forwarded, [(h.current(), 14)]);
}

#[test]
fn capture_exit_between_rearm_and_queue_drain_releases_the_held_modifier() {
    let h = Harness::new();
    h.connected();
    let link = h.handle.link.clone();
    link.set_mapping_profile(true);
    h.full();
    h.arm();
    let process = h.current();
    let ctrl = Event::Key {
        usage: taprelay_core::passthrough::KeyUsage::Keyboard(0xe0),
        down: true,
    };
    assert!(link.submit(ctrl, Instant::now()));
    h.step();
    assert!(link.submit(ctrl, Instant::now()));
    h.state.lock().unwrap().on_clock_read = Some(Box::new(move || link.end()));
    h.step();
    h.step();
    assert_eq!(h.current(), process);
    assert!(h.handle.link.ready());
    let events: Vec<_> = h
        .state
        .lock()
        .unwrap()
        .calls
        .iter()
        .filter_map(|call| match call {
            Call::Send(id, Command::Input { event, .. }) if *id == process => Some(*event),
            _ => None,
        })
        .collect();
    assert_eq!(events, [ctrl, Event::ReleasePhysical]);
}

#[test]
fn unsupported_mapping_profile_stays_on_media_until_explicit_retry() {
    let h = Harness::new();
    h.connected();
    h.handle.link.set_mapping_profile(true);
    h.step();
    assert_eq!(h.snapshot().hid_profile, Profile::Full);
    h.message(h.current(), Message::NativeProgress(1));
    assert!(h.advance(Duration::from_secs(30)));
    assert_eq!(h.snapshot().hid_profile, Profile::MediaOnly);
    let fallback = h.current();
    h.status(4, "phone", false);
    assert_eq!(h.current(), fallback);
    assert!(h.snapshot().ready);
    h.handle.link.set_mapping_profile(false);
    h.handle.invalidate();
    h.step();
    h.handle.link.set_mapping_profile(true);
    h.status(5, "phone", false);
    assert_eq!(h.current(), fallback);
    assert!(h.snapshot().ready);
    let mut receipt = h.send();
    h.step();
    h.message(
        fallback,
        Message::Reply {
            id: h.media_id(),
            result: Ok(()),
        },
    );
    h.step();
    assert!(receipt.try_recv().unwrap().is_ok());
    assert!(h.handle.link.request_profile());
    h.step();
    assert_eq!(h.snapshot().hid_profile, Profile::Full);
}

#[test]
fn only_matching_arm_authorizes_capture_and_losing_input_returns_to_media() {
    let h = Harness::new();
    h.connected();
    h.full();
    h.message(
        h.current(),
        Message::Armed {
            generation: 3,
            accepted: false,
        },
    );
    h.step();
    assert!(!h.handle.link.begin());
    h.status(3, "phone", true);
    assert!(
        h.state
            .lock()
            .unwrap()
            .calls
            .iter()
            .any(|call| matches!(call, Call::Send(_, Command::Arm { generation: 3 })))
    );
    h.message(
        h.current(),
        Message::Armed {
            generation: 2,
            accepted: true,
        },
    );
    h.step();
    assert!(!h.handle.link.begin());
    h.arm();
    h.handle.link.set_mouse_percent(50);
    h.handle.link.set_mouse_report_rate(500);
    h.handle.link.set_reverse_scroll(true);
    assert!(
        h.handle
            .link
            .submit(Event::Motion { dx: 5, dy: -2 }, Instant::now())
    );
    h.step();
    assert!(h.state.lock().unwrap().calls.iter().any(|call| matches!(
        call,
        Call::Send(
            _,
            Command::Input {
                generation: 3,
                event: Event::Motion { dx: 5, dy: -2 },
                mouse_percent: 50,
                mouse_report_rate: 500,
                reverse_scroll: true,
                ..
            }
        )
    )));
    let capture_epoch = h.handle.link.epoch();
    assert_ne!(capture_epoch, 0);
    h.message(h.current(), status(3, "phone", false));
    h.step();
    assert_eq!(h.handle.link.epoch(), 0);
    assert_eq!(h.handle.link.disconnected_epoch(), capture_epoch);
    assert!(!h.handle.link.profile_requested());
    h.step();
    assert_eq!(h.snapshot().hid_profile, Profile::MediaOnly);
    assert_eq!(h.handle.link.disconnected_epoch(), capture_epoch);
}

#[test]
fn cancellation_and_new_request_cannot_be_undone_by_old_process_arm_or_status() {
    let h = Harness::new();
    h.connected();
    h.full();
    let old = h.current();
    h.handle.link.end();
    h.message(
        old,
        Message::Armed {
            generation: 3,
            accepted: true,
        },
    );
    h.message(old, status(99, "stale-endpoint", true));
    h.step();
    assert_eq!(h.snapshot().hid_profile, Profile::MediaOnly);
    assert!(!h.snapshot().ready);
    assert!(!h.handle.link.begin());
    h.status(3, "phone", false);
    h.full();
    assert!(!h.handle.link.begin());
    h.message(
        old,
        Message::Armed {
            generation: 3,
            accepted: true,
        },
    );
    h.step();
    assert!(!h.handle.link.begin());
    h.arm();
}

#[test]
fn unrelated_peer_refresh_preserves_full_request_arm_generation_and_input_delivery() {
    let h = Harness::new();
    h.connected();
    h.full();
    h.arm();
    let generation = h.snapshot().generation;
    let epoch = h.handle.link.epoch();
    let request = h.handle.link.profile_request();
    let worker = h.current();
    let calls = h.state.lock().unwrap().calls.len();
    let Message::Status {
        mut state,
        input_available,
    } = status(3, "phone", true)
    else {
        unreachable!();
    };
    state.targets[0].aliases.push("discovered:selected".into());
    state.targets.push(Target {
        id: "other-subscriber".into(),
        link: taprelay_core::state::Knowledge::Yes,
        subscribed: taprelay_core::state::Knowledge::Yes,
        ..Default::default()
    });
    h.message(
        worker,
        Message::Status {
            state,
            input_available,
        },
    );
    h.step();
    assert_eq!(h.snapshot().targets.len(), 2);
    assert_eq!(h.snapshot().generation, generation);
    assert_eq!(h.snapshot().hid_profile, Profile::Full);
    assert_eq!(h.handle.link.epoch(), epoch);
    assert_eq!(h.handle.link.profile_request(), request);
    assert_eq!(h.current(), worker);
    assert!(
        !h.state.lock().unwrap().calls[calls..]
            .iter()
            .any(|call| matches!(
                call,
                Call::Stop(_) | Call::Start(_, _) | Call::Send(_, Command::Arm { .. })
            ))
    );
    assert!(
        h.handle
            .link
            .submit(Event::Motion { dx: 3, dy: 4 }, Instant::now())
    );
    h.step();
    assert!(
        h.state.lock().unwrap().calls[calls..]
            .iter()
            .any(|call| matches!(call, Call::Send(id, Command::Input { .. }) if *id == worker))
    );
}

#[test]
fn unrelated_refresh_keeps_pending_arm_but_real_generation_change_cancels_full() {
    let h = Harness::new();
    h.connected();
    h.full();
    let generation = h.snapshot().generation;
    let request = h.handle.link.profile_request();
    h.status(3, "phone", true);
    assert_eq!(h.snapshot().generation, generation);
    assert_eq!(h.handle.link.profile_request(), request);
    h.arm();
    // A loss/recovery can publish identical readiness and identity with a new
    // native generation. It must still retire the previous capture request.
    h.status(4, "phone", true);
    assert_eq!(h.handle.link.epoch(), 0);
    assert!(!h.handle.link.profile_requested());
    assert!(!h.handle.link.begin());
    assert!(h.snapshot().generation > generation);
}

#[test]
fn generation_change_rejects_old_status_arm_and_delivery() {
    let h = Harness::new();
    h.connected();
    let mut receipt = h.send();
    h.step();
    let id = h.media_id();
    h.status(4, "phone", false);
    let generation = h.snapshot().generation;
    h.message(h.current(), status(3, "stale-endpoint", false));
    h.message(h.current(), Message::Reply { id, result: Ok(()) });
    h.step();
    assert_eq!(h.snapshot().generation, generation);
    assert_eq!(h.snapshot().selected_target().unwrap().id, "phone");
    assert!(matches!(
        receipt.try_recv().unwrap(),
        Err(BackendError::Stale)
    ));
    h.full();
    h.status(4, "phone", true);
    h.message(
        h.current(),
        Message::Armed {
            generation: 3,
            accepted: true,
        },
    );
    h.step();
    assert!(!h.handle.link.begin());
    h.message(
        h.current(),
        Message::Armed {
            generation: 4,
            accepted: true,
        },
    );
    h.step();
    assert!(h.handle.link.begin());
}

#[test]
fn reconnect_uses_physical_identity_and_maps_media_to_the_new_endpoint() {
    let h = Harness::new();
    h.connected();
    h.full();
    h.status(3, "new-endpoint", true);
    h.arm();
    let snapshot = h.snapshot();
    assert_eq!(snapshot.selected.as_deref(), Some("phone"));
    assert_eq!(snapshot.selected_target().unwrap().id, "new-endpoint");
    let _receipt = h.send();
    h.step();
    assert!(h.state.lock().unwrap().calls.iter().any(|call| matches!(call, Call::Send(_, Command::Media { target, .. }) if target == "new-endpoint")));
}

#[test]
fn full_crash_start_failure_and_timeout_fall_back_to_media_with_observable_error() {
    for failure in 0..3 {
        let h = Harness::new();
        h.connected();
        if failure == 0 {
            h.state.lock().unwrap().fail_start = true;
            assert!(h.handle.link.request_profile());
            h.step();
        } else {
            h.full();
            if failure == 1 {
                h.arm();
                let current = h.current();
                h.state.lock().unwrap().workers[current].crash = true;
                h.step();
            } else {
                assert!(h.advance(Duration::from_secs(29)));
                assert_eq!(h.snapshot().hid_profile, Profile::Full);
                assert!(h.advance(Duration::from_secs(1)));
            }
        }
        assert_eq!(h.snapshot().hid_profile, Profile::MediaOnly);
        assert!(!h.snapshot().ready);
        assert_eq!(h.handle.link.epoch(), 0);
        assert!(!h.handle.link.profile_requested());
        assert!(
            h.handle
                .link
                .take_failure()
                .unwrap()
                .contains("Passthrough stopped")
        );
        h.status(3, "phone", false);
        assert!(h.snapshot().ready);
    }
}

#[test]
fn media_start_and_runtime_failures_publish_terminal_unavailability() {
    let h = Harness::build(true);
    assert!(!h.settle());
    assert!(!h.snapshot().ready && !h.snapshot().service);
    assert!(h.snapshot().last_error.unwrap().contains("start failure"));
    let h = Harness::new();
    h.connected();
    let mut receipt = h.send();
    h.step();
    let current = h.current();
    h.state.lock().unwrap().workers[current].crash = true;
    assert!(!h.advance(Duration::ZERO));
    assert!(!h.snapshot().ready && !h.snapshot().service && !h.snapshot().broadcasting);
    assert!(h.snapshot().selected.is_none());
    assert!(h.snapshot().last_error.unwrap().contains("process exited"));
    assert!(matches!(
        receipt.try_recv().unwrap(),
        Err(BackendError::Stale)
    ));
}

#[test]
fn receipt_deadlines_and_late_replies_do_not_complete_another_request() {
    let h = Harness::new();
    h.connected();
    let mut first = h.send();
    h.step();
    let old_id = h.media_id();
    assert!(h.advance(Duration::from_millis(1999)));
    assert!(matches!(
        first.try_recv(),
        Err(oneshot::error::TryRecvError::Empty)
    ));
    assert!(h.advance(Duration::from_millis(1)));
    assert!(matches!(
        first.try_recv().unwrap(),
        Err(BackendError::TimedOut)
    ));
    let mut next = h.send();
    h.step();
    let next_id = h.media_id();
    assert_ne!(old_id, next_id);
    h.message(
        h.current(),
        Message::Reply {
            id: old_id,
            result: Ok(()),
        },
    );
    h.step();
    assert!(matches!(
        next.try_recv(),
        Err(oneshot::error::TryRecvError::Empty)
    ));
    h.message(
        h.current(),
        Message::Reply {
            id: next_id,
            result: Ok(()),
        },
    );
    h.step();
    assert!(next.try_recv().unwrap().is_ok());
}

#[test]
fn pending_limit_and_worker_backpressure_give_requests_a_terminal_result() {
    let h = Harness::new();
    h.connected();
    let mut pending = Vec::new();
    for _ in 0..32 {
        pending.push(h.send());
        h.step();
    }
    let mut overflow = h.send();
    h.step();
    assert!(matches!(
        overflow.try_recv().unwrap(),
        Err(BackendError::Stale)
    ));
    assert!(h.advance(Duration::from_secs(2)));
    assert!(
        pending
            .iter_mut()
            .all(|reply| matches!(reply.try_recv().unwrap(), Err(BackendError::TimedOut)))
    );
    let current = h.current();
    h.state.lock().unwrap().workers[current].backpressure = true;
    let mut rejected = h.send();
    assert!(!h.advance(Duration::ZERO));
    assert!(
        matches!(rejected.try_recv().unwrap(), Err(BackendError::Unavailable(message)) if message.contains("queue full"))
    );
    assert!(!h.snapshot().ready);
}

#[test]
fn full_control_queue_does_not_leave_a_seek_held() {
    let h = Harness::new();
    let release = h.hold_seek();
    let generation = release.generation;
    for _ in 0..16 {
        h.handle.refresh().unwrap();
    }
    let mut receipt = h.handle.send(release).unwrap();
    assert!(matches!(
        receipt.try_recv().unwrap(),
        Err(BackendError::Unavailable(_))
    ));
    h.step();
    h.handle.invalidate();
    h.step();
    assert_eq!(h.snapshot().generation, generation + 1);
    h.assert_seek_reset(generation);
}

#[test]
fn a_rejected_restart_cannot_supersede_queued_release_cleanup() {
    let h = Harness::new();
    let release = h.hold_seek();
    let generation = release.generation;
    for _ in 0..16 {
        h.handle.refresh().unwrap();
    }
    let mut receipt = h.handle.send(release).unwrap();
    assert!(receipt.try_recv().unwrap().is_err());
    assert!(h.handle.restart().is_err());
    h.step();
    h.assert_seek_reset(generation);
}

#[test]
fn a_full_control_queue_does_not_reset_a_new_session_for_an_old_release() {
    let h = Harness::new();
    let release = h.hold_seek();
    h.status(4, "phone", false);
    let generation = h.snapshot().generation;
    for _ in 0..16 {
        h.handle.refresh().unwrap();
    }
    let mut receipt = h.handle.send(release).unwrap();
    assert!(receipt.try_recv().unwrap().is_err());
    h.step();
    assert!(h.snapshot().ready);
    assert_eq!(h.snapshot().generation, generation);
}

#[test]
fn pending_limit_does_not_leave_a_seek_held() {
    let h = Harness::new();
    let release = h.hold_seek();
    let generation = release.generation;
    for _ in 0..32 {
        drop(h.send());
        h.step();
    }
    let mut receipt = h.handle.send(release).unwrap();
    h.step();
    assert!(h.advance(Duration::from_secs(2)));
    assert!(receipt.try_recv().unwrap().is_err());
    h.assert_seek_reset(generation);
}

#[test]
fn rejected_and_unacknowledged_seek_releases_reset_the_current_session() {
    for result in [
        None,
        Some(protocol::Error::Failed("queue full".into())),
        Some(protocol::Error::Stale),
    ] {
        let h = Harness::new();
        let release = h.hold_seek();
        let generation = release.generation;
        let mut receipt = h.handle.send(release).unwrap();
        h.step();
        if let Some(error) = result {
            h.message(
                h.current(),
                Message::Reply {
                    id: h.media_id(),
                    result: Err(error),
                },
            );
            h.step();
        } else {
            assert!(h.advance(Duration::from_secs(2)));
        }
        assert!(receipt.try_recv().unwrap().is_err());
        h.assert_seek_reset(generation);
    }
}

#[test]
fn failed_seek_release_from_a_retired_generation_does_not_reset_its_successor() {
    let h = Harness::new();
    let mut receipt = h.handle.send(h.hold_seek()).unwrap();
    h.step();
    let id = h.media_id();
    h.status(4, "phone", false);
    let generation = h.snapshot().generation;
    h.message(
        h.current(),
        Message::Reply {
            id,
            result: Err(protocol::Error::Stale),
        },
    );
    h.step();
    assert!(receipt.try_recv().unwrap().is_err());
    assert!(h.snapshot().ready);
    assert_eq!(h.snapshot().generation, generation);
}

#[test]
fn shutdown_retires_queued_and_pending_requests_without_sending_queued_input() {
    let mut h = Harness::new();
    h.connected();
    h.full();
    h.arm();
    let mut pending = h.send();
    h.step();
    let mut queued = h.send();
    assert!(
        h.handle
            .link
            .submit(Event::Motion { dx: 1, dy: 2 }, Instant::now())
    );
    let old = h.current();
    h.message(
        old,
        Message::Reply {
            id: h.media_id(),
            result: Ok(()),
        },
    );
    h.stop().unwrap();
    assert!(matches!(
        pending.try_recv().unwrap(),
        Err(BackendError::Stale)
    ));
    assert!(matches!(
        queued.try_recv().unwrap(),
        Err(BackendError::Stale)
    ));
    assert!(!h.snapshot().ready);
    assert_eq!(h.handle.link.epoch(), 0);
    assert!(
        !h.state
            .lock()
            .unwrap()
            .calls
            .iter()
            .any(|call| matches!(call, Call::Send(_, Command::Input { .. })))
    );
}

#[test]
fn stale_passthrough_input_causes_fallback_and_is_not_replayed() {
    let h = Harness::new();
    h.connected();
    h.full();
    h.arm();
    let captured = h.state.lock().unwrap().now;
    assert!(
        h.handle
            .link
            .submit(Event::Motion { dx: 1, dy: 2 }, captured)
    );
    assert!(h.advance(MAX_INPUT_AGE + Duration::from_millis(1)));
    assert_eq!(h.snapshot().hid_profile, Profile::MediaOnly);
    assert!(h.handle.link.take_failure().unwrap().contains("250 ms"));
    assert!(
        !h.state
            .lock()
            .unwrap()
            .calls
            .iter()
            .any(|call| matches!(call, Call::Send(_, Command::Input { .. })))
    );
}

#[test]
fn disconnect_cannot_publish_full_and_restart_completes_when_advertising() {
    let h = Harness::new();
    h.connected();
    h.full();
    h.handle.disconnect().unwrap();
    h.step();
    assert_eq!(h.snapshot().hid_profile, Profile::MediaOnly);
    assert!(h.snapshot().service_paused);
    assert!(!h.handle.link.request_profile());
    h.handle.restart().unwrap();
    h.step();
    assert!(h.snapshot().profile_switching);
    h.message(
        h.current(),
        Message::Status {
            state: Box::new(Snapshot {
                generation: 3,
                service: true,
                broadcasting: true,
                ..Default::default()
            }),
            input_available: false,
        },
    );
    h.step();
    assert!(!h.snapshot().profile_switching);
    assert!(!h.snapshot().ready);
}

#[test]
fn failure_to_stop_old_process_never_starts_a_new_service_owner() {
    let mut h = Harness::new();
    h.connected();
    let current = h.current();
    h.state.lock().unwrap().workers[current].stop_error = true;
    assert!(h.handle.link.request_profile());
    assert!(!h.advance(Duration::ZERO));
    assert_eq!(h.current(), current);
    assert!(!h.snapshot().ready);
    assert!(h.snapshot().last_error.unwrap().contains("stop failure"));
    assert!(
        h.handle
            .stop_and_wait()
            .unwrap_err()
            .to_string()
            .contains("stop failure")
    );
    h.state.lock().unwrap().workers[current].stop_error = false;
    h.handle.stop_and_wait().unwrap();
    assert!(matches!(h.state.lock().unwrap().calls.last(), Some(Call::Stop(id)) if *id == current));
}

#[test]
fn renewed_full_request_rebuilds_and_discards_old_packets_and_replies() {
    let h = Harness::new();
    h.connected();
    h.full();
    h.arm();
    let old = h.current();
    let mut retired = h.send();
    h.step();
    let old_id = h.media_id();
    assert!(
        h.handle
            .link
            .submit(Event::Motion { dx: 3, dy: 4 }, Instant::now())
    );
    let previous_request = h.handle.link.profile_request();
    h.handle.link.end();
    assert!(h.handle.link.request_profile());
    assert_ne!(h.handle.link.profile_request(), previous_request);
    h.message(
        old,
        Message::Armed {
            generation: 3,
            accepted: true,
        },
    );
    h.step();
    assert_ne!(h.current(), old);
    assert!(!h.handle.link.begin());
    assert!(matches!(
        retired.try_recv().unwrap(),
        Err(BackendError::Stale)
    ));
    h.status(3, "phone", true);
    h.arm();
    let mut next = h.send();
    h.step();
    let next_id = h.media_id();
    assert_ne!(old_id, next_id);
    h.message(
        old,
        Message::Reply {
            id: next_id,
            result: Ok(()),
        },
    );
    h.message(
        h.current(),
        Message::Reply {
            id: old_id,
            result: Ok(()),
        },
    );
    h.step();
    assert!(matches!(
        next.try_recv(),
        Err(oneshot::error::TryRecvError::Empty)
    ));
    assert!(
        !h.state
            .lock()
            .unwrap()
            .calls
            .iter()
            .any(|call| matches!(call, Call::Send(_, Command::Input { .. })))
    );
    h.message(
        h.current(),
        Message::Reply {
            id: next_id,
            result: Ok(()),
        },
    );
    h.step();
    assert!(next.try_recv().unwrap().is_ok());
}

#[test]
fn media_reconnect_and_pairing_deadlines_use_the_same_clock_as_full_switches() {
    let h = Harness::new();
    h.handle.select("phone".into()).unwrap();
    h.step();
    h.handle.pair("phone".into()).unwrap();
    h.step();
    h.message(h.current(), Message::NativeProgress(1));
    assert!(h.advance(Duration::from_secs(29)));
    assert!(h.snapshot().profile_switching);
    assert!(h.handle.link.take_failure().is_none());
    assert!(h.advance(Duration::from_secs(1)));
    assert!(!h.snapshot().profile_switching);
    assert!(!h.snapshot().ready);
    assert!(
        h.snapshot()
            .last_error
            .unwrap()
            .contains("reconnect within 30 seconds")
    );
    assert!(
        h.handle
            .link
            .take_failure()
            .unwrap()
            .contains("Pairing target was not found")
    );
    h.status(3, "phone", false);
    assert!(h.snapshot().ready);
    assert!(
        !h.state
            .lock()
            .unwrap()
            .calls
            .iter()
            .any(|call| matches!(call, Call::Send(_, Command::Pair(_))))
    );
}

#[test]
fn a_full_control_queue_rejects_a_request_without_sending_it_later() {
    let h = Harness::new();
    h.connected();
    for _ in 0..16 {
        h.handle.refresh().unwrap();
    }
    assert!(
        h.handle
            .send(QueuedCommand::press(
                MediaCommand::PlayPause,
                "phone".into(),
                h.snapshot().generation,
                Instant::now(),
            ))
            .is_err()
    );
    h.step();
    assert!(
        !h.state
            .lock()
            .unwrap()
            .calls
            .iter()
            .any(|call| matches!(call, Call::Send(_, Command::Media { .. })))
    );
    let mut accepted = h.send();
    h.step();
    h.message(
        h.current(),
        Message::Reply {
            id: h.media_id(),
            result: Ok(()),
        },
    );
    h.step();
    assert!(accepted.try_recv().unwrap().is_ok());
}

#[cfg(target_os = "macos")]
#[test]
fn stable_schema_changes_routing_without_restarting_and_rejects_old_generation() {
    let h = Harness::new();
    h.connected();
    h.state.lock().unwrap().live_profile = true;
    let process = h.current();
    let mut receipt = h.send();
    h.step();
    assert!(h.handle.link.request_profile());
    h.step();
    assert_eq!(h.current(), process);
    assert!(!h.snapshot().ready);
    assert!(matches!(
        receipt.try_recv().unwrap(),
        Err(BackendError::Stale)
    ));
    h.status(3, "phone", true); // stale, pre-switch generation cannot arm
    assert!(!h.snapshot().ready);
    h.status(4, "phone", true);
    h.message(
        process,
        Message::Armed {
            generation: 4,
            accepted: true,
        },
    );
    h.step();
    assert!(h.handle.link.begin());
    h.handle.link.end();
    h.step();
    assert_eq!(h.current(), process);
    h.status(5, "phone", false);
    assert!(h.snapshot().ready);
    assert_eq!(h.snapshot().hid_profile, Profile::MediaOnly);
    let state = h.state.lock().unwrap();
    assert_eq!(
        state
            .calls
            .iter()
            .filter(|call| matches!(call, Call::Send(id, Command::SetProfile(_)) if *id == process))
            .count(),
        2
    );
    assert!(
        !state
            .calls
            .iter()
            .any(|call| matches!(call, Call::Stop(id) if *id == process))
    );
}

#[cfg(target_os = "macos")]
#[test]
fn live_mapping_profile_forwards_right_arrow_without_requesting_capture() {
    let h = Harness::new();
    h.connected();
    h.state.lock().unwrap().live_profile = true;
    let process = h.current();
    let output = taprelay_core::mapping::MappingOutput::Keyboard {
        usage: 0x4f,
        modifiers: 0,
    };
    h.handle.link.set_mapping_profile(true);
    h.step();
    assert_eq!(h.current(), process);
    assert!(
        !h.handle
            .link
            .submit_mapping(output, 1, true, Instant::now())
    );
    h.status(4, "phone", true);
    h.message(
        process,
        Message::Armed {
            generation: 4,
            accepted: true,
        },
    );
    h.step();
    assert!(h.handle.link.ready());
    for down in [true, false] {
        assert!(
            h.handle
                .link
                .submit_mapping(output, 2, down, Instant::now())
        );
        h.step();
    }
    let state = h.state.lock().unwrap();
    let forwarded: Vec<_> = state
        .calls
        .iter()
        .filter_map(|call| match call {
            Call::Send(
                id,
                Command::Input {
                    generation, event, ..
                },
            ) => Some((*id, *generation, *event)),
            _ => None,
        })
        .collect();
    assert_eq!(
        forwarded,
        [true, false].map(|down| (
            process,
            4,
            Event::Mapping {
                output,
                token: 2,
                down
            }
        ))
    );
    assert_eq!(h.handle.link.epoch(), 0);
    assert!(!h.handle.link.capture_requested());
    assert!(h.handle.link.accepts_media(Instant::now()));
}

#[cfg(target_os = "macos")]
#[test]
fn cancelled_live_switch_does_not_accept_late_status_for_previous_mode() {
    let h = Harness::new();
    h.connected();
    h.state.lock().unwrap().live_profile = true;
    let process = h.current();
    assert!(h.handle.link.request_profile());
    h.step();
    h.handle.link.end();
    h.step();
    h.status(4, "phone", true); // Full status arrives after cancellation.
    assert!(!h.snapshot().ready);
    assert!(!h.handle.link.begin());
    h.status(5, "phone", false);
    assert!(h.snapshot().ready);
    assert_eq!(h.current(), process);
    assert!(
        !h.state
            .lock()
            .unwrap()
            .calls
            .iter()
            .any(|call| matches!(call, Call::Send(_, Command::Arm { generation: 4 })))
    );
}
