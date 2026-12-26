//! App-facing desktop contract
use super::native;
use anyhow::Result;
pub use native::desktop::{
    DesktopEvent, activate_existing, any_input_held, autostart_enabled, events, foreground_is_ours,
    mica_active, open, set_autostart, show_error, system_dark, system_locale_id,
    virtual_key_for_character,
};
#[cfg(windows)]
pub use native::desktop::{
    display_at_position, set_window_visible, ui_input_is_injected, window_client_origin_and_scale,
};
#[cfg(target_os = "macos")]
pub use native::desktop::{
    install_notification_delegate, request_close, request_quit, request_settings, request_show,
    set_app_window_visible,
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

pub fn init_main_thread_prerequisites() -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        native::desktop::init_main_thread_prerequisites()?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    pub privacy_permissions: bool,
    pub login_approval: bool,
    pub notification_permission: bool,
    pub elevation: bool,
    pub subscription_receivers: bool,
}
impl Default for Capabilities {
    fn default() -> Self {
        CAPABILITIES
    }
}
pub const CAPABILITIES: Capabilities = Capabilities {
    privacy_permissions: cfg!(target_os = "macos"),
    login_approval: cfg!(target_os = "macos"),
    notification_permission: cfg!(target_os = "macos"),
    elevation: cfg!(windows),
    subscription_receivers: cfg!(target_os = "macos"),
};
pub use taprelay_core::ports::{
    BluetoothPermission, InputPermissions, LoginStatus, NotificationPermission,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// The shared UI describes macOS-only states even on Windows.
#[cfg_attr(windows, allow(dead_code))]
pub enum SettingsTarget {
    Bluetooth,
    Accessibility,
    InputMonitoring,
    BluetoothPermission,
    Notifications,
    LoginItems,
}

pub fn open_settings(target: SettingsTarget) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        if target == SettingsTarget::LoginItems {
            return Ok(native::desktop::open_login_settings()?);
        }
        Ok(open(match target {
            SettingsTarget::Bluetooth => "x-apple.systempreferences:com.apple.BluetoothSettings",
            SettingsTarget::Accessibility => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
            }
            SettingsTarget::InputMonitoring => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"
            }
            SettingsTarget::BluetoothPermission => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Bluetooth"
            }
            SettingsTarget::Notifications => {
                "x-apple.systempreferences:com.apple.Notifications-Settings.extension"
            }
            SettingsTarget::LoginItems => unreachable!(),
        })?)
    }
    #[cfg(windows)]
    match target {
        SettingsTarget::Bluetooth => Ok(open("ms-settings:bluetooth")?),
        _ => anyhow::bail!("This system setting is unavailable on Windows"),
    }
}

pub fn permission_status() -> (InputPermissions, BluetoothPermission) {
    #[cfg(target_os = "macos")]
    {
        (
            native::input::permission_status(),
            native::desktop::bluetooth_permission(),
        )
    }
    #[cfg(windows)]
    {
        (
            InputPermissions {
                accessibility: true,
                monitoring: true,
                posting: true,
            },
            BluetoothPermission::Unknown,
        )
    }
}
pub fn login_status() -> LoginStatus {
    #[cfg(target_os = "macos")]
    {
        native::desktop::login_status()
    }
    #[cfg(windows)]
    {
        if autostart_enabled() {
            LoginStatus::Enabled
        } else {
            LoginStatus::Disabled
        }
    }
}
pub struct Desktop(native::desktop::Desktop);
impl Desktop {
    pub fn new(labels: [String; 4]) -> Result<Self> {
        Ok(Self(native::desktop::Desktop::new(labels)?))
    }
    pub fn update(&mut self, state: u8, tip: &str, listening: bool, labels: [String; 4]) {
        self.0.update(state, tip, listening, labels);
    }
    pub fn notify(&self, title: &str, body: &str) {
        self.0.notify(title, body);
    }
    pub fn notification_permission(&self) -> NotificationPermission {
        #[cfg(target_os = "macos")]
        {
            self.0.notification_permission()
        }
        #[cfg(windows)]
        {
            NotificationPermission::Unavailable
        }
    }
}

