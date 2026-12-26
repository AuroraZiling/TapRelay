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
