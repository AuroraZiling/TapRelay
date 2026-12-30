use std::time::{Duration, Instant};

use crate::{
    config::Config,
    presenter::{action::Action, presentation::updates::UpdateStatus},
    updates::{LocalizedNotes, NoteBlock, NoteKind, Notes, Target},
};
use nsh_core::{AccessibilityRole, Checked};

use super::support::open_sized;

fn bilingual_notes() -> Notes {
    Notes {
        en: LocalizedNotes {
            fallback: false,
            blocks: vec![
                NoteBlock {
                    kind: NoteKind::Improved,
                    text: "Improvements".into(),
                },
                NoteBlock {
                    kind: NoteKind::Bullet,
                    text: "Reconnect the last receiver more quickly.".into(),
                },
            ],
        },
        zh: LocalizedNotes {
            fallback: false,
            blocks: vec![
                NoteBlock {
                    kind: NoteKind::Improved,
                    text: "改进".into(),
                },
                NoteBlock {
                    kind: NoteKind::Bullet,
                    text: "更快地重新连接上次使用的接收设备。".into(),
                },
            ],
        },
    }
}

#[test]
fn manual_checks_work_when_auto_is_off_and_a_skipped_portable_release_can_be_requested_again() {
    let mut session = open_sized(900., 2500.);
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();

    session.app.press("id:nav-3").unwrap();
    session.app.press("id:auto-check-updates").unwrap();
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:auto-check-updates"))
            .unwrap()
            .unwrap()
            .checked,
        Some(Checked::False)
    );

    session.app.press("id:check-updates").unwrap();
    session.handle.update(false, |controller, ui| {
        controller.tick(ui);
    });
    session.app.run_for(Duration::ZERO).unwrap();

    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:update-status"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("TapRelay is up to date.")
    );
    let config_path = session.path().join("config.json");
    let saved = || Config::load(&config_path).unwrap().options;
    assert!(!saved().auto_check_updates);

    session.app.press("id:language").unwrap();
    session.app.press("id:language-2").unwrap();
    session.handle.update(false, |controller, ui| {
        controller.offer_update_for_test(
            ui,
            Target::for_test("2.3.4", true),
            Some(bilingual_notes()),
            true,
        );
    });
    session.app.run_for(Duration::ZERO).unwrap();

    assert_eq!(session.app.screen().matches("id:release-dialog"), Ok(true));
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("role:dialog"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("更新到 TapRelay v2.3.4")
    );
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:release-note-1"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("更快地重新连接上次使用的接收设备。")
    );
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:update-accept"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("下载便携版 ZIP")
    );
    assert_eq!(
        session.app.screen().matches("id:update-download-size"),
        Ok(false)
    );

    session.app.press("role:dialog >> id:update-skip").unwrap();
    assert!(!session.handle.read(|_, ui| ui.update_dialog_open));
    assert_eq!(saved().skipped_update_version.as_deref(), Some("v2.3.4"));

    session.app.press("id:check-updates").unwrap();
    session.handle.update(false, |controller, ui| {
        controller.tick(ui);
    });
    session.app.run_for(Duration::ZERO).unwrap();

    let link_node = session
        .app
        .screen()
        .accessibility(Some("id:update-release-link"))
        .unwrap()
        .unwrap();
    assert_eq!(link_node.role, Some(AccessibilityRole::Link));

    session
        .app
        .press("role:dialog >> id:update-release-link")
        .unwrap();
    assert!(session.handle.read(|_, ui| ui.update_dialog_open));

    session
        .app
        .press("role:dialog >> id:update-accept")
        .unwrap();
    assert!(!session.handle.read(|_, ui| ui.update_dialog_open));
    assert_ne!(
        session.handle.read(|_, ui| ui.update_status),
        UpdateStatus::Applying
    );
}

