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
use taprelay_core::{
    function::{ModifierSet, PrimaryInput, Shortcut},
    mapping::{CustomMapping, MappingOutput},
};

use super::support::{TempConfigDir, TestSession, open, open_with_config};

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

fn config_with_saved_mapping(name: &str) -> Config {
    let mut config = Config::default();
    config.options.language = Language::from_name("en").unwrap();
    config.options.notifications = false;
    config.wizard.dismissed = true;
    config.custom_mappings.push(CustomMapping {
        id: 1,
        name: name.to_owned(),
        enabled: true,
        shortcuts: vec![Shortcut::new(
            ModifierSet::default(),
            PrimaryInput::Keyboard { key: 0x70 },
        )],
        output: MappingOutput::Keyboard {
            usage: 0x04,
            modifiers: 0,
        },
        groups: Default::default(),
    });
    config
}

fn open_mapping_editor_with_dirty_name(name: &str, edited: &str) -> TestSession {
    let config = config_with_saved_mapping(name);
    let mut session = open_with_config(900., 500., config.clone(), None);
    config.save(&session.path().join("config.json")).unwrap();
    session.settle();

    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-edit-1").unwrap();
    session.app.type_text("id:mapping-name", edited).unwrap();
    session
}

#[test]
fn mapping_header_names_the_editor_and_explains_the_back_button() {
    let mut session = open_with_config(900., 500., config_with_saved_mapping("Playback"), None);
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    let back = session.handle.read(|c, _| c.tr("common.back"));
    for (trigger, title) in [
        ("id:mapping-create", "mappings.new"),
        ("id:mapping-edit-1", "mappings.edit"),
    ] {
        session.app.press(trigger).unwrap();
        let heading = session
            .app
            .screen()
            .accessibility(Some("id:page-heading-row >> role:header >> nth=0"))
            .unwrap()
            .unwrap();
        assert_eq!(heading.name, session.handle.read(move |c, _| c.tr(title)));
        let button = session
            .app
            .screen()
            .accessibility(Some("id:mapping-back"))
            .unwrap()
            .unwrap();
        assert_eq!(button.role, Some(AccessibilityRole::Button));
        assert_eq!(button.name, back);
        session.app.hover("id:mapping-back").unwrap();
        session.app.wait(Duration::from_millis(600)).unwrap();
        assert!(session.app.screen().shows(&back));
        session.app.press("id:mapping-back").unwrap();
        session.settle();
        assert!(!session.app.screen().matches("id:mapping-back").unwrap());
        assert!(session.app.screen().matches(trigger).unwrap());
    }
}

#[test]
fn escape_only_closes_the_visible_mapping_editor_and_keeps_saved_group_name() {
    let mut session = open();
    session.settle();
    session.app.press("id:0-2").unwrap();
    session.settle();
    session.app.press("id:group-create").unwrap();
    session.app.clear("id:group-name").unwrap();
    session.app.type_text("id:group-name", "Editors").unwrap();

    session.app.press("id:nav-3").unwrap();
    session.settle();
    session.app.press_key("escape").unwrap();
    assert!(session.handle.read(|_, ui| ui.groups.editor_open));

    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session.app.press_key("escape").unwrap();
    session.settle();
    assert!(session.app.screen().matches("id:mapping-create").unwrap());
    session.app.press("id:0-2").unwrap();
    assert_eq!(
        session.app.screen().input_text("id:group-name"),
        Ok(Some("Editors"))
    );
}

