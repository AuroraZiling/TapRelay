use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant, SystemTime},
};

use crate::{
    config::{Config, Geometry, Language, Theme},
    platform::desktop::{DesktopProxy, MainThreadDispatcher},
    presenter::{
        action::Action,
        controller::{Controller, Shell},
    },
    runtime::{Runtime, worker::RuntimeHandle},
    ui::{app::headless_app_with, context::UiCommand},
};
use nsh_core::prelude::*;
use nsh_engine::{Clock, EngineConfig, Idiom, Os};
use nsh_testing::Headless;

use super::support::{TempConfigDir, open, open_with_config};

fn wait_for_quit(app: &mut Headless) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !app.quit() {
        app.run_for(Duration::from_millis(50)).unwrap();
        if app.quit() {
            break;
        }
        assert!(Instant::now() < deadline, "app did not quit");
        std::thread::sleep(Duration::from_millis(5));
    }
}

struct DropFlag(Arc<AtomicBool>);
impl Drop for DropFlag {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

struct ProxySession {
    app: Headless,
    handle: crate::ui::app::HeadlessHandle,
    folder: TempConfigDir,
    main_jobs: mpsc::Receiver<Box<dyn FnOnce() + Send>>,
    errors: Arc<Mutex<Vec<(String, bool)>>>,
    lock_released: Arc<AtomicBool>,
}

impl ProxySession {
    fn open(config: Config, init: impl FnOnce() -> anyhow::Result<()> + Send + 'static) -> Self {
        let folder = TempConfigDir::new();
        let config_path = folder.path().join("config.json");
        config.save(&config_path).unwrap();

        let (tx, main_jobs) = mpsc::channel::<Box<dyn FnOnce() + Send>>();
        let dispatcher: MainThreadDispatcher = Arc::new(move |job| {
            let _ = tx.send(job);
        });
        let lock_released = Arc::new(AtomicBool::new(false));
        let errors: Arc<Mutex<Vec<(String, bool)>>> = Arc::new(Mutex::new(Vec::new()));
        let err_sink = errors.clone();
        let released_at_error = lock_released.clone();
        let reporter = Arc::new(move |message: &str| {
            err_sink.lock().unwrap().push((
                message.to_owned(),
                released_at_error.load(Ordering::Acquire),
            ));
        });

        let proxy = DesktopProxy::new_for_test(dispatcher, init, reporter);
        let guard_flag = lock_released.clone();
        let geometry = Geometry {
            width: 900.0,
            height: 500.0,
            ..config.window
        };
        let mut cfg = config;
        cfg.options.theme = Theme::Light;

        let (root, handle) = headless_app_with(move || {
            let runtime = RuntimeHandle::spawn(
                cfg,
                |config| {
                    let mut runtime = Runtime::new(config);
                    runtime.state.adapter = true;
                    runtime.state.peripheral = true;
                    runtime.state.service = true;
                    runtime.state.broadcasting = true;
                    runtime.headless_tick();
                    runtime
                },
                Runtime::headless_tick,
                64,
            )
            .unwrap();
            let mut controller = Controller::new(
                runtime,
                config_path,
                None,
                Shell::Proxy(proxy),
                Default::default(),
                None,
            )
            .unwrap();
            controller.set_test_instance_guard(DropFlag(guard_flag));
            (controller, geometry)
        });

        let mut engine_config = EngineConfig::new(root);
        engine_config.viewport = Size::new(px(900.0), px(500.0));
        engine_config.clock = Clock::manual(SystemTime::UNIX_EPOCH);
        engine_config.environment.os = if cfg!(target_os = "macos") {
            Os::MacOs
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        };
        engine_config.environment.idiom = Idiom::Desktop;

        let mut app = Headless::start(engine_config).unwrap();
        app.first_render().unwrap();
        Self {
            app,
            handle,
            folder,
            main_jobs,
            errors,
            lock_released,
        }
    }

