use crate::{
    config::{Config, Device},
    platform::SharedCancelRect,
    runtime::commands::BindingCommand,
    runtime::{CaptureCancelRect, CaptureSession, Runtime, TestStatus},
};
use anyhow::{Context, Result};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    ops::Deref,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use taprelay_core::{
    function::{FunctionConfigs, FunctionId},
    input::InputEvent,
    state::Snapshot,
};

type Command = Box<dyn FnOnce(&mut Runtime) -> Result<()> + Send>;

pub struct View {
    custom_mappings: Vec<taprelay_core::mapping::CustomMapping>,
    pub custom_capture_result: Option<(u64, bool, usize, taprelay_core::function::Shortcut)>,
    functions: FunctionConfigs,
    foreground_app_rules: taprelay_core::foreground_app::ForegroundAppRules,
    remembered_device: Option<Device>,
    pub state: Snapshot,
    pub matched: u64,
    pub play_pause_matches: u64,
    pub listening: bool,
    pub passthrough: bool,
    capture: Option<CaptureSession>,
    pub test: TestStatus,
    pub bindings_revision: u64,
}
impl View {
    pub fn capture(&self) -> Option<&CaptureSession> {
        self.capture.as_ref()
    }
    fn take(runtime: &Runtime) -> Self {
        Self {
            custom_mappings: runtime.custom_mappings.clone(),
            custom_capture_result: runtime.custom_capture_result.clone(),
            functions: runtime.functions.clone(),
            foreground_app_rules: runtime.foreground_app_rules.clone(),
            remembered_device: runtime.remembered_device.clone(),
            state: runtime.state.clone(),
            matched: runtime.matched,
            play_pause_matches: runtime.play_pause_matches,
            listening: runtime.listening,
            passthrough: runtime.passthrough_epoch() != 0
                && runtime.state.ready
                && runtime.state.selected_target().is_some(),
            capture: runtime.capture().cloned(),
            test: runtime.test.clone(),
            bindings_revision: runtime.bindings_revision,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    SaveMappings,
    Poll,
    Edit,
    ToggleFunction(FunctionId),
    SaveRules,
    SaveScope(FunctionId),
    Cancel,
    Shutdown,
}
struct Request {
    id: u64,
    kind: Kind,
    command: Command,
    keys: Vec<InputEvent>,
    ui_input: Option<Instant>,
}
struct Pending {
    kind: Kind,
    since: Instant,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Notice {
    Error(String),
    Test(TestStatus),
    Passthrough(crate::runtime::passthrough::Notice),
}
enum Response {
    Completed {
        id: u64,
        view: View,
        result: Result<()>,
    },
    Notice(Notice),
    Stopped {
        view: View,
        error: Option<String>,
    },
}

#[derive(Debug)]
pub enum HandoffError {
    Busy,
    Stopped,
    QueueFull,
}
impl std::fmt::Display for HandoffError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Busy => "An operation is still in progress",
            Self::Stopped => "Runtime stopped",
            Self::QueueFull => "Runtime command queue unavailable",
        })
    }
}
impl std::error::Error for HandoffError {}