#[test]
fn settings_menu_stops_output_capture_and_guards_the_mapping_draft() {
    let mut session = open_mapping_editor_with_dirty_name("Original", " Edited");
    session.app.press("id:mapping-record-output").unwrap();
    session.wait_until(|c, _| c.recording() && c.runtime.capture_cancel_rect().is_some());
    let original = session.handle.read(|_, ui| ui.mapping.selected_output);
    let settings = UiCommand::App(Action::ShowSettings, String::new());
    session.handle.dispatch(settings.clone());
    session.settle();
    assert!(!session.handle.read(|c, _| c.recording()));
    assert_eq!(
        session.handle.read(|c, _| c.runtime.capture_cancel_rect()),
        None
    );
    assert!(
        session
            .app
            .screen()
            .matches("id:mapping-leave-dialog")
            .unwrap()
    );
    session.app.press("id:dialog-cancel").unwrap();
    assert_eq!(
        session.app.screen().input_text("id:mapping-name"),
        Ok(Some("Original Edited"))
    );
    assert_eq!(
        session.handle.read(|_, ui| ui.mapping.selected_output),
        original
    );

    session.handle.dispatch(settings);
    session.settle();
    session.app.press("id:dialog-discard").unwrap();
    session.settle();
    assert!(session.app.screen().matches("id:settings").unwrap());
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(saved.custom_mappings[0].name, "Original");
}

#[test]
fn settings_menu_leaves_a_clean_editor_without_recording_the_next_click() {
    let config = config_with_saved_mapping("Original");
    let saved = config.custom_mappings.clone();
    let mut session = open_with_config(900., 500., config, None);
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-edit-1").unwrap();
    session.app.press("id:mapping-record-output").unwrap();
    session.wait_until(|c, _| c.recording() && c.runtime.capture_cancel_rect().is_some());

    session
        .handle
        .dispatch(UiCommand::App(Action::ShowSettings, String::new()));
    session.settle();
    assert!(session.app.screen().matches("id:settings").unwrap());
    assert!(!session.handle.read(|c, _| c.recording()));
    assert_eq!(
        session.handle.read(|c, _| c.runtime.capture_cancel_rect()),
        None
    );
    let next_click = session.hook_center("id:theme-1");
    session.click_at_hook_point(next_click);
    assert!(session.handle.read(|c, _| c.mapping_draft.is_none()));
    assert_eq!(
        session
            .handle
            .read(|c, _| c.runtime.config.custom_mappings.clone()),
        saved
    );
}

#[test]
fn unmounting_an_active_output_control_releases_its_cancel_region() {
    let mut session = open_mapping_editor_with_dirty_name("Original", " Edited");
    session.app.press("id:mapping-record-output").unwrap();
    session.wait_until(|c, _| c.recording() && c.runtime.capture_cancel_rect().is_some());

    session.handle.update(false, |_, ui| ui.mode = 0);
    session.app.run_for(Duration::ZERO).unwrap();
    assert!(
        !session
            .app
            .screen()
            .matches("id:mapping-cancel-output")
            .unwrap()
    );
    assert_eq!(
        session.handle.read(|c, _| c.runtime.capture_cancel_rect()),
        None
    );
}

#[test]
fn quitting_resolves_the_visible_mapping_and_persists_the_background_group() {
    let mut session = open();
    session.settle();
    session.app.press("id:0-2").unwrap();
    session.settle();
    session.app.press("id:group-create").unwrap();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session.app.type_text("id:mapping-name", "Draft").unwrap();
    session.app.quit_request().unwrap();
    assert_eq!(
        session.app.screen().matches("id:mapping-leave-dialog"),
        Ok(true)
    );
    session.app.press("id:dialog-discard").unwrap();
    assert_eq!(
        session.app.screen().matches("id:group-leave-dialog"),
        Ok(false)
    );
    wait_for_quit(&mut session.app);
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(saved.foreground_app_rules.groups.len(), 1);
    assert!(saved.custom_mappings.is_empty());
}

