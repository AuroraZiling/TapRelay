use super::*;
use crate::config::Config;
use crate::runtime::Runtime;
use taprelay_core::state::Snapshot;

pub(super) fn controller(state: Snapshot) -> (Controller, tempfile::TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let mut config = Config::default();
    config.options.language = Language::from_name("en").unwrap();
    config.options.notifications = false;
    config.options.auto_listen = false;
    config.wizard.dismissed = true;
    let runtime = RuntimeHandle::spawn(
        config,
        move |config| {
            let mut runtime = Runtime::new(config);
            runtime.state = state;
            runtime
        },
        Runtime::headless_tick,
        64,
    )
    .unwrap();
    let controller = Controller::new(
        runtime,
        folder.path().join("config.json"),
        None,
        Shell::Headless {
            autostart: false,
            foreground: false,
            running_apps: Vec::new(),
            notifications: Default::default(),
            bluetooth_settings_opened: false,
            login_status: None,
            login_settings_opened: false,
            notification_permission: Default::default(),
            notification_settings_opened: false,
        },
        Default::default(),
        None,
    )
    .unwrap();
    (controller, folder)
}

pub(super) fn ready() -> Snapshot {
    Snapshot {
        adapter: true,
        peripheral: true,
        service: true,
        broadcasting: true,
        ..Default::default()
    }
}

#[test]
fn bluetooth_settings_open_without_transport_after_startup_failure() {
    let (mut controller, _folder) = controller(Snapshot {
        last_error: Some("Bluetooth unavailable".into()),
        ..Default::default()
    });
    let mut ui = Presentation::default();
    controller.tick(&mut ui);
    assert_eq!(controller.startup_state(), StartupState::Failed);
    controller
        .action(&mut ui, Action::BluetoothSettings, "")
        .unwrap();
    assert!(matches!(
        controller.desktop,
        Shell::Headless {
            bluetooth_settings_opened: true,
            ..
        }
    ));
}

#[test]
#[cfg(windows)]
fn incomplete_checks_keep_startup_pending_without_a_presentation_delay() {
    for completed in 0..4 {
        let (mut controller, _folder) = controller(Snapshot {
            adapter: completed >= 1,
            peripheral: completed >= 2,
            service: completed >= 3,
            ..Default::default()
        });
        let mut ui = Presentation::default();
        for elapsed in [
            Duration::ZERO,
            Duration::from_secs(1),
            Duration::from_secs(29),
        ] {
            controller.started = Instant::now() - elapsed;
            controller.tick(&mut ui);
            assert_eq!(controller.startup_state(), StartupState::Checking);
            assert!(controller.startup_pending);
            assert!(controller.hidden);
            assert_eq!(ui.window_command, None);
            assert!(ui.busy);
        }
    }
}

#[test]
fn completed_checks_apply_start_hidden_only_after_the_wizard_was_dismissed() {
    for start_hidden in [false, true] {
        for dismissed in [false, true] {
            let (mut controller, _folder) = controller(ready());
            controller.runtime.config.options.start_hidden = start_hidden;
            controller.runtime.config.wizard.dismissed = dismissed;
            let mut ui = Presentation::default();
            controller.tick(&mut ui);
            let hidden = start_hidden && dismissed;
            assert_eq!(controller.startup_state(), StartupState::Ready);
            assert!(!controller.startup_pending);
            assert_eq!(controller.hidden, hidden);
            assert_eq!(ui.mode, if dismissed { 2 } else { 1 });
            assert_eq!(ui.window_command, (!hidden).then_some(WindowCommand::Show));

            ui.window_command = None;
            controller.tick(&mut ui);
            assert_eq!(ui.window_command, None);
        }
    }
}

#[test]
fn startup_errors_show_the_window_even_when_start_hidden_is_enabled() {
    for fatal in [false, true] {
        let (mut controller, _folder) = controller(Snapshot {
            last_error: (!fatal).then(String::new),
            ..ready()
        });
        controller.fatal = fatal.then(String::new);
        controller.runtime.config.options.start_hidden = true;
        let mut ui = Presentation::default();
        controller.tick(&mut ui);
        assert_eq!(controller.startup_state(), StartupState::Failed);
        assert_eq!(controller.passed, cfg!(target_os = "macos") && !fatal);
        assert!(!controller.hidden);
        assert!(!controller.startup_pending);
        assert_eq!(ui.window_command, Some(WindowCommand::Show));
        assert!(!ui.problem.is_empty());
    }
}

#[test]
fn failure_takes_priority_over_previously_passed_checks() {
    let (mut controller, _folder) = controller(ready());
    controller.passed = true;
    controller.fatal = Some("Configuration failed".into());
    controller.runtime.config.options.start_hidden = true;
    let mut ui = Presentation::default();
    controller.tick(&mut ui);
    assert_eq!(controller.startup_state(), StartupState::Failed);
    assert_eq!(ui.window_command, Some(WindowCommand::Show));
    assert!(!controller.hidden);
}