pub struct RuntimeHandle {
    mappings_saved: Option<bool>,
    pub config: Config,
    view: View,
    bindings_changed: bool,
    saved_bindings: Option<(u64, Option<Device>)>,
    rules_saved: Option<bool>,
    cancel_rect: SharedCancelRect,
    window_keys: Vec<InputEvent>,
    ui_input: Option<Instant>,
    notices: VecDeque<Notice>,
    pending: BTreeMap<u64, Pending>,
    next_id: u64,
    closing: bool,
    stopped: bool,
    commands: Option<mpsc::SyncSender<Request>>,
    responses: mpsc::Receiver<Response>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Deref for RuntimeHandle {
    type Target = View;
    fn deref(&self) -> &View {
        &self.view
    }
}

fn collect_notices(
    runtime: &mut Runtime,
    last_test: &mut TestStatus,
    passthrough: &mut crate::runtime::passthrough::Tracker,
    tx: &mpsc::Sender<Response>,
    error: Option<&str>,
) {
    if let Some(notice) = passthrough.update(
        &runtime.state,
        runtime.passthrough_epoch(),
        runtime.passthrough_disconnected_epoch(),
    ) {
        let _ = tx.send(Response::Notice(Notice::Passthrough(notice)));
    }
    if let Some(message) = runtime.error.take()
        && Some(message.as_str()) != error
    {
        let _ = tx.send(Response::Notice(Notice::Error(message)));
    }
    if *last_test != runtime.test {
        *last_test = runtime.test.clone();
        if matches!(last_test, TestStatus::Succeeded | TestStatus::Failed(_)) && error.is_none() {
            let _ = tx.send(Response::Notice(Notice::Test(last_test.clone())));
        }
    }
}

impl RuntimeHandle {
    pub fn new(config: Config) -> Result<Self> {
        Self::spawn(config, Runtime::new, Runtime::tick, 64)
    }