#[test]
fn quit_request_waits_for_group_save_and_returns_to_the_page_on_failure() {
    let mut session = open();
    session.settle();
    session.app.press("id:0-2").unwrap();
    session.settle();
    session.app.press("id:group-create").unwrap();
    session.settle();
    let default_name = session.handle.read(|_, ui| ui.groups.selected_name.clone());

    let broken = session.path().join("missing").join("config.json");
    session.handle.update(false, move |c, _| c.path = broken);
    session.app.clear("id:group-name").unwrap();
    session.app.type_text("id:group-name", "Editors").unwrap();
    session.app.quit_request().unwrap();
    session.wait_until(|_, ui| !ui.groups.form_error.is_empty());
    assert!(!session.app.quit());
    assert_eq!(
        session.app.screen().input_text("id:group-name"),
        Ok(Some(default_name.as_str()))
    );

    let path = session.path().join("config.json");
    session.handle.update(false, move |c, _| c.path = path);
    session.app.clear("id:group-name").unwrap();
    session.app.type_text("id:group-name", "Editors").unwrap();
    session.app.quit_request().unwrap();
    wait_for_quit(&mut session.app);
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(saved.foreground_app_rules.groups["group-1"].name, "Editors");
}

#[test]
fn quit_request_protects_unsaved_mapping_draft_across_keep_discard_and_save() {
    // 1. Keep editing preserves the draft and does not quit or alter disk.
    {
        let mut session = open_mapping_editor_with_dirty_name("Original", " Edited");
        session.app.quit_request().unwrap();
        assert_eq!(session.app.screen().matches("id:dialog-cancel"), Ok(true));
        assert!(!session.app.quit());

        session.app.press("id:dialog-cancel").unwrap();
        session.app.run_for(Duration::from_millis(50)).unwrap();
        assert!(!session.app.quit());
        assert_eq!(
            session.app.screen().input_text("id:mapping-name"),
            Ok(Some("Original Edited"))
        );
        let (stopped, has_draft) = session
            .handle
            .read(|c, _| (c.runtime.stopped(), c.mapping_draft.is_some()));
        assert!(!stopped);
        assert!(has_draft);
        let disk = Config::load(&session.path().join("config.json")).unwrap();
        assert_eq!(disk.custom_mappings[0].name, "Original");
    }

    // 2. Discard quits cleanly and keeps the previous saved mapping on disk.
    {
        let mut session = open_mapping_editor_with_dirty_name("Original", " Edited");
        session.app.quit_request().unwrap();
        assert_eq!(session.app.screen().matches("id:dialog-discard"), Ok(true));
        assert!(!session.app.quit());

        session.app.press("id:dialog-discard").unwrap();
        wait_for_quit(&mut session.app);
        let disk = Config::load(&session.path().join("config.json")).unwrap();
        assert_eq!(disk.custom_mappings[0].name, "Original");
    }

    // 3. Save failure cancels quitting, preserves draft, and allows retry before quitting.
    {
        let mut session = open_mapping_editor_with_dirty_name("Original", " Saved");
        let real_path = session.path().join("config.json");
        let broken_path = session.path().join("missing-dir").join("config.json");
        session.handle.update(false, move |controller, _| {
            controller.path = broken_path;
        });

        session.app.quit_request().unwrap();
        assert_eq!(session.app.screen().matches("id:dialog-save"), Ok(true));
        session.app.press("id:dialog-save").unwrap();
        session.settle();
        session.app.run_for(Duration::from_millis(100)).unwrap();

        assert!(!session.app.quit());
        assert_eq!(
            session.app.screen().matches("id:mapping-form-error"),
            Ok(true)
        );
        assert_eq!(
            session.app.screen().input_text("id:mapping-name"),
            Ok(Some("Original Saved"))
        );
        let disk = Config::load(&real_path).unwrap();
        assert_eq!(disk.custom_mappings[0].name, "Original");

        let restore_path = real_path.clone();
        session.handle.update(false, move |controller, _| {
            controller.path = restore_path;
        });
        session.app.quit_request().unwrap();
        assert_eq!(session.app.screen().matches("id:dialog-save"), Ok(true));
        session.app.press("id:dialog-save").unwrap();
        wait_for_quit(&mut session.app);

        let disk = Config::load(&real_path).unwrap();
        assert_eq!(disk.custom_mappings[0].name, "Original Saved");
    }

    // 4. Clean editor quits without prompting.
    {
        let config = config_with_saved_mapping("Original");
        let mut session = open_with_config(900., 500., config.clone(), None);
        config.save(&session.path().join("config.json")).unwrap();
        session.settle();

        session.app.press("id:0-1").unwrap();
        session.settle();
        session.app.press("id:custom-mappings").unwrap();
        session.app.press("id:mapping-edit-1").unwrap();

        session.app.quit_request().unwrap();
        assert_eq!(session.app.screen().matches("id:dialog-cancel"), Ok(false));
        wait_for_quit(&mut session.app);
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
fn stationary_window_skips_repeated_monitor_enumeration_while_keeping_runtime_polling_and_save() {
    let mut session = open();
    session.settle();

    // Let the initial window state settle, then run 20 stationary 50ms pump ticks (1 second).
    session.app.run_for(Duration::from_millis(50)).unwrap();
    let baseline_queries = session
        .handle
        .with(|ctx| ctx.monitor_query_count_for_test());
    let before_poll = session.handle.read(|c, _| c.last_system_poll);

    for _ in 0..20 {
        session.app.run_for(Duration::from_millis(50)).unwrap();
    }

    let after_stationary_queries = session
        .handle
        .with(|ctx| ctx.monitor_query_count_for_test());
    assert_eq!(
        after_stationary_queries, baseline_queries,
        "20 stationary 50ms ticks must not re-enumerate native monitors"
    );
    // Runtime/controller polling still runs during the 50ms pump interval.
    assert!(session.handle.read(|c, _| !c.runtime.stopped()));
    assert!(
        session
            .handle
            .read(move |c, _| c.last_system_poll >= before_poll)
    );

    // Resizing the window updates geometry and persists it on close-to-tray.
    session
        .app
        .set_viewport(Size::new(px(1080.0), px(640.0)))
        .unwrap();
    session.app.run_for(Duration::from_millis(50)).unwrap();
    session.app.press_window_close("main").unwrap();
    session.settle();
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(saved.window.width, 1080.0);
    assert_eq!(saved.window.height, 640.0);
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

#[test]
fn mouse_side_buttons_and_keyboard_navigate_history_and_respect_guards() {
    use nsh_core::MouseButton;

    let config = config_with_saved_mapping("Speed");
    let mut session = open_with_config(900., 500., config, None);
    session.settle();

    let route = |session: &TestSession| session.handle.read(|_, ui| (ui.page, ui.mapping.open));
    let (back_key, fwd_key) = if cfg!(target_os = "macos") {
        ("cmd+[", "cmd+]")
    } else {
        ("alt+left", "alt+right")
    };

    assert_eq!(route(&session), (0, false));
    session.app.press("id:0-1").unwrap();
    session.settle();
    assert_eq!(route(&session), (1, false));
    session.app.press("id:custom-mappings").unwrap();
    session.settle();
    assert_eq!(route(&session), (1, true));
    session.app.press("id:nav-3").unwrap();
    session.settle();
    assert_eq!(route(&session), (3, false));

    session
        .app
        .press_button("id:taprelay", None, MouseButton::Back)
        .unwrap();
    session.settle();
    assert_eq!(route(&session), (1, true));

    session
        .app
        .press_button("id:taprelay", None, MouseButton::Back)
        .unwrap();
    session.settle();
    assert_eq!(route(&session), (1, false));

    session.app.press_key(back_key).unwrap();
    session.settle();
    assert_eq!(route(&session), (0, false));

    session
        .app
        .press_button("id:taprelay", None, MouseButton::Forward)
        .unwrap();
    session.settle();
    assert_eq!(route(&session), (1, false));

    session.app.press_key(fwd_key).unwrap();
    session.settle();
    assert_eq!(route(&session), (1, true));

    session.app.press("id:0-3").unwrap();
    session.settle();
    assert_eq!(route(&session), (2, false));
    session
        .app
        .press_button("id:taprelay", None, MouseButton::Forward)
        .unwrap();
    session.settle();
    assert_eq!(route(&session), (2, false));
    session
        .app
        .press_button("id:taprelay", None, MouseButton::Back)
        .unwrap();
    session.settle();
    assert_eq!(route(&session), (1, true));

    session.app.press("id:0-0").unwrap();
    session.settle();
    let custom_selector = session.handle.read(|_, ui| {
        let custom = ui
            .bindings
            .iter()
            .find(|r| r.id.starts_with("mapping-"))
            .expect("custom mapping overview row must exist");
        format!("id:summary-{}-{}", custom.function_name, custom.text)
    });
    session.app.press(&custom_selector).unwrap();
    session.settle();
    assert_eq!(route(&session), (1, true));
    session
        .app
        .press_button("id:taprelay", None, MouseButton::Back)
        .unwrap();
    session.settle();
    assert_eq!(route(&session), (0, false));

    session.app.press(&custom_selector).unwrap();
    session.settle();
    session.app.press("id:mapping-edit-1").unwrap();
    session.app.type_text("id:mapping-name", " Edited").unwrap();
    session
        .app
        .press_button("id:taprelay", None, MouseButton::Back)
        .unwrap();
    session.settle();
    assert_eq!(
        session.app.screen().matches("id:mapping-leave-dialog"),
        Ok(true)
    );
    assert_eq!(route(&session), (1, true));

    session
        .app
        .press_button("id:taprelay", None, MouseButton::Forward)
        .unwrap();
    session.app.press_key(fwd_key).unwrap();
    session.settle();
    assert_eq!(
        session.app.screen().matches("id:mapping-leave-dialog"),
        Ok(true)
    );
    assert_eq!(route(&session), (1, true));

    session
        .app
        .press_button("id:taprelay", None, MouseButton::Back)
        .unwrap();
    session.settle();
    assert_eq!(
        session.app.screen().matches("id:mapping-leave-dialog"),
        Ok(false)
    );
    assert_eq!(
        session.app.screen().input_text("id:mapping-name"),
        Ok(Some("Speed Edited"))
    );
    assert_eq!(route(&session), (1, true));

    session.app.press("id:mapping-record-output").unwrap();
    session.wait_until(|c, _| c.recording());
    session
        .app
        .press_button("id:taprelay", None, MouseButton::Back)
        .unwrap();
    session
        .app
        .press_button("id:taprelay", None, MouseButton::Forward)
        .unwrap();
    session.settle();
    assert!(session.handle.read(|c, _| c.recording()));
    assert_eq!(
        session.app.screen().matches("id:mapping-leave-dialog"),
        Ok(false)
    );
    assert_eq!(route(&session), (1, true));
}

#[test]
fn clicking_active_navigation_item_is_a_noop_without_loading_or_busy_state() {
    use std::sync::atomic::AtomicUsize;

    use crate::runtime::commands::{BindingCommand, CaptureTarget};
    use nsh_core::MountItem;
    use taprelay_core::function::FunctionId;

    let mut config = config_with_saved_mapping("Speed");
    config
        .functions
        .get_mut(&FunctionId::MediaPlayPause)
        .unwrap()
        .enabled = true;
    let mut session = open_with_config(900., 500., config, None);
    session.settle();
    session.handle.with(|ctx| ctx.set_auto_pump(false));

    let creates = Arc::new(AtomicUsize::new(0));
    let removes = Arc::new(AtomicUsize::new(0));
    let creates_obs = creates.clone();
    let removes_obs = removes.clone();
    session.app.observe(move |_, batch| {
        for item in &batch.items {
            match item {
                MountItem::Create { .. } => {
                    creates_obs.fetch_add(1, Ordering::Relaxed);
                }
                MountItem::Remove { .. } => {
                    removes_obs.fetch_add(1, Ordering::Relaxed);
                }
                _ => {}
            }
        }
    });

    let assert_not_busy = |session: &TestSession, context: &str| {
        let (busy, edits_blocked, groups_busy, mapping_busy, problem_busy, progress_empty) =
            session.handle.read(|controller, ui| {
                (
                    controller.runtime.busy(),
                    controller.runtime.edits_blocked(),
                    ui.groups.busy,
                    ui.mapping.busy,
                    ui.problem_busy,
                    ui.progress_message.is_empty(),
                )
            });
        assert!(!busy, "{context}: runtime.busy() should stay false");
        assert!(
            !edits_blocked,
            "{context}: runtime.edits_blocked() should stay false"
        );
        assert!(!groups_busy, "{context}: ui.groups.busy should stay false");
        assert!(
            !mapping_busy,
            "{context}: ui.mapping.busy should stay false"
        );
        assert!(
            !problem_busy,
            "{context}: ui.problem_busy should stay false"
        );
        assert!(
            progress_empty,
            "{context}: ui.progress_message should stay empty"
        );
    };

    for (selector, page) in [
        ("id:0-0", 0),
        ("id:0-1", 1),
        ("id:0-2", 4),
        ("id:0-3", 2),
        ("id:nav-3", 3),
    ] {
        if session.handle.read(|_, ui| ui.page) != page {
            session.app.press(selector).unwrap();
            assert_eq!(session.handle.read(|_, ui| ui.page), page);
            assert_not_busy(&session, &format!("switching to {selector}"));
        }

        creates.store(0, Ordering::Relaxed);
        removes.store(0, Ordering::Relaxed);
        session.app.press(selector).unwrap();
        assert_eq!(session.handle.read(|_, ui| ui.page), page);
        assert_not_busy(&session, &format!("re-clicking active {selector}"));
        assert_eq!(
            creates.load(Ordering::Relaxed),
            0,
            "re-clicking active {selector} must not create nodes"
        );
        assert_eq!(
            removes.load(Ordering::Relaxed),
            0,
            "re-clicking active {selector} must not remove nodes"
        );
    }

    session.app.press("id:0-1").unwrap();
    session.app.press("id:custom-mappings").unwrap();
    assert_eq!(
        session.handle.read(|_, ui| (ui.page, ui.mapping.open)),
        (1, true)
    );
    creates.store(0, Ordering::Relaxed);
    removes.store(0, Ordering::Relaxed);
    session.app.press("id:0-1").unwrap();
    assert_eq!(
        session.handle.read(|_, ui| (ui.page, ui.mapping.open)),
        (1, true)
    );
    assert_not_busy(&session, "re-clicking 0-1 on custom mappings");
    assert_eq!(creates.load(Ordering::Relaxed), 0);
    assert_eq!(removes.load(Ordering::Relaxed), 0);

    session.app.press("id:mapping-edit-1").unwrap();
    session.app.type_text("id:mapping-name", " Dirty").unwrap();
    session.app.press("id:0-1").unwrap();
    assert!(
        session
            .handle
            .read(|_, ui| ui.mapping.editor && !ui.mapping.leave_open)
    );
    assert_not_busy(&session, "re-clicking 0-1 in dirty mapping editor");

    session.app.press("id:0-0").unwrap();
    assert!(session.handle.read(|_, ui| ui.mapping.leave_open));
    assert_eq!(
        session.app.screen().matches("id:mapping-leave-dialog"),
        Ok(true)
    );
    session.app.press("id:dialog-discard").unwrap();
    session.handle.with(|ctx| ctx.set_auto_pump(true));
    session.settle();
    assert_eq!(session.handle.read(|_, ui| ui.page), 0);

    session.app.press("id:0-1").unwrap();
    session.settle();
    session.handle.with(|ctx| ctx.set_auto_pump(false));
    session
        .handle
        .dispatch(UiCommand::Binding(BindingCommand::BeginCapture(
            CaptureTarget {
                id: FunctionId::MediaPlayPause,
                slot: 0,
            },
        )));
    assert!(
        session
            .handle
            .read(|c, _| c.recording() || c.runtime.edits_blocked())
    );
    session.app.press("id:0-0").unwrap();
    session.handle.with(|ctx| ctx.set_auto_pump(true));
    session.settle();
    assert!(!session.handle.read(|c, _| c.recording()));
    assert_eq!(session.handle.read(|_, ui| ui.page), 0);
}