#[test]
fn group_draft_only_defers_update_dialog_while_its_editor_is_visible() {
    let mut session = open_sized(900., 500.);
    session.settle();
    session.app.press("id:0-2").unwrap();
    session.settle();
    session.app.press("id:group-create").unwrap();
    session.handle.update(false, |controller, ui| {
        controller.offer_update_for_test(
            ui,
            Target::for_test("2.3.4", false),
            Some(bilingual_notes()),
            false,
        );
    });
    session.settle();
    assert_eq!(session.app.screen().matches("id:release-dialog"), Ok(false));

    session.app.press("id:nav-3").unwrap();
    session
        .app
        .wait_for("role:dialog >> id:update-later")
        .unwrap();
    session.app.press_key("escape").unwrap();
    assert!(!session.handle.read(|_, ui| ui.update_dialog_open));
    assert!(session.handle.read(|_, ui| ui.groups.editor_open));
}

#[test]
fn installed_update_resolves_a_background_group_before_starting_the_download() {
    for choice in ["dialog-save", "dialog-discard"] {
        let mut session = open_sized(900., 500.);
        session.settle();
        session.app.press("id:0-2").unwrap();
        session.settle();
        session.app.press("id:group-create").unwrap();
        session.app.clear("id:group-name").unwrap();
        session.app.type_text("id:group-name", "Editors").unwrap();
        session.app.press("id:nav-3").unwrap();
        let (_tx, rx) = std::sync::mpsc::channel();
        session.handle.update(true, move |controller, ui| {
            controller.enqueue_update_download_for_test(rx);
            controller.offer_update_for_test(ui, Target::for_test("2.3.4", false), None, true);
        });
        session.app.run_for(Duration::ZERO).unwrap();
        session
            .app
            .press("role:dialog >> id:update-accept")
            .unwrap();
        assert_eq!(session.app.screen().matches("id:dialog-save"), Ok(true));
        assert_eq!(
            session.handle.read(|_, ui| ui.update_status),
            UpdateStatus::Available
        );
        session.app.press(&format!("id:{choice}")).unwrap();
        session.wait_until(|_, ui| matches!(ui.update_status, UpdateStatus::Downloading(_)));
        assert!(!session.handle.read(|_, ui| ui.groups.editor_open));
        let saved = Config::load(&session.path().join("config.json")).unwrap();
        assert_eq!(
            saved.foreground_app_rules.groups.contains_key("group-1"),
            choice == "dialog-save"
        );
    }
}

#[test]
fn installed_update_shows_notes_before_confirmation_and_progress_until_failure() {
    let mut session = open_sized(840., 620.);
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();

    session.handle.update(false, |controller, ui| {
        controller.offer_update_for_test(
            ui,
            Target::for_test("2.3.4", false),
            Some(bilingual_notes()),
            false,
        );
    });
    session.app.run_for(Duration::ZERO).unwrap();

    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:update-download-size"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("Download size: 21.4 MB")
    );
    assert_eq!(
        session.app.screen().matches("id:show-update-notes"),
        Ok(false)
    );
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:release-note-0"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("Improvements")
    );

    session.handle.update(false, |controller, ui| {
        controller.offer_update_for_test(ui, Target::for_test("2.3.4", false), None, true);
        controller.set_notes_loading_for_test(true);
        controller.sync(ui);
    });
    session.app.run_for(Duration::ZERO).unwrap();

    let loading_node = session
        .app
        .screen()
        .accessibility(Some("id:release-notes-loading"))
        .unwrap()
        .unwrap();
    assert_eq!(loading_node.role, Some(AccessibilityRole::Status));
    assert_eq!(
        session.app.screen().matches("id:update-release-link"),
        Ok(false)
    );

    session.handle.update(false, |controller, ui| {
        controller.set_notes_loading_for_test(false);
        controller.offer_update_for_test(
            ui,
            Target::for_test("2.3.4", false),
            Some(bilingual_notes()),
            true,
        );
    });
    session.app.run_for(Duration::ZERO).unwrap();

    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:update-accept"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("Update and restart")
    );

    session
        .app
        .press("role:dialog >> id:update-accept")
        .unwrap();
    assert!(matches!(
        session.handle.read(|_, ui| ui.update_status),
        UpdateStatus::Downloading(_)
    ));

    let progress_label = session
        .app
        .screen()
        .accessibility(Some("id:update-progress-label"))
        .unwrap()
        .unwrap();
    assert_eq!(progress_label.role, Some(AccessibilityRole::Status));
    assert_eq!(
        progress_label.label.as_deref(),
        Some("Downloading update - 0%")
    );
    assert_eq!(
        session.app.screen().matches("id:show-update-notes"),
        Ok(false)
    );
    assert_eq!(session.app.screen().matches("id:release-note-0"), Ok(false));
    assert_eq!(
        session.app.screen().matches("id:update-download-size"),
        Ok(false)
    );
    assert_eq!(session.app.screen().matches("id:update-accept"), Ok(false));

    session.app.press_key("escape").unwrap();
    assert!(session.handle.read(|_, ui| ui.update_dialog_open));

    let deadline = Instant::now() + Duration::from_secs(3);
    while session.handle.read(|_, ui| ui.update_status) != UpdateStatus::DownloadFailed {
        assert!(Instant::now() < deadline);
        session.handle.update(false, |controller, ui| {
            controller.tick(ui);
        });
        session.app.run_for(Duration::ZERO).unwrap();
        std::thread::yield_now();
    }

    assert_eq!(session.app.screen().matches("id:update-accept"), Ok(true));
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:release-note-0"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("Improvements")
    );

    session.app.press_key("escape").unwrap();
    assert!(!session.handle.read(|_, ui| ui.update_dialog_open));
    assert!(session.handle.read(|controller, _| {
        controller
            .runtime
            .config
            .options
            .skipped_update_version
            .is_none()
    }));
}