#[test]
#[cfg(windows)]
fn startup_timeout_is_a_failure_instead_of_a_presentation_delay() {
    let (mut controller, _folder) = controller(Snapshot::default());
    controller.started = Instant::now() - Duration::from_secs(31);
    controller.runtime.config.options.start_hidden = true;
    let mut ui = Presentation::default();
    controller.tick(&mut ui);
    assert_eq!(controller.startup_state(), StartupState::Failed);
    assert_eq!(ui.window_command, Some(WindowCommand::Show));
    assert!(!ui.busy);
    assert!(ui.checks.iter().any(|row| row.state == 3));
}

#[test]
#[cfg(target_os = "macos")]
fn denied_or_pending_bluetooth_permissions_leave_configuration_accessible() {
    for error in [None, Some("Bluetooth permission denied".into())] {
        let (mut controller, _folder) = controller(Snapshot {
            last_error: error,
            ..Default::default()
        });
        let mut ui = Presentation::default();
        controller.tick(&mut ui);
        assert_eq!(ui.mode, 2);
        assert!(!controller.hidden);
        assert!(!ui.ready);
        assert!(!ui.busy);
        assert!(!ui.bluetooth_available);
        assert_eq!(ui.window_command, Some(WindowCommand::Show));
    }
}

#[test]
fn stopped_worker_cannot_pass_startup_with_stale_success_flags() {
    let (mut controller, _folder) = controller(ready());
    controller.runtime.config.options.start_hidden = true;
    controller.runtime.shutdown().unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while !controller.runtime.stopped() {
        controller.runtime.poll();
        assert!(Instant::now() < deadline, "runtime did not stop");
        std::thread::yield_now();
    }
    let mut ui = Presentation::default();
    controller.tick(&mut ui);
    assert_eq!(controller.startup_state(), StartupState::Failed);
    assert!(!controller.passed);
    assert_eq!(ui.window_command, Some(WindowCommand::Show));
}

#[test]
fn startup_completion_keeps_a_manually_opened_window_visible() {
    let (mut controller, _folder) = controller(ready());
    controller.runtime.config.options.start_hidden = true;
    let mut ui = Presentation::default();
    controller.action(&mut ui, Action::Show, "").unwrap();
    assert_eq!(ui.window_command.take(), Some(WindowCommand::Show));
    controller.tick(&mut ui);
    assert_eq!(controller.startup_state(), StartupState::Ready);
    assert!(!controller.hidden);
    assert_eq!(ui.window_command, None);
}

#[test]
fn recovery_keeps_a_window_opened_for_startup_failure_visible() {
    let (mut controller, _folder) = controller(ready());
    controller.runtime.config.options.start_hidden = true;
    controller.fatal = Some("Startup failed".into());
    let mut ui = Presentation::default();
    controller.tick(&mut ui);
    assert_eq!(ui.window_command.take(), Some(WindowCommand::Show));
    controller.fatal = None;
    controller.tick(&mut ui);
    assert_eq!(controller.startup_state(), StartupState::Ready);
    assert!(!controller.hidden);
    assert_eq!(ui.window_command, None);
}

#[test]
fn wake_does_not_leave_a_paused_receiver_in_recovery() {
    let (mut app, _folder) = controller(Snapshot {
        adapter: true,
        peripheral: true,
        service_paused: true,
        ..Default::default()
    });
    app.passed = true;
    app.recovering = true;
    let mut ui = Presentation::default();
    app.tick(&mut ui);
    assert!(!app.recovering);
    assert!(!ui.problem_busy);
}