    fn drain_main_jobs(&self) {
        while let Ok(job) = self.main_jobs.try_recv() {
            job();
        }
    }
}

#[test]
fn tray_init_failure_exits_cleanly_with_visible_error_across_startup_close_and_late_init() {
    // 1. Start hidden enabled + tray init fails before startup decision.
    {
        let mut config = Config::default();
        config.options.language = Language::from_name("en").unwrap();
        config.options.start_hidden = true;
        config.options.close_to_tray = true;
        config.wizard.dismissed = true;

        let mut session = ProxySession::open(config, || anyhow::bail!("tray icon unavailable"));
        session.drain_main_jobs();
        wait_for_quit(&mut session.app);

        assert!(session.lock_released.load(Ordering::Acquire));
        let reported = session.errors.lock().unwrap().clone();
        assert_eq!(reported.len(), 1);
        assert!(reported[0].0.contains("tray icon unavailable"));
        assert!(
            reported[0].1,
            "single-instance lock must be released before reporting fatal error"
        );
        let disk = Config::load(&session.folder.path().join("config.json")).unwrap();
        assert!(disk.options.start_hidden);
        assert!(disk.options.close_to_tray);
    }

    // 2. Normal launch, tray init fails, user clicks window close before tick runs.
    {
        let mut config = Config::default();
        config.options.language = Language::from_name("en").unwrap();
        config.options.start_hidden = false;
        config.options.close_to_tray = true;
        config.wizard.dismissed = true;

        let mut session = ProxySession::open(config, || anyhow::bail!("tray init failed on close"));
        session.handle.with(|ctx| ctx.set_auto_pump(false));
        session.handle.update(true, |controller, ui| {
            controller.tick(ui);
        });
        assert!(!session.handle.read(|c, _| c.hidden));

        session.drain_main_jobs();
        session.app.press_window_close("main").unwrap();
        assert!(!session.handle.read(|c, _| c.hidden));
        session.handle.with(|ctx| ctx.set_auto_pump(true));
        wait_for_quit(&mut session.app);

        assert!(session.lock_released.load(Ordering::Acquire));
        let reported = session.errors.lock().unwrap().clone();
        assert_eq!(reported.len(), 1);
        assert!(reported[0].0.contains("tray init failed on close"));
        assert!(reported[0].1);
        let disk = Config::load(&session.folder.path().join("config.json")).unwrap();
        assert!(!disk.options.start_hidden);
        assert!(disk.options.close_to_tray);
    }

    // 3a. Start hidden enabled, init arrives after startup tick.
    {
        let mut config = Config::default();
        config.options.language = Language::from_name("en").unwrap();
        config.options.start_hidden = true;
        config.options.close_to_tray = true;
        config.wizard.dismissed = true;

        let mut session = ProxySession::open(config, || anyhow::bail!("late tray init failure"));
        session.app.run_for(Duration::from_millis(50)).unwrap();
        assert!(!session.app.quit());
        assert!(session.handle.read(|c, _| c.startup_pending));

        session.drain_main_jobs();
        wait_for_quit(&mut session.app);

        assert!(session.lock_released.load(Ordering::Acquire));
        let reported = session.errors.lock().unwrap().clone();
        assert_eq!(reported.len(), 1);
        assert!(reported[0].0.contains("late tray init failure"));
        assert!(reported[0].1);
        let disk = Config::load(&session.folder.path().join("config.json")).unwrap();
        assert!(disk.options.start_hidden);
    }

    // 3b. Normal launch closed to tray while init is pending, then init fails late.
    {
        let mut config = Config::default();
        config.options.language = Language::from_name("en").unwrap();
        config.options.start_hidden = false;
        config.options.close_to_tray = true;
        config.wizard.dismissed = true;

        let mut session =
            ProxySession::open(config, || anyhow::bail!("late failure after window close"));
        session.app.run_for(Duration::from_millis(50)).unwrap();
        assert!(!session.handle.read(|c, _| c.hidden));
        session.app.press_window_close("main").unwrap();
        assert!(session.handle.read(|c, _| c.hidden));
        assert!(!session.app.quit());

        session.drain_main_jobs();
        wait_for_quit(&mut session.app);

        assert!(session.lock_released.load(Ordering::Acquire));
        let reported = session.errors.lock().unwrap().clone();
        assert_eq!(reported.len(), 1);
        assert!(reported[0].0.contains("late failure after window close"));
        assert!(reported[0].1);
        let disk = Config::load(&session.folder.path().join("config.json")).unwrap();
        assert!(disk.options.close_to_tray);
    }

    // 4. Tray init succeeds: start_hidden stays hidden and can be summoned; close hides and summons.
    {
        let mut config = Config::default();
        config.options.language = Language::from_name("en").unwrap();
        config.options.start_hidden = true;
        config.options.close_to_tray = true;
        config.wizard.dismissed = true;

        let mut session = ProxySession::open(config, || Ok(()));
        session.drain_main_jobs();
        session.app.run_for(Duration::from_millis(50)).unwrap();
        assert!(!session.app.quit());
        assert!(session.handle.read(|c, _| c.hidden && !c.startup_pending));

        session
            .handle
            .dispatch(UiCommand::App(Action::Show, String::new()));
        session.app.run_for(Duration::ZERO).unwrap();
        assert!(!session.handle.read(|c, _| c.hidden));

        session.app.press_window_close("main").unwrap();
        assert!(session.handle.read(|c, _| c.hidden));
        assert!(!session.app.quit());

        session
            .handle
            .dispatch(UiCommand::App(Action::Show, String::new()));
        session.app.run_for(Duration::ZERO).unwrap();
        assert!(!session.handle.read(|c, _| c.hidden));
        assert!(session.errors.lock().unwrap().is_empty());
    }
}

#[test]
fn window_close_preserves_unsaved_mapping_confirmation_and_close_to_tray() {
    let mut session = open();
    session.settle();

    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session
        .app
        .type_text("id:mapping-name", "Unsaved mapping")
        .unwrap();

    session.app.press_window_close("main").unwrap();
    assert_eq!(session.app.screen().matches("id:dialog-cancel"), Ok(true));
    assert!(!session.handle.read(|controller, _| controller.hidden));

    session.app.press("id:dialog-cancel").unwrap();
    assert_eq!(
        session.app.screen().input_text("id:mapping-name"),
        Ok(Some("Unsaved mapping"))
    );

    session.app.press_window_close("main").unwrap();
    assert_eq!(session.app.screen().matches("id:dialog-discard"), Ok(true));
    session.app.press("id:dialog-discard").unwrap();

    let (hidden, stopped, has_draft) = session.handle.read(|controller, _| {
        (
            controller.hidden,
            controller.runtime.stopped(),
            controller.mapping_draft.is_some(),
        )
    });
    assert!(hidden);
    assert!(!stopped);
    assert!(!has_draft);
}

#[test]
fn sidebar_state_is_saved_and_restored_when_the_view_is_recreated() {
    let mut session = open();
    for collapsed in [true, false] {
        session
            .app
            .set_environment("reduceMotion", |env| env.reduce_motion = true)
            .unwrap();
        session.app.press("id:collapse").unwrap();
        assert_eq!(
            session.handle.with(|ctx| ctx.sidebar_collapsed.get()),
            collapsed
        );

        let saved = Config::load(&session.path().join("config.json")).unwrap();
        assert_eq!(saved.options.sidebar_collapsed, collapsed);

        drop(session);
        session = open_with_config(900., 500., saved, None);
        assert_eq!(
            session.handle.with(|ctx| ctx.sidebar_collapsed.get()),
            collapsed
        );
    }
}

#[test]
fn sidebar_toggles_and_navigates_in_both_locales() {
    let mut session = open();
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();

    for language in ["en", "zh-CN"] {
        session.handle.update(true, move |controller, _| {
            controller.runtime.config.options.language = Language::from_name(language).unwrap();
        });
        session.app.run_for(std::time::Duration::ZERO).unwrap();

        assert!(!session.handle.with(|ctx| ctx.sidebar_collapsed.get()));
        let collapse_label = session.handle.with(|ctx| ctx.tr("nav.collapse"));
        let expand_label = session.handle.with(|ctx| ctx.tr("nav.expand"));
        assert_eq!(
            session
                .app
                .screen()
                .accessibility(Some("id:collapse"))
                .unwrap()
                .unwrap()
                .label
                .as_deref(),
            Some(collapse_label.as_str())
        );

        for collapsed in [true, false] {
            session.app.press("id:collapse").unwrap();
            assert_eq!(
                session.handle.with(|ctx| ctx.sidebar_collapsed.get()),
                collapsed
            );
            let expected = if collapsed {
                expand_label.as_str()
            } else {
                collapse_label.as_str()
            };
            assert_eq!(
                session
                    .app
                    .screen()
                    .accessibility(Some("id:collapse"))
                    .unwrap()
                    .unwrap()
                    .label
                    .as_deref(),
                Some(expected)
            );

            for (item, page) in [("id:0-0", 0), ("id:0-1", 1), ("id:0-2", 4), ("id:0-3", 2)] {
                session.app.press(item).unwrap();
                assert_eq!(session.handle.read(|_, ui| ui.page), page);
                assert_eq!(
                    session.handle.with(|ctx| ctx.sidebar_collapsed.get()),
                    collapsed
                );
            }

            session.app.press("id:nav-3").unwrap();
            assert_eq!(session.handle.read(|_, ui| ui.page), 3);
            assert_eq!(session.app.screen().matches("id:page-header"), Ok(true));
        }
    }
}