#[test]
fn confirmed_update_dialog_opens_and_retries_before_bluetooth_is_ready() {
    let mut session = open_sized(840., 620.);
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();

    session.handle.update(false, |controller, ui| {
        controller.action(ui, Action::Language, "zh-CN").unwrap();
        controller.passed = false;
        ui.mode = 0;
        controller.offer_update_for_test(
            ui,
            Target::for_test("2.3.4", false),
            Some(bilingual_notes()),
            false,
        );
    });
    session.app.run_for(Duration::ZERO).unwrap();
    assert_eq!(session.app.screen().matches("id:release-dialog"), Ok(false));

    session.handle.update(false, |controller, ui| {
        controller.action(ui, Action::AcceptUpdate, "").unwrap();
        controller.sync(ui);
    });
    session.app.run_for(Duration::ZERO).unwrap();

    assert!(matches!(
        session.handle.read(|_, ui| ui.update_status),
        UpdateStatus::Downloading(_)
    ));
    let progress_node = session
        .app
        .screen()
        .accessibility(Some("id:update-progress-label"))
        .unwrap()
        .unwrap();
    assert_eq!(progress_node.role, Some(AccessibilityRole::Status));
    assert_eq!(progress_node.label.as_deref(), Some("正在下载更新 - 0%"));
    assert_eq!(
        session.app.screen().matches("id:update-release-link"),
        Ok(false)
    );

    let deadline = Instant::now() + Duration::from_secs(3);
    while session.handle.read(|_, ui| ui.update_status) != UpdateStatus::DownloadFailed {
        assert!(Instant::now() < deadline);
        session.handle.update(false, |controller, ui| {
            controller.poll_updates(Instant::now());
            controller.sync(ui);
        });
        session.app.run_for(Duration::ZERO).unwrap();
        std::thread::yield_now();
    }

    assert!(!session.handle.read(|controller, _| controller.passed));
    assert_eq!(session.handle.read(|_, ui| ui.mode), 0);
    assert_eq!(session.app.screen().matches("id:update-accept"), Ok(true));

    session
        .app
        .press("role:dialog >> id:update-accept")
        .unwrap();
    assert!(matches!(
        session.handle.read(|_, ui| ui.update_status),
        UpdateStatus::Downloading(_)
    ));

    while session.handle.read(|_, ui| ui.update_status) != UpdateStatus::DownloadFailed {
        assert!(Instant::now() < deadline);
        session.handle.update(false, |controller, ui| {
            controller.poll_updates(Instant::now());
            controller.sync(ui);
        });
        session.app.run_for(Duration::ZERO).unwrap();
        std::thread::yield_now();
    }

    session.app.press("role:dialog >> id:update-later").unwrap();
    assert!(!session.handle.read(|_, ui| ui.update_dialog_open));
}

