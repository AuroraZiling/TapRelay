pub mod action;
pub mod controller;
pub mod feedback;
pub mod options;
pub mod overlay;
pub mod presentation;
pub mod ripple;

pub mod bootstrap {
    pub use super::options;
}

use crate::{
    config::{self, Config, Language},
    i18n::{self, locale, resolve},
    installation, logging,
    platform::{InstanceLock, administrator, bluetooth_worker, desktop},
    runtime::worker::RuntimeHandle,
};
use anyhow::{Result, bail};
use options::{PrivilegeMode, StartupOptions, parse_startup_options, should_request_admin};
use std::path::PathBuf;

pub fn dispatch_worker_and_hooks() {
    dispatch_worker_and_hooks_with_unregister(None);
}

pub fn dispatch_worker_and_hooks_with_unregister(unregister_arg: Option<&'static str>) {
    if std::env::args().nth(1).as_deref() == Some("--bluetooth-worker") {
        let args: Vec<_> = std::env::args().skip(2).collect();
        if let Err(error) = logging::init_worker(&args) {
            eprintln!("Bluetooth worker logging: {error:#}");
            std::process::exit(2);
        }
        let code = match bluetooth_worker::run_child() {
            Ok(()) => 0,
            Err(error) => {
                tracing::error!(%error, "Bluetooth worker failed");
                1
            }
        };
        std::process::exit(code);
    }
    installation::run_hooks_with_unregister(unregister_arg);
}

pub struct PreGui {
    pub startup: StartupOptions,
    pub config: Config,
    pub path: PathBuf,
    pub status: administrator::Status,
    pub startup_error: Option<String>,
    pub locale: &'static str,
    pub show_update: bool,
    pub logs: Option<tracing_appender::non_blocking::ErrorCounter>,
    pub log_guard: Option<tracing_appender::non_blocking::WorkerGuard>,
    pub instance_lock: InstanceLock,
}

impl PreGui {
    pub fn into_controller(self, shell: controller::Shell) -> Result<controller::Controller> {
        let mut controller = controller::Controller::new(
            RuntimeHandle::new(self.config)?,
            self.path,
            self.logs,
            shell,
            self.status,
            self.startup_error,
        )?;
        controller.set_process_guards(self.log_guard, Some(self.instance_lock));
        if self.show_update {
            controller.startup_pending = false;
            controller.hidden = false;
        }
        if controller.fatal.is_none() {
            #[cfg(windows)]
            if let Some((tag, _)) = &self.startup.confirmed_update {
                controller.resume_confirmed_update(tag);
            }
            controller.runtime.start_bluetooth()?;
        }
        Ok(controller)
    }

    pub fn tray_labels(&self) -> [String; 4] {
        i18n::tray_labels(self.locale)
    }
}

pub fn pre_gui() -> Result<Option<PreGui>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    pre_gui_from_args(&args)
}

pub fn pre_gui_from_args(args: &[String]) -> Result<Option<PreGui>> {
    let startup = parse_startup_options(args)?;
    #[cfg(target_os = "macos")]
    if startup.privilege != PrivilegeMode::Config || startup.handoff.is_some() {
        bail!("--admin, --user and --handoff are Windows-only options");
    }
    logging::configure_level(startup.log_level)?;
    if let Some(pid) = startup.handoff {
        #[cfg(windows)]
        if let Some((_, nonce)) = &startup.confirmed_update {
            administrator::accept_update_handoff(pid, nonce)?;
        } else {
            administrator::wait_for_parent(pid)?;
        }
        #[cfg(not(windows))]
        administrator::wait_for_parent(pid)?;
    } else if desktop::activate_existing() {
        return Ok(None);
    }
    let path = config::path()?;
    let loaded = Config::load(&path);
    let status = administrator::status()?;
    let needs_admin = cfg!(windows)
        && should_request_admin(
            startup.privilege,
            loaded.as_ref().is_ok_and(|c| c.options.always_admin),
        );
    if startup.handoff.is_none() && needs_admin && !status.elevated {
        match administrator::restart() {
            Ok(true) => return Ok(None),
            Ok(false) if startup.privilege == PrivilegeMode::Admin => {
                bail!("Administrator privileges are required when starting with --admin")
            }
            Ok(false) => {}
            Err(error) => desktop::show_error(&format!(
                "Administrator request failed; continuing normally.\n{error:#}"
            )),
        }
    }
    let instance_lock = match InstanceLock::acquire() {
        Ok(instance) => instance,
        Err(error) => {
            if desktop::activate_existing() {
                return Ok(None);
            }
            return Err(error.into());
        }
    };
    let mut startup_error = loaded.as_ref().err().map(|e| format!("{e:#}"));
    if let Err(error) = config::check_writable(&path) {
        startup_error = Some(format!("{error:#}"));
    }
    let mut config = loaded.unwrap_or_default();
    config.options.autostart = desktop::autostart_enabled();
    let (logs, log_guard) = match logging::init(&path) {
        Ok((logs, guard)) => (Some(logs), Some(guard)),
        Err(error) => {
            startup_error = Some(format!("Cannot open logs: {error:#}"));
            (None, None)
        }
    };
    tracing::info!(
        version = crate::constants::VERSION,
        elevated = status.elevated,
        account_admin = status.account_admin,
        "TapRelay started"
    );
    let locale = match &config.options.language {
        Language::System => desktop::system_locale_id()
            .as_deref()
            .and_then(resolve)
            .unwrap_or(locale::SOURCE),
        selected => selected.locale(),
    };
    #[cfg(windows)]
    let show_update = startup.confirmed_update.is_some();
    #[cfg(not(windows))]
    let show_update = false;
    Ok(Some(PreGui {
        startup,
        config,
        path,
        status,
        startup_error,
        locale,
        show_update,
        logs,
        log_guard,
        instance_lock,
    }))
}
