use crate::{
    config::{Device, Geometry, Language, Theme as ThemeSetting},
    i18n::{self, keys},
    platform::administrator,
    platform::desktop::{self, Desktop},
    presenter::action::{self, Action},
    presenter::feedback::{FeedbackKind, WaitWarning},
    presenter::presentation::startup::State as StartupState,
    presenter::presentation::{
        BindingCaptureState, BindingRow, FunctionBindingRow, Presentation, ShortcutItem,
        WindowCommand,
    },
    runtime::commands::BindingCommand,
    runtime::worker::{HandoffError, Notice, RuntimeHandle},
    runtime::{CaptureCancelRect, CaptureError, CaptureKind, CapturePhase, TestStatus},
};
use anyhow::{Context, Result, bail};

use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
use taprelay_core::{
    function::{self, FunctionId},
    state::{Target, TransportActivity},
};

mod actions;
mod desktop_shell;
mod groups;
mod lifecycle;
mod mappings;
#[cfg(test)]
mod startup_tests;
mod sync;
mod updates;

pub use desktop_shell::Shell;
pub use groups::{GroupDraft, IconCache};
pub use mappings::MappingDraft;

enum ExitIntent {
    Quit,
    ApplyUpdate(lifecycle::UpdateExit),
    #[cfg(windows)]
    Elevate,
}