#[cfg(windows)]
#[test]
fn confirmed_update_handoff_opens_preparing_dialog_and_recovers_from_failure() {
    use std::sync::mpsc;

    use super::support::{TempConfigDir, open_controller_with};
    use crate::{
        config::{Geometry, Language, Theme},
        presenter::controller::{Controller, Shell},
        runtime::{Runtime, worker::RuntimeHandle},
        updates::Check,
    };

    let (tx1, rx1) = mpsc::channel();
    let folder = TempConfigDir::new();
    let config_path = folder.path().join("config.json");
    let mut config = Config::default();
    config.options.language = Language::from_name("zh-CN").unwrap();
    config.options.notifications = false;
    config.options.theme = Theme::Light;
    config.options.always_admin = true;
    config.wizard.dismissed = true;

    let mut session = open_controller_with(900., 620., folder, move || {
        let runtime = RuntimeHandle::spawn(
            config,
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
            Shell::headless(),
            Default::default(),
            None,
        )
        .unwrap();
        controller.hidden = false;
        controller.startup_pending = false;
        controller.enqueue_confirmed_update_check_for_test(rx1);
        controller.resume_confirmed_update("v2.3.4");
        (controller, Geometry::default())
    });
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();
    session.app.run_for(Duration::ZERO).unwrap();

    assert_eq!(session.app.screen().matches("id:release-dialog"), Ok(true));
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("role:dialog"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("更新到 TapRelay v2.3.4")
    );
    let preparing = session
        .app
        .screen()
        .accessibility(Some("id:update-preparing-label"))
        .unwrap()
        .unwrap();
    assert_eq!(preparing.role, Some(AccessibilityRole::Status));
    assert_eq!(preparing.label.as_deref(), Some("正在准备更新…"));
    assert_eq!(session.app.screen().matches("id:update-accept"), Ok(false));

    session.handle.update(false, |controller, ui| {
        controller.tick(ui);
    });
    session.app.run_for(Duration::ZERO).unwrap();
    assert_eq!(session.handle.read(|_, ui| ui.mode), 2);
    assert_eq!(session.app.screen().matches("id:release-dialog"), Ok(true));
    assert_eq!(session.app.screen().matches("id:admin-alert"), Ok(false));

    session.app.press_key("escape").unwrap();
    assert!(session.handle.read(|_, ui| ui.update_dialog_open));

    tx1.send(Err(anyhow::anyhow!("network timeout"))).unwrap();
    session.handle.update(false, |controller, ui| {
        controller.tick(ui);
    });
    session.app.run_for(Duration::ZERO).unwrap();

    assert_eq!(
        session.handle.read(|_, ui| ui.update_status),
        UpdateStatus::CheckFailed
    );
    assert_eq!(session.app.screen().matches("id:release-dialog"), Ok(true));
    assert_eq!(session.app.screen().matches("id:update-error"), Ok(true));
    assert_eq!(session.app.screen().matches("id:admin-alert"), Ok(false));
    assert!(
        !session
            .handle
            .read(|controller, _| controller.update_notes_requested_for_test())
    );
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:update-accept"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("更新并重启")
    );
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:update-release-link"))
            .unwrap()
            .unwrap()
            .role,
        Some(AccessibilityRole::Link)
    );

    let (tx2, rx2) = mpsc::channel();
    session.handle.update(false, move |controller, _| {
        controller.enqueue_confirmed_update_check_for_test(rx2);
    });
    session
        .app
        .press("role:dialog >> id:update-accept")
        .unwrap();
    assert_eq!(
        session.handle.read(|_, ui| ui.update_status),
        UpdateStatus::Preparing
    );
    assert_eq!(
        session.app.screen().matches("id:update-preparing-label"),
        Ok(true)
    );
    assert_eq!(session.app.screen().matches("id:admin-alert"), Ok(false));

    tx2.send(Ok(Check::Available(Target::for_test("2.3.4", false))))
        .unwrap();
    session.handle.update(false, |controller, ui| {
        controller.tick(ui);
    });
    session.app.run_for(Duration::ZERO).unwrap();
    assert!(matches!(
        session.handle.read(|_, ui| ui.update_status),
        UpdateStatus::Downloading(_)
    ));
    assert_eq!(
        session.app.screen().matches("id:update-progress-label"),
        Ok(true)
    );
    assert_eq!(session.app.screen().matches("id:admin-alert"), Ok(false));

    let deadline = Instant::now() + Duration::from_secs(3);
    while session.handle.read(|_, ui| ui.update_status) != UpdateStatus::DownloadFailed {
        assert!(Instant::now() < deadline);
        session.handle.update(false, |controller, ui| {
            controller.tick(ui);
        });
        session.app.run_for(Duration::ZERO).unwrap();
        std::thread::yield_now();
    }

    assert_eq!(session.app.screen().matches("id:admin-alert"), Ok(false));
    assert!(
        session
            .handle
            .read(|controller, _| controller.update_notes_requested_for_test()),
        "transitioning from confirmed download to failure should load release notes"
    );

    session.app.press("role:dialog >> id:update-later").unwrap();
    session.app.run_for(Duration::ZERO).unwrap();
    assert!(!session.handle.read(|_, ui| ui.update_dialog_open));
    assert_eq!(session.app.screen().matches("id:admin-alert"), Ok(true));
}