#[test]
fn permission_grants_restore_input_without_restarting_bluetooth_or_overriding_pause() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use taprelay_core::{command::QueuedCommand, ports::BackendError};
    use tokio::sync::oneshot;

    struct CountingTransport(Arc<AtomicUsize>);
    impl crate::platform::Transport for CountingTransport {
        fn snapshot(&mut self) -> Option<Snapshot> {
            None
        }
        fn refresh(&self) -> Result<()> {
            Ok(())
        }
        fn restart(&self) -> Result<u64> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(0)
        }
        fn select(&self, _: String) -> Result<u64> {
            Ok(0)
        }
        fn invalidate(&self) {}
        fn send(&self, _: QueuedCommand) -> Result<oneshot::Receiver<Result<(), BackendError>>> {
            let (tx, rx) = oneshot::channel();
            let _ = tx.send(Ok(()));
            Ok(rx)
        }
    }

    let restarts = Arc::new(AtomicUsize::new(0));
    let restarts_worker = restarts.clone();
    let folder = tempfile::tempdir().unwrap();
    let mut config = Config::default();
    config.options.language = Language::from_name("en").unwrap();
    config.options.notifications = false;
    config.options.auto_listen = false;
    config.wizard.dismissed = true;
    let runtime = RuntimeHandle::spawn(
        config,
        move |config| {
            let mut runtime = Runtime::new(config);
            runtime.state = ready();
            runtime.set_headless_transport(Box::new(CountingTransport(restarts_worker)));
            runtime
        },
        Runtime::headless_tick,
        64,
    )
    .unwrap();
    let mut controller = Controller::new(
        runtime,
        folder.path().join("config.json"),
        None,
        Shell::headless(),
        Default::default(),
        None,
    )
    .unwrap();
    controller.passed = true;

    let mut ui = Presentation::default();
    ui.capabilities.privacy_permissions = true;
    controller.sync(&mut ui);
    assert!(ui.input_permissions_ready);
    assert!(!controller.runtime.busy());
    assert_eq!(restarts.load(Ordering::SeqCst), 0);

    controller.last_input_permissions_ready = false;
    controller.runtime.set_listening(false).unwrap();
    controller.sync(&mut ui);
    assert!(
        !controller.last_input_permissions_ready,
        "a busy runtime must not consume the grant"
    );
    let deadline = Instant::now() + Duration::from_secs(3);
    while controller.runtime.busy() {
        controller.runtime.poll();
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
    controller.sync(&mut ui);
    assert!(controller.last_input_permissions_ready);
    assert!(controller.runtime.busy());
    let deadline = Instant::now() + Duration::from_secs(3);
    while controller.runtime.busy() {
        controller.runtime.poll();
        assert!(Instant::now() < deadline, "resume did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!controller.runtime.listening);
    assert_eq!(restarts.load(Ordering::SeqCst), 0);
    controller.sync(&mut ui);
    assert!(!controller.runtime.busy());
}

#[test]
fn worker_config_saves_do_not_trigger_a_second_write_but_later_edits_persist() {
    use taprelay_core::{
        foreground_app::ForegroundAppGroup,
        function::Shortcut,
        mapping::{CustomMapping, MappingOutput},
    };

    fn wait_for_worker(controller: &mut Controller) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while controller.runtime.busy() {
            controller.runtime.poll();
            assert!(Instant::now() < deadline, "worker did not finish");
            std::thread::yield_now();
        }
        assert!(controller.runtime.take_notice().is_none());
    }

    fn finish_save(controller: &mut Controller) {
        wait_for_worker(controller);
        let mut marked = std::fs::read(&controller.path).unwrap();
        marked.push(b' ');
        std::fs::write(&controller.path, &marked).unwrap();
        controller.save_config();
        assert!(
            std::fs::read(&controller.path).unwrap() == marked,
            "the presenter rewrote the worker's saved configuration"
        );
    }

    let (mut controller, _folder) = controller(ready());
    let path = controller.path.clone();
    let mut rules = controller.runtime.config.foreground_app_rules.clone();
    rules.groups.insert(
        "games".into(),
        ForegroundAppGroup {
            name: "Games".into(),
            foreground_apps: vec![],
        },
    );
    controller
        .runtime
        .set_foreground_app_rules(rules, &path)
        .unwrap();
    finish_save(&mut controller);

    let toggle = |enabled| BindingCommand::SetFunctionEnabled {
        id: FunctionId::MediaMute,
        enabled,
    };
    controller
        .runtime
        .apply_binding_command(toggle(true))
        .unwrap();
    controller
        .runtime
        .set_function_scope(FunctionId::MediaMute, ["games".into()].into(), &path)
        .unwrap();
    finish_save(&mut controller);
    assert!(Config::load(&path).unwrap().functions[&FunctionId::MediaMute].enabled);

    let mapping = CustomMapping {
        id: 1,
        name: "Zoom".into(),
        enabled: true,
        shortcuts: vec![Shortcut::keyboard(Default::default(), 0x77)],
        output: MappingOutput::Keyboard {
            usage: 5,
            modifiers: 0,
        },
        groups: Default::default(),
    };
    controller
        .runtime
        .set_custom_mappings(vec![mapping], &path)
        .unwrap();
    finish_save(&mut controller);

    controller
        .runtime
        .set_function_scope(FunctionId::MediaMute, Default::default(), &path)
        .unwrap();
    controller
        .runtime
        .apply_binding_command(toggle(false))
        .unwrap();
    wait_for_worker(&mut controller);
    controller.save_config();
    let saved = Config::load(&path).unwrap();
    assert!(!saved.functions[&FunctionId::MediaMute].enabled);
    assert_eq!(saved.custom_mappings.len(), 1);
}