    pub fn spawn(
        config: Config,
        create: impl FnOnce(Config) -> Runtime + Send + 'static,
        tick: fn(&mut Runtime),
        capacity: usize,
    ) -> Result<Self> {
        let runtime_config = config.clone();
        let cancel_rect = SharedCancelRect::default();
        let worker_cancel_rect = cancel_rect.clone();
        let (commands, rx) = mpsc::sync_channel::<Request>(capacity);
        let (tx, responses) = mpsc::channel();
        let (started, ready) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("taprelay-runtime".into())
            .spawn(move || {
                let mut runtime = create(runtime_config);
                runtime.bind_cancel_rect(worker_cancel_rect);
                if started.send(View::take(&runtime)).is_err() {
                    return;
                }
                let mut last_test = TestStatus::Idle;
                let mut passthrough = crate::runtime::passthrough::Tracker::default();
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    loop {
                        tick(&mut runtime);
                        collect_notices(&mut runtime, &mut last_test, &mut passthrough, &tx, None);
                        match rx.try_recv() {
                            Ok(request) => {
                                if let Some(boundary) = request.ui_input {
                                    runtime.consume_ui_input_at(boundary);
                                }
                                runtime.window_keys.extend(request.keys);
                                // Window edges accepted before an edit cross the same revision barrier as hook input.
                                tick(&mut runtime);
                                collect_notices(
                                    &mut runtime,
                                    &mut last_test,
                                    &mut passthrough,
                                    &tx,
                                    None,
                                );
                                if request.kind == Kind::Shutdown {
                                    break;
                                }
                                let result = (request.command)(&mut runtime);
                                let error = result.as_ref().err().map(|error| format!("{error:#}"));
                                collect_notices(
                                    &mut runtime,
                                    &mut last_test,
                                    &mut passthrough,
                                    &tx,
                                    error.as_deref(),
                                );
                                if tx
                                    .send(Response::Completed {
                                        id: request.id,
                                        view: View::take(&runtime),
                                        result,
                                    })
                                    .is_err()
                                {
                                    break;
                                }
                            }
                            Err(mpsc::TryRecvError::Disconnected) => break,
                            Err(mpsc::TryRecvError::Empty) => {
                                thread::park_timeout(Duration::from_millis(50))
                            }
                        }
                    }
                }));
                let cleanup =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| runtime.shutdown()));
                collect_notices(&mut runtime, &mut last_test, &mut passthrough, &tx, None);
                let error = (outcome.is_err() || cleanup.is_err()).then(|| {
                    "Runtime worker panicked; unfinished operations were not retried".to_owned()
                });
                let _ = tx.send(Response::Stopped {
                    view: View::take(&runtime),
                    error,
                });
            })?;
        let view = ready.recv().context("Runtime worker failed to start")?;
        Ok(Self {
            mappings_saved: None,
            config,
            view,
            bindings_changed: false,
            saved_bindings: None,
            rules_saved: None,
            cancel_rect,
            window_keys: vec![],
            ui_input: None,
            notices: VecDeque::new(),
            pending: BTreeMap::new(),
            next_id: 0,
            closing: false,
            stopped: false,
            commands: Some(commands),
            responses,
            worker: Some(worker),
        })
    }

    fn update(
        &mut self,
        command: impl FnOnce(&mut Runtime) -> Result<()> + Send + 'static,
    ) -> Result<()> {
        self.enqueue(Kind::Edit, Box::new(command))
    }

    fn enqueue(&mut self, kind: Kind, command: Command) -> Result<()> {
        self.poll();
        anyhow::ensure!(!self.stopped && !self.closing, HandoffError::Stopped);
        if matches!(
            kind,
            Kind::Edit
                | Kind::ToggleFunction(_)
                | Kind::SaveRules
                | Kind::SaveScope(_)
                | Kind::SaveMappings
        ) && (self.edits_blocked()
            || matches!(kind, Kind::ToggleFunction(id) if self.toggling_function(id))
            || matches!(kind, Kind::SaveScope(id) if self.saving_function_scope(id))
            || (kind == Kind::SaveRules && self.saving_foreground_app_rules()))
        {
            return Err(HandoffError::Busy.into());
        }
        if matches!(kind, Kind::Poll | Kind::Cancel)
            && self.pending.values().any(|pending| pending.kind == kind)
        {
            return Ok(());
        }
        let id = self.next_id + 1;
        let request = Request {
            id,
            kind,
            command,
            keys: std::mem::take(&mut self.window_keys),
            ui_input: self.ui_input.take(),
        };
        match self
            .commands
            .as_ref()
            .context("Runtime stopped")?
            .try_send(request)
        {
            Ok(()) => {}
            Err(error) => {
                let (request, reason) = match error {
                    mpsc::TrySendError::Full(request) => (request, HandoffError::QueueFull),
                    mpsc::TrySendError::Disconnected(request) => (request, HandoffError::Stopped),
                };
                self.window_keys = request.keys;
                self.ui_input = request.ui_input;
                return Err(reason.into());
            }
        }
        self.next_id = id;
        self.pending.insert(
            id,
            Pending {
                kind,
                since: Instant::now(),
            },
        );
        if kind == Kind::Shutdown {
            self.closing = true;
        }
        if let Some(worker) = &self.worker {
            worker.thread().unpark();
        }
        Ok(())
    }

    fn apply(&mut self, mut view: View) {
        self.config.custom_mappings = std::mem::take(&mut view.custom_mappings);
        self.bindings_changed |= view.bindings_revision != self.view.bindings_revision;
        self.config.functions = std::mem::take(&mut view.functions);
        self.config.foreground_app_rules = std::mem::take(&mut view.foreground_app_rules);
        self.config.remembered_device = view.remembered_device.take();
        self.view = view;
    }

    pub fn poll(&mut self) {
        loop {
            match self.responses.try_recv() {
                Ok(Response::Completed { id, view, result }) => {
                    let saved = match self.pending.remove(&id).map(|pending| pending.kind) {
                        Some(Kind::SaveMappings) => Some(&mut self.mappings_saved),
                        Some(Kind::SaveRules | Kind::SaveScope(_)) => Some(&mut self.rules_saved),
                        _ => None,
                    };
                    if let Some(saved) = saved {
                        *saved = Some(result.is_ok());
                        if result.is_ok() {
                            self.saved_bindings =
                                Some((view.bindings_revision, view.remembered_device.clone()));
                        }
                    }
                    self.apply(view);
                    if let Err(error) = result {
                        self.notices.push_back(Notice::Error(format!("{error:#}")));
                    }
                }
                Ok(Response::Notice(notice)) => self.notices.push_back(notice),
                Ok(Response::Stopped { view, error }) => {
                    self.apply(view);
                    if let Some(error) = error {
                        self.notices.push_back(Notice::Error(error));
                    }
                    self.mark_stopped();
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    if !self.stopped {
                        self.notices.push_back(Notice::Error(
                            "Runtime worker stopped before completing queued operations".into(),
                        ));
                        self.mark_stopped();
                    }
                    break;
                }
            }
        }
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.is_finished())
        {
            let _ = self.worker.take().unwrap().join();
        }
    }

    fn mark_stopped(&mut self) {
        if self
            .pending
            .values()
            .any(|pending| pending.kind == Kind::SaveMappings)
        {
            self.mappings_saved = Some(false);
        }
        if self.saving_foreground_app_rules() {
            self.rules_saved = Some(false);
        }
        self.stopped = true;
        self.pending.clear();
        self.commands.take();
        *self.cancel_rect.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.window_keys.clear();
        self.view.capture = None;
        self.view.test = TestStatus::Idle;
        self.view.listening = false;
        self.view.passthrough = false;
        self.view.state.input = false;
        self.view.state.ready = false;
    }

    pub fn tick(&mut self) {
        self.poll();
        if !self.stopped
            && !self.closing
            && let Err(error) = self.enqueue(Kind::Poll, Box::new(|_| Ok(())))
        {
            self.notices.push_back(Notice::Error(error.to_string()));
        }
    }
    pub fn busy(&self) -> bool {
        self.pending
            .values()
            .any(|pending| pending.kind != Kind::Poll)
    }
    pub fn edits_blocked(&self) -> bool {
        self.pending.values().any(|pending| {
            !matches!(
                pending.kind,
                Kind::Poll | Kind::ToggleFunction(_) | Kind::SaveScope(_)
            )
        })
    }
    pub fn non_rule_edits_blocked(&self) -> bool {
        self.pending.values().any(|pending| {
            !matches!(
                pending.kind,
                Kind::Poll | Kind::ToggleFunction(_) | Kind::SaveScope(_) | Kind::SaveRules
            )
        })
    }
    pub fn capture_may_be_active(&self) -> bool {
        self.capture().is_some()
            || self
                .pending
                .values()
                .any(|pending| pending.kind == Kind::Edit)
    }
    pub fn toggling_function(&self, id: FunctionId) -> bool {
        self.pending
            .values()
            .any(|pending| pending.kind == Kind::ToggleFunction(id))
    }
    pub fn slow(&self) -> bool {
        self.pending
            .values()
            .any(|pending| pending.since.elapsed() >= Duration::from_secs(5))
    }
    pub fn progress_pending(&self) -> bool {
        self.pending.values().any(|pending| {
            pending.kind != Kind::Poll && pending.since.elapsed() >= Duration::from_millis(300)
        })
    }
    pub fn stopped(&self) -> bool {
        self.stopped
    }
    pub fn exited(&self) -> bool {
        self.stopped && self.worker.is_none()
    }
    pub fn take_notice(&mut self) -> Option<Notice> {
        self.notices.pop_front()
    }
    pub fn take_bindings_changed(&mut self) -> bool {
        std::mem::take(&mut self.bindings_changed)
    }
    pub(crate) fn take_saved_bindings(&mut self) -> Option<(u64, Option<Device>)> {
        self.saved_bindings.take()
    }
    pub fn set_capture_cancel_rect(&self, rect: Option<CaptureCancelRect>) {
        *self.cancel_rect.lock().unwrap_or_else(|e| e.into_inner()) =
            rect.map(CaptureCancelRect::as_tuple);
    }
    pub fn capture_cancel_rect(&self) -> Option<CaptureCancelRect> {
        self.cancel_rect
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .map(CaptureCancelRect::from_tuple)
    }
    #[cfg(test)]
    pub(crate) fn headless_press_key(&mut self, key: u8) -> Result<()> {
        use taprelay_core::{
            input::InputCode,
            input_router::{InputRouter, RoutedInput},
        };

        self.update(move |runtime| {
            let mut router = InputRouter::new(&runtime.functions, runtime.bindings_revision);
            router.update_mappings(&runtime.custom_mappings);
            router.set_foreground_app_rules(&runtime.foreground_app_rules);
            router.set_listening(runtime.listening);
            for down in [true, false] {
                let event = InputEvent {
                    code: InputCode::Key(key),
                    down,
                    captured: Instant::now(),
                };
                runtime.sender.try_send(RoutedInput::Edge {
                    event,
                    result: router.route_event(event),
                })?;
            }
            runtime.headless_tick();
            Ok(())
        })
    }
    #[cfg(test)]
    pub(crate) fn headless_left_click(&mut self, x: i32, y: i32) -> Result<()> {
        self.update(move |runtime| {
            for down in [true, false] {
                runtime.observe_pointer_edge(
                    taprelay_core::input::MouseButton::Left,
                    down,
                    x,
                    y,
                    Instant::now(),
                );
            }
            runtime.headless_tick();
            Ok(())
        })
    }
    pub fn window_key(&mut self, event: InputEvent) {
        if !self.closing && !self.stopped {
            self.window_keys.push(event);
        }
    }
    pub fn consume_ui_input(&mut self) {
        self.ui_input = Some(Instant::now());
    }
    pub fn apply_binding_command(&mut self, command: BindingCommand) -> Result<()> {
        let kind = match command {
            BindingCommand::CancelCapture => Kind::Cancel,
            BindingCommand::SetFunctionEnabled { id, .. } => Kind::ToggleFunction(id),
            _ => Kind::Edit,
        };
        self.enqueue(
            kind,
            Box::new(move |runtime| runtime.apply_binding_command(command)),
        )
    }
    pub fn set_foreground_app_rules(
        &mut self,
        rules: taprelay_core::foreground_app::ForegroundAppRules,
        path: &std::path::Path,
    ) -> Result<()> {
        let mut config = self.config.clone();
        let path = path.to_owned();
        self.enqueue(
            Kind::SaveRules,
            Box::new(move |runtime| {
                config.functions = runtime.functions.clone();
                config.custom_mappings = runtime.custom_mappings.clone();
                for mapping in &mut config.custom_mappings {
                    mapping.groups.retain(|id| rules.groups.contains_key(id));
                }
                config.remembered_device = runtime.remembered_device.clone();
                config.foreground_app_rules = rules;
                // Save validates against these exact functions before atomically
                // replacing the file. A failed write never changes live routing.
                config.save(&path)?;
                runtime.custom_mappings = config.custom_mappings;
                runtime.set_foreground_app_rules(config.foreground_app_rules)
            }),
        )?;
        self.rules_saved = None;
        Ok(())
    }

    pub fn set_function_scope(
        &mut self,
        id: FunctionId,
        groups: BTreeSet<String>,
        path: &std::path::Path,
    ) -> Result<()> {
        let mut config = self.config.clone();
        let path = path.to_owned();
        self.enqueue(
            Kind::SaveScope(id),
            Box::new(move |runtime| {
                config.functions = runtime.functions.clone();
                config.custom_mappings = runtime.custom_mappings.clone();
                config.remembered_device = runtime.remembered_device.clone();
                config.foreground_app_rules = runtime.foreground_app_rules.clone();
                if groups.is_empty() {
                    config.foreground_app_rules.assignments.remove(&id);
                } else {
                    config.foreground_app_rules.assignments.insert(id, groups);
                }
                config.save(&path)?;
                runtime.set_foreground_app_rules(config.foreground_app_rules)
            }),
        )?;
        self.rules_saved = None;
        Ok(())
    }

    pub fn saving_function_scope(&self, id: FunctionId) -> bool {
        self.pending
            .values()
            .any(|pending| pending.kind == Kind::SaveScope(id))
    }

    pub fn saving_foreground_app_rules(&self) -> bool {
        self.pending
            .values()
            .any(|pending| matches!(pending.kind, Kind::SaveRules | Kind::SaveScope(_)))
    }

    pub fn take_foreground_app_rules_saved(&mut self) -> Option<bool> {
        self.rules_saved.take()
    }

    pub fn set_custom_mappings(
        &mut self,
        mappings: Vec<taprelay_core::mapping::CustomMapping>,
        path: &std::path::Path,
    ) -> Result<()> {
        let mut config = self.config.clone();
        let path = path.to_owned();
        self.enqueue(
            Kind::SaveMappings,
            Box::new(move |runtime| {
                config.functions = runtime.functions.clone();
                config.foreground_app_rules = runtime.foreground_app_rules.clone();
                config.remembered_device = runtime.remembered_device.clone();
                config.custom_mappings = mappings;
                config.save(&path)?;
                runtime.custom_mappings = config.custom_mappings;
                runtime.bindings_changed();
                Ok(())
            }),
        )?;
        self.mappings_saved = None;
        Ok(())
    }

    pub fn take_custom_mappings_saved(&mut self) -> Option<bool> {
        self.mappings_saved.take()
    }
    pub fn saving_custom_mappings(&self) -> bool {
        self.pending
            .values()
            .any(|pending| pending.kind == Kind::SaveMappings)
    }
    pub fn shutdown(&mut self) -> Result<()> {
        self.poll();
        if self.closing || self.stopped {
            return Ok(());
        }
        self.enqueue(Kind::Shutdown, Box::new(|_| Ok(())))
    }
    pub fn join_timeout(&mut self, timeout: Duration) -> bool {
        let _ = self.shutdown();
        let deadline = Instant::now() + timeout;
        loop {
            self.poll();
            if self.exited() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
    pub fn stop_for_update(&mut self) -> Result<mpsc::Receiver<Result<()>>> {
        let (done, stopped) = mpsc::channel();
        self.update(move |runtime| {
            let _ = done.send(runtime.stop_for_update());
            Ok(())
        })?;
        Ok(stopped)
    }

    pub fn recover_after_update(&mut self, listening: bool) -> Result<()> {
        if self.exited() {
            *self = Self::new(self.config.clone())?;
        }
        self.update(move |runtime| {
            runtime.start_bluetooth()?;
            runtime.set_listening(listening)
        })
    }
    pub fn resume(&mut self) -> Result<()> {
        self.update(|runtime| {
            runtime.resume_bluetooth()?;
            if runtime.listening {
                runtime.apply_binding_command(BindingCommand::CancelCapture)?;
                runtime.apply_listening(false)?;
            }
            runtime.restore_input()
        })
    }
    pub fn restore_input(&mut self) -> Result<()> {
        self.update(Runtime::restore_input)
    }
    pub fn start_bluetooth(&mut self) -> Result<()> {
        self.update(move |r| r.start_bluetooth())
    }
    pub fn set_listening(&mut self, on: bool) -> Result<()> {
        self.update(move |r| r.set_listening(on))
    }
    pub fn set_passthrough_mouse_report_rate(&mut self, hz: u16) -> Result<()> {
        anyhow::ensure!(
            taprelay_core::passthrough::MOUSE_REPORT_RATES.contains(&hz),
            "Invalid passthrough mouse report rate"
        );
        self.update(move |runtime| {
            runtime.set_passthrough_mouse_report_rate(hz);
            Ok(())
        })?;
        self.config.options.passthrough_mouse_report_rate = hz;
        Ok(())
    }
    pub fn set_passthrough_reverse_scroll(&mut self, reverse: bool) -> Result<()> {
        self.update(move |runtime| {
            runtime.set_passthrough_reverse_scroll(reverse);
            Ok(())
        })?;
        self.config.options.passthrough_reverse_scroll = reverse;
        Ok(())
    }
    pub fn pair(&mut self, id: String) -> Result<()> {
        self.update(move |r| r.pair(id))
    }
    pub fn choose(&mut self, id: String) -> Result<()> {
        self.update(move |r| r.choose(id))
    }
    pub fn disconnect(&mut self) -> Result<()> {
        self.update(move |r| r.disconnect())
    }
    pub fn refresh(&mut self) -> Result<()> {
        self.update(move |r| r.refresh())
    }
    pub fn send(&mut self) -> Result<()> {
        self.update(move |r| r.send())
    }
}
impl Drop for RuntimeHandle {
    fn drop(&mut self) {
        self.commands.take();
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            if worker.is_finished() {
                let _ = worker.join();
            }
        }
    }
}

#[cfg(test)]
mod tests;