#[test]
fn portable_update_and_external_opens_propagate_async_failures_and_ignore_stale_results() {
    use std::{
        collections::VecDeque,
        sync::{Arc, Mutex, mpsc},
    };

    use super::support::{TempConfigDir, open_controller_with};
    use crate::{
        config::{Geometry, Language, Theme},
        platform::desktop::{DesktopProxy, MainThreadDispatcher, SettingsTarget},
        presenter::controller::{Controller, Shell},
        runtime::{Runtime, worker::RuntimeHandle},
    };

    let (job_tx, job_rx) = mpsc::channel::<Box<dyn FnOnce() + Send>>();
    let dispatcher: MainThreadDispatcher = Arc::new(move |job| {
        let _ = job_tx.send(job);
    });

    let url_outcomes: Arc<Mutex<VecDeque<anyhow::Result<()>>>> =
        Arc::new(Mutex::new(VecDeque::new()));
    let url_calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let settings_outcomes: Arc<Mutex<VecDeque<anyhow::Result<()>>>> =
        Arc::new(Mutex::new(VecDeque::new()));
    let settings_calls: Arc<Mutex<Vec<SettingsTarget>>> = Arc::new(Mutex::new(Vec::new()));

    let proxy = DesktopProxy::new_with_openers_for_test(
        dispatcher,
        {
            let outcomes = url_outcomes.clone();
            let calls = url_calls.clone();
            move |target| {
                calls.lock().unwrap().push(target.to_owned());
                outcomes
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or_else(|| Ok(()))
            }
        },
        {
            let outcomes = settings_outcomes.clone();
            let calls = settings_calls.clone();
            move |target| {
                calls.lock().unwrap().push(target);
                outcomes
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or_else(|| Ok(()))
            }
        },
    );

    let folder = TempConfigDir::new();
    let config_path = folder.path().join("config.json");
    let mut config = Config::default();
    config.options.language = Language::from_name("en").unwrap();
    config.options.notifications = false;
    config.options.theme = Theme::Light;
    config.wizard.dismissed = true;

    let mut session = open_controller_with(900., 2500., folder, move || {
        let runtime = RuntimeHandle::spawn(
            config,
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
        controller.hidden = false;
        controller.startup_pending = false;
        controller.passed = true;
        (controller, Geometry::default())
    });
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();

    // Run queued DesktopProxy initialization job on the simulated main thread.
    for job in job_rx.try_iter() {
        job();
    }
    session.app.run_for(Duration::from_millis(60)).unwrap();

    // 1. Portable update: delayed failure keeps dialog open, shows visible error feedback, and allows retry.
    session.handle.update(false, |controller, ui| {
        controller.offer_update_for_test(
            ui,
            Target::for_test("2.3.4", true),
            Some(bilingual_notes()),
            true,
        );
    });
    session.app.run_for(Duration::ZERO).unwrap();
    assert_eq!(session.app.screen().matches("id:release-dialog"), Ok(true));

    // Drain any unrelated refresh jobs before starting the open attempt.
    for job in job_rx.try_iter() {
        job();
    }
    url_outcomes
        .lock()
        .unwrap()
        .push_back(Err(anyhow::anyhow!("browser failed to launch")));

    // Press accept: must not block engine thread and must keep dialog open while pending.
    session
        .app
        .press("role:dialog >> id:update-accept")
        .unwrap();
    assert!(session.handle.read(|_, ui| ui.update_dialog_open));
    assert_eq!(session.app.screen().matches("id:release-dialog"), Ok(true));
    assert!(url_calls.lock().unwrap().is_empty());

    // Now execute the delayed failing open on the simulated main thread.
    for job in job_rx.try_iter() {
        job();
    }
    assert_eq!(url_calls.lock().unwrap().len(), 1);
    session.app.run_for(Duration::from_millis(60)).unwrap();

    // Dialog remains open for retry, and visible error toast is displayed.
    assert!(session.handle.read(|_, ui| ui.update_dialog_open));
    assert_eq!(session.app.screen().matches("id:release-dialog"), Ok(true));
    assert_eq!(session.app.screen().matches("id:update-accept"), Ok(true));
    let toast = session
        .app
        .screen()
        .accessibility(Some("id:toast-host >> role:status"))
        .unwrap()
        .expect("delayed open failure should display visible error toast");
    assert!(
        toast.label.as_deref().is_some_and(|l| !l.is_empty()),
        "toast should have visible text"
    );
    session
        .app
        .run_for(taprelay_ui::DEFAULT_FEEDBACK_TIMEOUT + Duration::from_secs(1))
        .unwrap();
    assert!(
        session
            .app
            .screen()
            .accessibility(Some("id:toast-host >> role:status"))
            .unwrap()
            .is_none()
    );

    // 2. Retry succeeds asynchronously: dialog stays open while pending, closes only after success.
    url_outcomes.lock().unwrap().push_back(Ok(()));
    session
        .app
        .press("role:dialog >> id:update-accept")
        .unwrap();
    assert!(session.handle.read(|_, ui| ui.update_dialog_open));
    for job in job_rx.try_iter() {
        job();
    }
    assert_eq!(url_calls.lock().unwrap().len(), 2);
    session.app.run_for(Duration::from_millis(60)).unwrap();
    assert!(!session.handle.read(|_, ui| ui.update_dialog_open));
    assert_eq!(session.app.screen().matches("id:release-dialog"), Ok(false));

    // 3. A late success from offer v2.4.0 must not dismiss a newer offer v2.5.0.
    session.handle.update(false, |controller, ui| {
        controller.offer_update_for_test(
            ui,
            Target::for_test("2.4.0", true),
            Some(bilingual_notes()),
            true,
        );
    });
    session.app.run_for(Duration::ZERO).unwrap();
    for job in job_rx.try_iter() {
        job();
    }
    url_outcomes.lock().unwrap().push_back(Ok(()));
    session
        .app
        .press("role:dialog >> id:update-accept")
        .unwrap();
    // Hold the v2.4.0 open job without running it yet.
    let stale_jobs: Vec<_> = job_rx.try_iter().collect();
    assert!(!stale_jobs.is_empty());

    // Dismiss v2.4.0 and open v2.5.0 before the stale open finishes.
    session.app.press("role:dialog >> id:update-later").unwrap();
    session.handle.update(false, |controller, ui| {
        controller.offer_update_for_test(ui, Target::for_test("2.5.0", true), None, true);
    });
    session.app.run_for(Duration::ZERO).unwrap();
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("role:dialog"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("Update to TapRelay v2.5.0")
    );

    // Complete the stale v2.4.0 open now: v2.5.0 must stay open!
    for job in stale_jobs {
        job();
    }
    session.app.run_for(Duration::from_millis(60)).unwrap();
    assert!(session.handle.read(|_, ui| ui.update_dialog_open));
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("role:dialog"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("Update to TapRelay v2.5.0")
    );

    // 4. Release notes link failure while dialog is open surfaces visible error and keeps dialog open.
    for job in job_rx.try_iter() {
        job();
    }
    url_outcomes
        .lock()
        .unwrap()
        .push_back(Err(anyhow::anyhow!("release notes browser failed")));
    session
        .app
        .press("role:dialog >> id:update-release-link")
        .unwrap();
    for job in job_rx.try_iter() {
        job();
    }
    session.app.run_for(Duration::from_millis(60)).unwrap();
    assert!(session.handle.read(|_, ui| ui.update_dialog_open));
    assert!(
        session
            .app
            .screen()
            .accessibility(Some("id:toast-host >> role:status"))
            .unwrap()
            .is_some()
    );
    session.app.press("role:dialog >> id:update-later").unwrap();
    session
        .app
        .run_for(taprelay_ui::DEFAULT_FEEDBACK_TIMEOUT + Duration::from_secs(1))
        .unwrap();
    assert!(
        session
            .app
            .screen()
            .accessibility(Some("id:toast-host >> role:status"))
            .unwrap()
            .is_none()
    );

    // 5. External URL (homepage), folder (logs-folder), and system settings (BluetoothSettings)
    // all propagate delayed failures to visible feedback without blocking.
    session.app.press("id:nav-3").unwrap();
    session.app.run_for(Duration::ZERO).unwrap();
    for job in job_rx.try_iter() {
        job();
    }

    url_outcomes
        .lock()
        .unwrap()
        .push_back(Err(anyhow::anyhow!("homepage open failed")));
    session.app.press("id:homepage").unwrap();
    for job in job_rx.try_iter() {
        job();
    }
    session.app.run_for(Duration::from_millis(60)).unwrap();
    assert!(
        session
            .app
            .screen()
            .accessibility(Some("id:toast-host >> role:status"))
            .unwrap()
            .is_some()
    );
    session
        .app
        .press("id:toast-host >> role:button[Close]")
        .unwrap();
    session.app.run_for(Duration::ZERO).unwrap();

    url_outcomes
        .lock()
        .unwrap()
        .push_back(Err(anyhow::anyhow!("logs folder open failed")));
    session.app.press("id:logs-folder").unwrap();
    for job in job_rx.try_iter() {
        job();
    }
    session.app.run_for(Duration::from_millis(60)).unwrap();
    assert!(
        session
            .app
            .screen()
            .accessibility(Some("id:toast-host >> role:status"))
            .unwrap()
            .is_some()
    );
    session
        .app
        .press("id:toast-host >> role:button[Close]")
        .unwrap();
    session.app.run_for(Duration::ZERO).unwrap();

    settings_outcomes
        .lock()
        .unwrap()
        .push_back(Err(anyhow::anyhow!("system settings open failed")));
    session.handle.dispatch(crate::ui::context::UiCommand::App(
        Action::BluetoothSettings,
        String::new(),
    ));
    for job in job_rx.try_iter() {
        job();
    }
    assert_eq!(*settings_calls.lock().unwrap(), [SettingsTarget::Bluetooth]);
    session.app.run_for(Duration::from_millis(60)).unwrap();
    assert!(
        session
            .app
            .screen()
            .accessibility(Some("id:toast-host >> role:status"))
            .unwrap()
            .is_some()
    );
}