pub struct Overlay(native::overlay::Overlay);
impl Overlay {
    pub fn new() -> Result<Self> {
        Ok(Self(native::overlay::Overlay::new()?))
    }
    pub fn update(
        &mut self,
        locale: &str,
        text: (&str, &str, &str),
        background: [u8; 3],
        foreground: [u8; 3],
        duration: Option<std::time::Duration>,
    ) -> Result<()> {
        Ok(self
            .0
            .update(locale, text, background, foreground, duration)?)
    }
    pub fn hide(&mut self) {
        self.0.hide();
    }
    pub fn is_visible(&self) -> bool {
        self.0.is_visible()
    }
    pub fn tick(&mut self) -> Result<()> {
        Ok(self.0.tick()?)
    }
}

pub type MainThreadDispatcher = Arc<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>;
pub type ErrorReporter = Arc<dyn Fn(&str) + Send + Sync>;
type UrlOpener = Arc<dyn Fn(&str) -> Result<()> + Send + Sync>;
type SettingsOpener = Arc<dyn Fn(SettingsTarget) -> Result<()> + Send + Sync>;

pub enum OpenOutcome {
    Completed(Result<()>),
    Pending(std::sync::mpsc::Receiver<Result<()>>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DesktopInitState {
    Pending,
    Ready,
    Failed(String),
}

struct UiThreadHost {
    desktop: Option<Desktop>,
    overlay: Option<Overlay>,
    snapshot: Arc<DesktopSnapshot>,
}

impl Drop for UiThreadHost {
    fn drop(&mut self) {
        self.desktop.take();
        self.overlay.take();
        self.snapshot.ui_cleaned.store(true, Ordering::Release);
    }
}

thread_local! {
    static UI_HOSTS: RefCell<BTreeMap<u64, UiThreadHost>> = const { RefCell::new(BTreeMap::new()) };
}

pub fn cleanup_ui_thread() {
    UI_HOSTS.with(|hosts| {
        hosts.borrow_mut().clear();
    });
}

static NEXT_PROXY_ID: AtomicU64 = AtomicU64::new(1);

type TrayUpdate = (u8, String, bool, [String; 4]);

struct DesktopSnapshot {
    foreground_is_ours: AtomicBool,
    mica_active: AtomicBool,
    system_dark: AtomicBool,
    system_locale: Mutex<Option<String>>,
    login_status: Mutex<LoginStatus>,
    permissions: Mutex<(InputPermissions, BluetoothPermission)>,
    notification_permission: Mutex<NotificationPermission>,
    running_apps: Mutex<Vec<crate::platform::foreground_apps::RunningApp>>,
    running_apps_revision: AtomicU64,
    #[cfg_attr(windows, allow(dead_code))]
    running_apps_refreshing: AtomicBool,
    pending_tray: Mutex<Option<TrayUpdate>>,
    overlay_visible: AtomicBool,
    refresh_queued: AtomicBool,
    closed: AtomicBool,
    ui_cleaned: AtomicBool,
    init_state: Mutex<DesktopInitState>,
}

impl DesktopSnapshot {
    fn refresh_on_ui_thread(&self, host: Option<&UiThreadHost>) {
        self.foreground_is_ours
            .store(foreground_is_ours(), Ordering::Release);
        self.mica_active.store(mica_active(), Ordering::Release);
        self.system_dark.store(system_dark(), Ordering::Release);
        *self.system_locale.lock().unwrap_or_else(|e| e.into_inner()) = system_locale_id();
        *self.login_status.lock().unwrap_or_else(|e| e.into_inner()) = login_status();
        *self.permissions.lock().unwrap_or_else(|e| e.into_inner()) = permission_status();
        if let Some(desktop) = host.and_then(|host| host.desktop.as_ref()) {
            *self
                .notification_permission
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = desktop.notification_permission();
        }
        if let Some(overlay) = host.and_then(|host| host.overlay.as_ref()) {
            self.overlay_visible
                .store(overlay.is_visible(), Ordering::Release);
        }
    }
}

struct DesktopProxyInner {
    id: u64,
    dispatcher: MainThreadDispatcher,
    error_reporter: ErrorReporter,
    url_opener: UrlOpener,
    settings_opener: SettingsOpener,
    snapshot: Arc<DesktopSnapshot>,
}

impl Drop for DesktopProxyInner {
    fn drop(&mut self) {
        self.shutdown_with_wait(None);
    }
}

impl DesktopProxyInner {
    fn shutdown_with_wait(&self, wait: Option<Duration>) {
        let first_close = !self.snapshot.closed.swap(true, Ordering::AcqRel);
        self.snapshot
            .overlay_visible
            .store(false, Ordering::Release);
        let id = self.id;
        if UI_HOSTS.with(|hosts| hosts.borrow_mut().remove(&id).is_some()) {
            self.snapshot.ui_cleaned.store(true, Ordering::Release);
            return;
        }
        if self.snapshot.ui_cleaned.load(Ordering::Acquire) {
            return;
        }
        match wait {
            Some(timeout) => {
                let (tx, rx) = std::sync::mpsc::sync_channel(1);
                let snapshot = self.snapshot.clone();
                (self.dispatcher)(Box::new(move || {
                    UI_HOSTS.with(|hosts| {
                        hosts.borrow_mut().remove(&id);
                    });
                    snapshot.ui_cleaned.store(true, Ordering::Release);
                    let _ = tx.send(());
                }));
                let _ = rx.recv_timeout(timeout);
            }
            None if first_close => {
                let snapshot = self.snapshot.clone();
                (self.dispatcher)(Box::new(move || {
                    UI_HOSTS.with(|hosts| {
                        hosts.borrow_mut().remove(&id);
                    });
                    snapshot.ui_cleaned.store(true, Ordering::Release);
                }));
            }
            None => {}
        }
    }
}

#[derive(Clone)]
pub struct DesktopProxy {
    inner: Arc<DesktopProxyInner>,
}

impl DesktopProxy {
    pub fn new(dispatcher: MainThreadDispatcher, initial_labels: [String; 4]) -> Self {
        Self::new_with_initializer(
            dispatcher,
            move || Desktop::new(initial_labels).map(Some),
            Arc::new(show_error),
            Arc::new(|target| Ok(open(target)?)),
            Arc::new(open_settings),
        )
    }

    #[cfg(test)]
    pub(crate) fn new_for_test(
        dispatcher: MainThreadDispatcher,
        init: impl FnOnce() -> Result<()> + Send + 'static,
        error_reporter: ErrorReporter,
    ) -> Self {
        Self::new_with_initializer(
            dispatcher,
            move || init().map(|()| None),
            error_reporter,
            Arc::new(|_| Ok(())),
            Arc::new(|_| Ok(())),
        )
    }

    #[cfg(test)]
    pub(crate) fn new_with_openers_for_test(
        dispatcher: MainThreadDispatcher,
        url_opener: impl Fn(&str) -> Result<()> + Send + Sync + 'static,
        settings_opener: impl Fn(SettingsTarget) -> Result<()> + Send + Sync + 'static,
    ) -> Self {
        Self::new_with_initializer(
            dispatcher,
            || Ok(None),
            Arc::new(|_| {}),
            Arc::new(url_opener),
            Arc::new(settings_opener),
        )
    }

    fn new_with_initializer(
        dispatcher: MainThreadDispatcher,
        init: impl FnOnce() -> Result<Option<Desktop>> + Send + 'static,
        error_reporter: ErrorReporter,
        url_opener: UrlOpener,
        settings_opener: SettingsOpener,
    ) -> Self {
        let id = NEXT_PROXY_ID.fetch_add(1, Ordering::Relaxed);
        #[cfg(windows)]
        let initial_foreground = foreground_is_ours();
        #[cfg(not(windows))]
        let initial_foreground = true;
        #[cfg(windows)]
        let initial_running = crate::platform::foreground_apps::running().unwrap_or_default();
        #[cfg(not(windows))]
        let initial_running = Vec::new();

        let initial_running_revision = u64::from(!initial_running.is_empty());

        let snapshot = Arc::new(DesktopSnapshot {
            foreground_is_ours: AtomicBool::new(initial_foreground),
            mica_active: AtomicBool::new(mica_active()),
            system_dark: AtomicBool::new(system_dark()),
            system_locale: Mutex::new(system_locale_id()),
            login_status: Mutex::new(login_status()),
            permissions: Mutex::new(permission_status()),
            notification_permission: Mutex::new(NotificationPermission::Unavailable),
            running_apps: Mutex::new(initial_running),
            running_apps_revision: AtomicU64::new(initial_running_revision),
            running_apps_refreshing: AtomicBool::new(false),
            pending_tray: Mutex::new(None),
            overlay_visible: AtomicBool::new(false),
            refresh_queued: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            ui_cleaned: AtomicBool::new(false),
            init_state: Mutex::new(DesktopInitState::Pending),
        });
        let init_snapshot = snapshot.clone();
        (dispatcher)(Box::new(move || {
            if init_snapshot.closed.load(Ordering::Acquire) {
                init_snapshot.ui_cleaned.store(true, Ordering::Release);
                return;
            }
            let mut desktop = match init() {
                Ok(desktop) => {
                    *init_snapshot
                        .init_state
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = DesktopInitState::Ready;
                    desktop
                }
                Err(error) => {
                    let message = format!("{error:#}");
                    tracing::error!(%error, "Failed to initialize desktop tray integration");
                    *init_snapshot
                        .init_state
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = DesktopInitState::Failed(message);
                    init_snapshot.ui_cleaned.store(true, Ordering::Release);
                    return;
                }
            };
            if let Some(tray) = desktop.as_mut()
                && let Some((state, tip, listening, labels)) = init_snapshot
                    .pending_tray
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take()
            {
                tray.update(state, &tip, listening, labels);
            }
            if let Ok(apps) = crate::platform::foreground_apps::running() {
                *init_snapshot
                    .running_apps
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = apps;
                init_snapshot
                    .running_apps_revision
                    .fetch_add(1, Ordering::Release);
            }
            let host = UiThreadHost {
                desktop,
                overlay: None,
                snapshot: init_snapshot.clone(),
            };
            init_snapshot.refresh_on_ui_thread(Some(&host));
            UI_HOSTS.with(|hosts| {
                hosts.borrow_mut().insert(id, host);
            });
        }));
        Self {
            inner: Arc::new(DesktopProxyInner {
                id,
                dispatcher,
                error_reporter,
                url_opener,
                settings_opener,
                snapshot,
            }),
        }
    }

    pub fn init_state(&self) -> DesktopInitState {
        self.inner
            .snapshot
            .init_state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn error_reporter(&self) -> ErrorReporter {
        self.inner.error_reporter.clone()
    }

    pub fn dispatch(&self, task: impl FnOnce() + Send + 'static) {
        (self.inner.dispatcher)(Box::new(task));
    }

    pub fn poll_system(&self) {
        if self.inner.snapshot.closed.load(Ordering::Acquire)
            || self
                .inner
                .snapshot
                .refresh_queued
                .swap(true, Ordering::AcqRel)
        {
            return;
        }
        let id = self.inner.id;
        let snapshot = self.inner.snapshot.clone();
        self.dispatch(move || {
            UI_HOSTS.with(|hosts| {
                let hosts = hosts.borrow();
                snapshot.refresh_on_ui_thread(hosts.get(&id));
            });
            snapshot.refresh_queued.store(false, Ordering::Release);
        });
    }

    pub fn foreground_is_ours(&self) -> bool {
        #[cfg(windows)]
        {
            let ours = foreground_is_ours();
            self.inner
                .snapshot
                .foreground_is_ours
                .store(ours, Ordering::Release);
            ours
        }
        #[cfg(not(windows))]
        {
            self.poll_system();
            self.inner
                .snapshot
                .foreground_is_ours
                .load(Ordering::Acquire)
        }
    }

    pub fn mica_active(&self) -> bool {
        #[cfg(windows)]
        {
            let active = mica_active();
            self.inner
                .snapshot
                .mica_active
                .store(active, Ordering::Release);
            active
        }
        #[cfg(not(windows))]
        {
            self.inner.snapshot.mica_active.load(Ordering::Acquire)
        }
    }

    pub fn system_dark(&self) -> bool {
        self.inner.snapshot.system_dark.load(Ordering::Acquire)
    }

    pub fn system_locale_id(&self) -> Option<String> {
        self.inner
            .snapshot
            .system_locale
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn login_status(&self) -> LoginStatus {
        *self
            .inner
            .snapshot
            .login_status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    pub fn permission_status(&self) -> (InputPermissions, BluetoothPermission) {
        *self
            .inner
            .snapshot
            .permissions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    pub fn notification_permission(&self) -> NotificationPermission {
        *self
            .inner
            .snapshot
            .notification_permission
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    pub fn update(&self, state: u8, tip: &str, listening: bool, labels: [String; 4]) {
        if self.inner.snapshot.closed.load(Ordering::Acquire) {
            return;
        }
        let should_dispatch = {
            let mut slot = self
                .inner
                .snapshot
                .pending_tray
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let was_empty = slot.is_none();
            *slot = Some((state, tip.to_owned(), listening, labels));
            was_empty
        };
        if should_dispatch {
            let id = self.inner.id;
            let snapshot = self.inner.snapshot.clone();
            self.dispatch(move || {
                let Some((state, tip, listening, labels)) = snapshot
                    .pending_tray
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take()
                else {
                    return;
                };
                UI_HOSTS.with(|hosts| {
                    if let Some(host) = hosts.borrow_mut().get_mut(&id)
                        && let Some(desktop) = host.desktop.as_mut()
                    {
                        desktop.update(state, &tip, listening, labels);
                    }
                });
            });
        }
    }

    pub fn notify(&self, title: &str, body: &str) -> bool {
        if self.foreground_is_ours() || self.inner.snapshot.closed.load(Ordering::Acquire) {
            return false;
        }
        let id = self.inner.id;
        let title = title.to_owned();
        let body = body.to_owned();
        self.dispatch(move || {
            UI_HOSTS.with(|hosts| {
                if let Some(host) = hosts.borrow().get(&id)
                    && let Some(desktop) = host.desktop.as_ref()
                {
                    desktop.notify(&title, &body);
                }
            });
        });
        true
    }

    pub fn running_apps_revision(&self) -> u64 {
        self.inner
            .snapshot
            .running_apps_revision
            .load(Ordering::Acquire)
    }

    pub fn cached_running_apps(&self) -> Vec<crate::platform::foreground_apps::RunningApp> {
        self.inner
            .snapshot
            .running_apps
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    #[cfg(test)]
    pub(crate) fn publish_running_apps_for_test(
        &self,
        apps: Vec<crate::platform::foreground_apps::RunningApp>,
    ) {
        *self
            .inner
            .snapshot
            .running_apps
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = apps;
        self.inner
            .snapshot
            .running_apps_revision
            .fetch_add(1, Ordering::Release);
    }

    pub fn running_apps(&self) -> Result<Vec<crate::platform::foreground_apps::RunningApp>> {
        #[cfg(windows)]
        {
            let apps = crate::platform::foreground_apps::running()?;
            *self
                .inner
                .snapshot
                .running_apps
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = apps.clone();
            self.inner
                .snapshot
                .running_apps_revision
                .fetch_add(1, Ordering::Release);
            Ok(apps)
        }
        #[cfg(not(windows))]
        {
            if native::desktop::is_main_thread() {
                let apps = crate::platform::foreground_apps::running()?;
                *self
                    .inner
                    .snapshot
                    .running_apps
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = apps.clone();
                self.inner
                    .snapshot
                    .running_apps_revision
                    .fetch_add(1, Ordering::Release);
                return Ok(apps);
            }
            if !self
                .inner
                .snapshot
                .running_apps_refreshing
                .swap(true, Ordering::AcqRel)
            {
                let snapshot = self.inner.snapshot.clone();
                let (tx, rx) = std::sync::mpsc::sync_channel(1);
                self.dispatch(move || {
                    let result = crate::platform::foreground_apps::running();
                    if let Ok(apps) = &result {
                        *snapshot
                            .running_apps
                            .lock()
                            .unwrap_or_else(|e| e.into_inner()) = apps.clone();
                        snapshot
                            .running_apps_revision
                            .fetch_add(1, Ordering::Release);
                    }
                    snapshot
                        .running_apps_refreshing
                        .store(false, Ordering::Release);
                    let _ = tx.send(result);
                });
                if let Ok(result) = rx.recv_timeout(Duration::from_millis(25)) {
                    return Ok(result?);
                }
            }
            Ok(self.cached_running_apps())
        }
    }

    pub fn set_autostart(&self, enabled: bool) -> Result<bool> {
        set_autostart(enabled)?;
        let status = login_status();
        *self
            .inner
            .snapshot
            .login_status
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = status;
        Ok(status == LoginStatus::Enabled)
    }

    pub fn open_settings(&self, target: SettingsTarget) -> OpenOutcome {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let opener = self.inner.settings_opener.clone();
        self.dispatch(move || {
            let result = opener(target);
            if let Err(error) = &result {
                tracing::warn!(%error, ?target, "Failed to open system settings");
            }
            let _ = tx.send(result);
        });
        OpenOutcome::Pending(rx)
    }

    pub fn open_url(&self, target: &str) -> OpenOutcome {
        let target = target.to_owned();
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let opener = self.inner.url_opener.clone();
        self.dispatch(move || {
            let result = opener(&target);
            if let Err(error) = &result {
                tracing::warn!(%error, "Failed to open target");
            }
            let _ = tx.send(result);
        });
        OpenOutcome::Pending(rx)
    }

    pub fn overlay_update(
        &self,
        locale: &str,
        (prefix, device, suffix): (&str, &str, &str),
        background: [u8; 3],
        foreground: [u8; 3],
        duration: Option<Duration>,
    ) {
        if self.inner.snapshot.closed.load(Ordering::Acquire) {
            return;
        }
        let id = self.inner.id;
        let snapshot = self.inner.snapshot.clone();
        let locale = locale.to_owned();
        let prefix = prefix.to_owned();
        let device = device.to_owned();
        let suffix = suffix.to_owned();
        self.dispatch(move || {
            UI_HOSTS.with(|hosts| {
                let mut hosts = hosts.borrow_mut();
                let Some(host) = hosts.get_mut(&id) else {
                    return;
                };
                if host.overlay.is_none() {
                    match Overlay::new() {
                        Ok(overlay) => host.overlay = Some(overlay),
                        Err(error) => {
                            tracing::warn!(%error, "Passthrough overlay unavailable");
                            snapshot.overlay_visible.store(false, Ordering::Release);
                            return;
                        }
                    }
                }
                if let Some(overlay) = host.overlay.as_mut() {
                    if let Err(error) = overlay.update(
                        &locale,
                        (&prefix, &device, &suffix),
                        background,
                        foreground,
                        duration,
                    ) {
                        tracing::warn!(%error, "Passthrough overlay update failed");
                        host.overlay = None;
                        snapshot.overlay_visible.store(false, Ordering::Release);
                    } else {
                        snapshot
                            .overlay_visible
                            .store(overlay.is_visible(), Ordering::Release);
                    }
                }
            });
        });
    }

    pub fn overlay_hide(&self) {
        self.inner
            .snapshot
            .overlay_visible
            .store(false, Ordering::Release);
        if self.inner.snapshot.closed.load(Ordering::Acquire) {
            return;
        }
        let id = self.inner.id;
        self.dispatch(move || {
            UI_HOSTS.with(|hosts| {
                if let Some(host) = hosts.borrow_mut().get_mut(&id)
                    && let Some(overlay) = host.overlay.as_mut()
                {
                    overlay.hide();
                }
            });
        });
    }

    pub fn overlay_is_visible(&self) -> bool {
        self.inner.snapshot.overlay_visible.load(Ordering::Acquire)
    }

    pub fn shutdown(&self) {
        self.inner.shutdown_with_wait(None);
    }

    pub fn shutdown_blocking(&self, timeout: Duration) {
        self.inner.shutdown_with_wait(Some(timeout));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn desktop_proxy_coalesces_tray_updates_and_never_blocks_before_ui_turn_drains() {
        let (tx, rx) = mpsc::channel::<Box<dyn FnOnce() + Send>>();
        let dispatcher: MainThreadDispatcher = Arc::new(move |job| {
            let _ = tx.send(job);
        });
        let proxy = DesktopProxy::new(
            dispatcher,
            ["Open".into(), "Start".into(), "Stop".into(), "Quit".into()],
        );
        proxy.update(
            0,
            "first",
            false,
            ["Open".into(), "Start".into(), "Stop".into(), "Quit".into()],
        );
        proxy.update(
            2,
            "second",
            true,
            ["Open".into(), "Start".into(), "Stop".into(), "Quit".into()],
        );
        proxy.poll_system();
        proxy.poll_system();
        let pending = proxy
            .inner
            .snapshot
            .pending_tray
            .lock()
            .unwrap()
            .as_ref()
            .map(|(state, tip, listening, _)| (*state, tip.clone(), *listening));
        assert_eq!(pending, Some((2, "second".into(), true)));
        proxy.shutdown();
        let jobs: Vec<_> = rx.try_iter().collect();
        assert_eq!(jobs.len(), 4);
    }

    #[test]
    fn desktop_proxy_shutdown_blocking_waits_for_ui_thread_teardown() {
        let (tx, rx) = mpsc::channel::<Box<dyn FnOnce() + Send>>();
        let ui_worker = std::thread::spawn(move || {
            while let Ok(job) = rx.recv() {
                job();
            }
        });
        let tx_dispatch = tx.clone();
        let dispatcher: MainThreadDispatcher = Arc::new(move |job| {
            let _ = tx_dispatch.send(job);
        });
        let proxy = DesktopProxy::new(
            dispatcher,
            ["Open".into(), "Start".into(), "Stop".into(), "Quit".into()],
        );
        proxy.shutdown_blocking(Duration::from_secs(2));
        assert!(proxy.inner.snapshot.ui_cleaned.load(Ordering::Acquire));
        drop(proxy);
        drop(tx);
        ui_worker.join().unwrap();
    }
}
