use super::*;

use crate::platform::{desktop::DesktopProxy, foreground_apps::RunningApp};

pub enum Shell {
    Native(Desktop),
    Proxy(DesktopProxy),
    Headless {
        autostart: bool,
        foreground: bool,
        running_apps: Vec<String>,
        notifications: std::cell::RefCell<Vec<(String, String)>>,
        bluetooth_settings_opened: bool,
        login_status: Option<desktop::LoginStatus>,
        login_settings_opened: bool,
        notification_permission: desktop::NotificationPermission,
        notification_settings_opened: bool,
    },
}

impl Shell {
    pub fn headless() -> Self {
        Self::Headless {
            autostart: false,
            foreground: true,
            running_apps: Vec::new(),
            notifications: Default::default(),
            bluetooth_settings_opened: false,
            login_status: None,
            login_settings_opened: false,
            notification_permission: Default::default(),
            notification_settings_opened: false,
        }
    }

    pub fn is_headless(&self) -> bool {
        matches!(self, Self::Headless { .. })
    }

    pub fn init_state(&self) -> desktop::DesktopInitState {
        match self {
            Self::Native(_) | Self::Headless { .. } => desktop::DesktopInitState::Ready,
            Self::Proxy(proxy) => proxy.init_state(),
        }
    }

    pub fn error_reporter(&self) -> Option<desktop::ErrorReporter> {
        match self {
            Self::Proxy(proxy) => Some(proxy.error_reporter()),
            Self::Native(_) | Self::Headless { .. } => None,
        }
    }

    pub fn poll_system(&self) {
        if let Self::Proxy(proxy) = self {
            proxy.poll_system();
        }
    }

    pub fn mica_active(&self) -> bool {
        match self {
            Self::Native(_) => desktop::mica_active(),
            Self::Proxy(proxy) => proxy.mica_active(),
            Self::Headless { .. } => false,
        }
    }

    pub fn system_dark(&self) -> bool {
        match self {
            Self::Native(_) => desktop::system_dark(),
            Self::Proxy(proxy) => proxy.system_dark(),
            Self::Headless { .. } => desktop::system_dark(),
        }
    }

    pub fn system_locale_id(&self) -> Option<String> {
        match self {
            Self::Native(_) => desktop::system_locale_id(),
            Self::Proxy(proxy) => proxy.system_locale_id(),
            Self::Headless { .. } => desktop::system_locale_id(),
        }
    }

    pub fn open_settings(&self, target: desktop::SettingsTarget) -> desktop::OpenOutcome {
        match self {
            Self::Native(_) => desktop::OpenOutcome::Completed(desktop::open_settings(target)),
            Self::Proxy(proxy) => proxy.open_settings(target),
            Self::Headless { .. } => desktop::OpenOutcome::Completed(Ok(())),
        }
    }

    pub fn open_url(&self, target: &str) -> desktop::OpenOutcome {
        match self {
            Self::Native(_) => {
                desktop::OpenOutcome::Completed(desktop::open(target).map_err(Into::into))
            }
            Self::Proxy(proxy) => proxy.open_url(target),
            Self::Headless { .. } => desktop::OpenOutcome::Completed(Ok(())),
        }
    }

    pub fn shutdown(&mut self) {
        if let Self::Proxy(proxy) = self {
            proxy.shutdown();
        }
    }

    pub fn shutdown_blocking(&mut self, timeout: Duration) {
        if let Self::Proxy(proxy) = self {
            proxy.shutdown_blocking(timeout);
        }
    }

    pub fn notification_permission(&self) -> desktop::NotificationPermission {
        match self {
            Self::Native(desktop) => desktop.notification_permission(),
            Self::Proxy(proxy) => proxy.notification_permission(),
            Self::Headless {
                notification_permission,
                ..
            } => *notification_permission,
        }
    }

    pub fn notification_settings(&mut self) -> desktop::OpenOutcome {
        match self {
            Self::Native(_) => desktop::OpenOutcome::Completed(desktop::open_settings(
                desktop::SettingsTarget::Notifications,
            )),
            Self::Proxy(proxy) => proxy.open_settings(desktop::SettingsTarget::Notifications),
            Self::Headless {
                notification_settings_opened,
                ..
            } => {
                *notification_settings_opened = true;
                desktop::OpenOutcome::Completed(Ok(()))
            }
        }
    }

    pub fn permission_status(&self) -> (desktop::InputPermissions, desktop::BluetoothPermission) {
        match self {
            Self::Native(_) => desktop::permission_status(),
            Self::Proxy(proxy) => proxy.permission_status(),
            Self::Headless { .. } => (
                desktop::InputPermissions {
                    accessibility: true,
                    monitoring: true,
                    posting: true,
                },
                desktop::BluetoothPermission::Allowed,
            ),
        }
    }