pub struct Controller {
    updates: updates::Updates,
    pub mapping_draft: Option<mappings::MappingDraft>,
    pending_mappings: Option<(
        Vec<taprelay_core::mapping::CustomMapping>,
        mappings::MappingSave,
    )>,
    pending_navigation: Option<(Action, String)>,
    last_mapping_capture: u64,
    pub overlay: crate::presenter::overlay::Overlay,
    pub foreground_app_icons: Rc<RefCell<groups::IconCache>>,
    pending_group_rules: Option<taprelay_core::foreground_app::ForegroundAppRules>,
    queued_group_rules: Option<taprelay_core::foreground_app::ForegroundAppRules>,
    direct_group_delete_pending: bool,
    pub runtime: RuntimeHandle,
    pub path: PathBuf,
    logs: Option<tracing_appender::non_blocking::ErrorCounter>,
    log_guard: Option<tracing_appender::non_blocking::WorkerGuard>,
    instance_lock: Option<crate::platform::InstanceLock>,
    #[cfg(test)]
    test_instance_guard: Option<Box<dyn std::any::Any + Send>>,
    latest_geometry: Option<Geometry>,
    pub desktop: Shell,
    pending_opens: Vec<std::sync::mpsc::Receiver<Result<()>>>,
    pub save_pending: bool,
    status: administrator::Status,
    pub fatal: Option<String>,
    desktop_fatal: Option<String>,
    pub passed: bool,
    recovering: bool,
    wait_warning: WaitWarning,
    session_presentation: crate::presenter::presentation::receiver::SessionPresentation,
    pub started: Instant,
    last_slow: Instant,
    stage_key: String,
    stage_since: Instant,
    pub pending_notification: Option<String>,
    feedback_kind: FeedbackKind,
    exit: Option<ExitIntent>,
    last_error: String,
    last_notification: Instant,
    shutdown: bool,
    pub hidden: bool,
    pub startup_pending: bool,
    previous_devices: Option<(
        Vec<Target>,
        Option<String>,
        &'static str,
        crate::presenter::presentation::receiver::RowStatus,
    )>,
    previous_bindings: Option<(u64, &'static str, usize)>,
    previous_checks: Option<([bool; 4], bool, bool, &'static str)>,
    pub system_theme: bool,
    system_language: Option<String>,
    pub last_system_poll: Instant,
    last_ui_sync: Instant,
    last_dropped_logs: usize,
    last_remembered_device: Option<Device>,
    last_running_apps_revision: std::cell::Cell<u64>,
    last_input_permissions_ready: bool,
}
impl Controller {
    pub fn new(
        runtime: RuntimeHandle,
        path: PathBuf,
        logs: Option<tracing_appender::non_blocking::ErrorCounter>,
        desktop: Shell,
        status: administrator::Status,
        fatal: Option<String>,
    ) -> Result<Self> {
        let last_remembered_device = runtime.config.remembered_device.clone();
        let system_theme = desktop.system_dark();
        let system_language = desktop.system_locale_id();
        let last_running_apps_revision = std::cell::Cell::new(desktop.running_apps_revision());
        let last_input_permissions_ready = desktop.permission_status().0.ready();
        let now = Instant::now();
        Ok(Self {
            updates: updates::Updates::new(now, &desktop),
            mapping_draft: None,
            pending_mappings: None,
            pending_navigation: None,
            last_mapping_capture: 0,
            overlay: crate::presenter::overlay::Overlay::default(),
            foreground_app_icons: Rc::new(RefCell::new(groups::IconCache::new())),
            pending_group_rules: None,
            queued_group_rules: None,
            direct_group_delete_pending: false,
            runtime,
            path,
            logs,
            log_guard: None,
            instance_lock: None,
            #[cfg(test)]
            test_instance_guard: None,
            latest_geometry: None,
            desktop,
            pending_opens: Vec::new(),
            save_pending: false,
            status,
            fatal,
            desktop_fatal: None,
            passed: false,
            recovering: false,
            wait_warning: WaitWarning::default(),
            session_presentation:
                crate::presenter::presentation::receiver::SessionPresentation::default(),
            started: now,
            last_slow: now - Duration::from_secs(2),
            stage_key: String::new(),
            stage_since: now,
            pending_notification: None,
            feedback_kind: FeedbackKind::Info,
            exit: None,
            last_error: String::new(),
            last_notification: now - Duration::from_secs(120),
            shutdown: false,
            hidden: true,
            startup_pending: true,
            previous_devices: None,
            previous_bindings: None,
            previous_checks: None,
            system_theme,
            system_language,
            last_system_poll: now,
            last_ui_sync: now,
            last_dropped_logs: 0,
            last_remembered_device,
            last_running_apps_revision,
            last_input_permissions_ready,
        })
    }

    pub fn set_process_guards(
        &mut self,
        log_guard: Option<tracing_appender::non_blocking::WorkerGuard>,
        instance_lock: Option<crate::platform::InstanceLock>,
    ) {
        self.log_guard = log_guard;
        self.instance_lock = instance_lock;
    }

    #[cfg(test)]
    pub fn set_test_instance_guard(&mut self, guard: impl std::any::Any + Send + 'static) {
        self.test_instance_guard = Some(Box::new(guard));
    }

    pub fn take_desktop_fatal_error(&mut self) -> Option<String> {
        self.desktop_fatal.take()
    }

    pub(super) fn track_open(&mut self, outcome: desktop::OpenOutcome) -> Result<()> {
        match outcome {
            desktop::OpenOutcome::Completed(result) => result,
            desktop::OpenOutcome::Pending(rx) => {
                self.pending_opens.push(rx);
                Ok(())
            }
        }
    }

    pub(super) fn poll_pending_opens(&mut self) {
        let mut errors = Vec::new();
        self.pending_opens.retain(|rx| match rx.try_recv() {
            Ok(Ok(())) => false,
            Ok(Err(error)) => {
                errors.push(error);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                errors.push(anyhow::anyhow!("External open task stopped unexpectedly"));
                false
            }
        });
        for error in errors {
            self.command_error(&error);
        }
    }

    pub fn set_geometry(&mut self, geometry: Geometry) {
        self.runtime.config.window = geometry.clone();
        self.latest_geometry = Some(geometry);
        self.save_pending = true;
    }

    pub fn set_capture_cancel_rect(&self, rect: Option<CaptureCancelRect>) {
        self.runtime.set_capture_cancel_rect(rect);
    }

    pub fn mica_active(&self) -> bool {
        self.desktop.mica_active()
    }

    pub fn is_shutdown(&self) -> bool {
        self.shutdown
    }

    pub fn locale(&self) -> &'static str {
        match &self.runtime.config.options.language {
            Language::System => self
                .system_language
                .as_deref()
                .and_then(i18n::resolve)
                .unwrap_or(i18n::locale::SOURCE),
            selected => selected.locale(),
        }
    }

    pub fn tr(&self, key: &str) -> String {
        rust_i18n::t!(crate::i18n::platform_key(key), locale = self.locale()).into_owned()
    }

    pub fn say(&mut self, message: String) {
        self.feedback(FeedbackKind::Info, message);
    }

    fn feedback(&mut self, kind: FeedbackKind, message: String) {
        self.feedback_kind = kind;
        self.pending_notification = Some(message);
    }

    pub(crate) fn take_feedback(&mut self) -> Option<(FeedbackKind, String)> {
        self.pending_notification
            .take()
            .map(|message| (std::mem::take(&mut self.feedback_kind), message))
    }

    pub fn passthrough_feedback(
        &mut self,
        notice: Option<crate::runtime::passthrough::Notice>,
        ui: &Presentation,
    ) {
        if notice.is_some() {
            self.overlay.exit_shortcut = self
                .runtime
                .config
                .functions
                .get(&FunctionId::AppTogglePassthrough)
                .filter(|binding| binding.enabled)
                .and_then(|binding| binding.shortcuts.first())
                .cloned();
        }
        self.overlay.update_with_shell(
            &self.desktop,
            notice,
            self.runtime.config.options.passthrough_overlay && self.exit.is_none(),
            self.locale(),
            ui.overlay_background,
            ui.overlay_foreground,
        );
    }

    pub fn command_error(&mut self, error: &anyhow::Error) {
        let message = match error.downcast_ref::<HandoffError>() {
            Some(HandoffError::Busy) => self.tr(keys::RUNTIME_BUSY),
            Some(HandoffError::Stopped) => self.tr(keys::RUNTIME_STOPPED),
            Some(HandoffError::QueueFull) => self.tr(keys::RUNTIME_QUEUE_FULL),
            None => format!("{error:#}"),
        };
        self.error(&message);
    }

    pub fn error(&mut self, message: &str) {
        tracing::error!("{message}");
        let summary = self.tr(crate::presenter::feedback::operation_error_key(message));
        self.feedback(FeedbackKind::Error, summary.clone());
        self.notify_error(&summary);
    }

    pub fn notify_error(&mut self, summary: &str) {
        if self.runtime.config.options.notifications
            && self.last_notification.elapsed() > Duration::from_secs(60)
            && self.desktop.notify("TapRelay", summary)
        {
            self.last_notification = Instant::now();
        }
    }

    pub fn save_config(&mut self) {
        // Do not race the worker's atomic group save with an older UI snapshot.
        if self.fatal.is_some()
            || self.runtime.saving_foreground_app_rules()
            || self.runtime.saving_custom_mappings()
        {
            return;
        }
        let bindings_changed = self.runtime.take_bindings_changed();
        if let Some((revision, device)) = self.runtime.take_saved_bindings() {
            self.last_remembered_device = device;
            self.save_pending |= revision != self.runtime.bindings_revision;
        } else {
            self.save_pending |= bindings_changed;
        }
        if self.last_remembered_device != self.runtime.config.remembered_device {
            self.last_remembered_device = self.runtime.config.remembered_device.clone();
            self.save_pending = true;
        }
        if std::mem::take(&mut self.save_pending)
            && let Err(e) = self.runtime.config.save(&self.path)
        {
            self.error(&format!("{}: {e:#}", self.tr(keys::ERROR_SAVE)));
        }
    }
}