    pub fn login_status(&self) -> desktop::LoginStatus {
        match self {
            Self::Native(_) => desktop::login_status(),
            Self::Proxy(proxy) => proxy.login_status(),
            Self::Headless {
                autostart,
                login_status,
                ..
            } => login_status.unwrap_or(if *autostart {
                desktop::LoginStatus::Enabled
            } else {
                desktop::LoginStatus::Disabled
            }),
        }
    }

    pub fn login_settings(&mut self) -> desktop::OpenOutcome {
        match self {
            Self::Native(_) => desktop::OpenOutcome::Completed(desktop::open_settings(
                desktop::SettingsTarget::LoginItems,
            )),
            Self::Proxy(proxy) => proxy.open_settings(desktop::SettingsTarget::LoginItems),
            Self::Headless {
                login_settings_opened,
                ..
            } => {
                *login_settings_opened = true;
                desktop::OpenOutcome::Completed(Ok(()))
            }
        }
    }

    pub fn update(&mut self, state: u8, tip: &str, listening: bool, labels: [String; 4]) {
        match self {
            Self::Native(desktop) => desktop.update(state, tip, listening, labels),
            Self::Proxy(proxy) => proxy.update(state, tip, listening, labels),
            Self::Headless { .. } => {}
        }
    }

    pub fn foreground_is_ours(&self) -> bool {
        match self {
            Self::Native(_) => desktop::foreground_is_ours(),
            Self::Proxy(proxy) => proxy.foreground_is_ours(),
            Self::Headless { foreground, .. } => *foreground,
        }
    }

    pub fn notify(&self, title: &str, body: &str) -> bool {
        if let Self::Proxy(proxy) = self {
            return proxy.notify(title, body);
        }
        if self.foreground_is_ours() {
            return false;
        }
        match self {
            Self::Native(desktop) => desktop.notify(title, body),
            Self::Proxy(_) => unreachable!(),
            Self::Headless { notifications, .. } => {
                notifications.borrow_mut().push((title.into(), body.into()))
            }
        }
        true
    }

    pub fn running_apps_revision(&self) -> u64 {
        match self {
            Self::Native(_) | Self::Headless { .. } => 0,
            Self::Proxy(proxy) => proxy.running_apps_revision(),
        }
    }

    pub fn cached_running_apps(&self) -> Vec<RunningApp> {
        match self {
            Self::Native(_) => Vec::new(),
            Self::Proxy(proxy) => proxy.cached_running_apps(),
            Self::Headless { running_apps, .. } => running_apps
                .iter()
                .map(|identity| RunningApp {
                    identity: identity.clone(),
                    name: None,
                    path: None,
                })
                .collect(),
        }
    }

    pub fn running_apps(&self) -> Result<Vec<RunningApp>> {
        match self {
            Self::Native(_) => Ok(crate::platform::foreground_apps::running()?),
            Self::Proxy(proxy) => proxy.running_apps(),
            Self::Headless { running_apps, .. } => Ok(running_apps
                .iter()
                .map(|identity| RunningApp {
                    identity: identity.clone(),
                    name: None,
                    path: None,
                })
                .collect()),
        }
    }

    pub fn bluetooth_settings(&mut self) -> desktop::OpenOutcome {
        match self {
            Self::Native(_) => desktop::OpenOutcome::Completed(desktop::open_settings(
                desktop::SettingsTarget::Bluetooth,
            )),
            Self::Proxy(proxy) => proxy.open_settings(desktop::SettingsTarget::Bluetooth),
            Self::Headless {
                bluetooth_settings_opened,
                ..
            } => {
                *bluetooth_settings_opened = true;
                desktop::OpenOutcome::Completed(Ok(()))
            }
        }
    }

    pub fn set_autostart(&mut self, enabled: bool) -> Result<bool> {
        match self {
            Self::Native(_) => {
                desktop::set_autostart(enabled)?;
                Ok(desktop::autostart_enabled())
            }
            Self::Proxy(proxy) => proxy.set_autostart(enabled),
            Self::Headless {
                autostart,
                login_status,
                ..
            } => {
                *autostart = enabled;
                if !enabled {
                    *login_status = None;
                }
                Ok(login_status.unwrap_or(if enabled {
                    desktop::LoginStatus::Enabled
                } else {
                    desktop::LoginStatus::Disabled
                }) == desktop::LoginStatus::Enabled)
            }
        }
    }
}
