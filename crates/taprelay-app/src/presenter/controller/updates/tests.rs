use super::*;
use crate::{
    config::Config,
    presenter::{
        action::Action,
        controller::startup_tests::{controller, ready},
    },
};

#[test]
fn checks_after_startup_delay_and_again_after_24_hours_without_downloading() {
    let (mut app, _folder) = controller(ready());
    let now = app.started;
    let due = now + STARTUP_DELAY;
    app.updates.offline.as_mut().unwrap().latest = Some(Target::for_test("2.0.0", false));
    app.poll_updates(due - Duration::from_millis(1));
    assert_eq!(app.updates.status, UpdateStatus::Idle);
    app.poll_updates(due);
    assert!(app.updates.dialog);
    assert_eq!(app.updates.status, UpdateStatus::Available);
    assert!(!app.updates.requested_notes && app.updates.download.is_none());
    app.passed = true;
    let mut ui = Presentation::default();
    app.action(&mut ui, Action::RemindUpdateLater, "").unwrap();
    assert!(!app.updates.dialog);
    assert_eq!(app.runtime.config.options.skipped_update_version, None);
    app.poll_updates(due + INTERVAL - Duration::from_millis(1));
    assert!(!app.updates.dialog);
    app.poll_updates(due + INTERVAL);
    assert!(app.updates.dialog);
    assert!(app.updates.download.is_none());
}

#[test]
fn portable_download_keeps_the_group_and_installation_cannot_open_another_editor() {
    let (mut app, _folder) = controller(ready());
    app.passed = true;
    let mut ui = Presentation::default();
    app.group_command(&mut ui, "create", "").unwrap();
    app.offer_update_for_test(&mut ui, Target::for_test("2.3.4", true), None, true);
    app.action(&mut ui, Action::AcceptUpdate, "").unwrap();
    assert_eq!(app.updates.offline.as_ref().unwrap().opened.len(), 1);
    assert!(ui.groups.editor_open);
    while app.pending_group_rules.is_some() {
        app.runtime.poll();
        app.sync_group_operation(&mut ui);
        std::thread::sleep(Duration::from_millis(1));
    }

    app.offer_update_for_test(&mut ui, Target::for_test("2.3.4", false), None, true);
    app.action(&mut ui, Action::AcceptUpdate, "").unwrap();
    assert!(ui.update_status.committing());
    assert!(app.group_command(&mut ui, "create", "").is_err());
    assert!(app.mapping_command(&mut ui, "create", "").is_err());
    assert!(app.pending_group_rules.is_none() && app.mapping_draft.is_none());
}

#[test]
fn disabled_automatic_checks_do_not_run_but_manual_check_can_open_the_exact_portable_zip() {
    let (mut app, _folder) = controller(ready());
    app.passed = true;
    let mut ui = Presentation::default();
    app.action(&mut ui, Action::SetAutoCheckUpdates, "0")
        .unwrap();
    assert!(!Config::load(&app.path).unwrap().options.auto_check_updates);
    let due = app.started + INTERVAL;
    let target = Target::for_test("2.3.4", true);
    let expected = target.portable_url().unwrap();
    app.updates.offline.as_mut().unwrap().latest = Some(target);
    app.poll_updates(due);
    assert_eq!(app.updates.status, UpdateStatus::Idle);
    app.action(&mut ui, Action::CheckUpdates, "").unwrap();
    app.poll_updates(due);
    assert!(app.updates.dialog);
    assert!(app.updates.offline.as_ref().unwrap().opened.is_empty());
    app.action(&mut ui, Action::AcceptUpdate, "").unwrap();
    assert_eq!(app.updates.offline.as_ref().unwrap().opened, [expected]);
    assert!(!app.updates.dialog && app.updates.download.is_none() && app.exit.is_none());
}

#[test]
fn skipped_tag_survives_reload_but_does_not_hide_a_manual_check_or_newer_version() {
    let (mut app, _folder) = controller(ready());
    app.passed = true;
    let mut ui = Presentation::default();
    let due = app.started + STARTUP_DELAY;
    app.updates.offline.as_mut().unwrap().latest = Some(Target::for_test("2.0.0", false));
    app.poll_updates(due);
    app.action(&mut ui, Action::SkipUpdate, "").unwrap();
    let saved = Config::load(&app.path).unwrap();
    assert_eq!(
        saved.options.skipped_update_version.as_deref(),
        Some("v2.0.0")
    );
    app.poll_updates(due + INTERVAL);
    assert!(!app.updates.dialog);
    app.action(&mut ui, Action::CheckUpdates, "").unwrap();
    app.poll_updates(due + INTERVAL);
    assert!(app.updates.dialog);
    app.action(&mut ui, Action::RemindUpdateLater, "").unwrap();
    app.updates.offline.as_mut().unwrap().latest = Some(Target::for_test("2.0.1", false));
    app.poll_updates(due + INTERVAL * 2);
    assert!(app.updates.dialog);
    assert_eq!(app.updates.target.as_ref().unwrap().tag(), "v2.0.1");
}

#[test]
fn disabling_auto_check_ignores_an_in_flight_result_and_manual_checks_can_join_one() {
    let (mut app, _folder) = controller(ready());
    let now = app.started;
    let state = &mut app.updates;
    state.offline.as_mut().unwrap().latest = Some(Target::for_test("2.0.0", true));
    state.check(false, now);
    state.auto_changed(false, now);
    state.discovery(now, false, None);
    assert_eq!(state.status, UpdateStatus::Idle);
    state.check(false, now);
    state.check(true, now);
    state.auto_changed(false, now);
    state.discovery(now, false, Some("v2.0.0"));
    assert!(state.dialog);
}

#[test]
fn release_notes_open_routes_through_desktop_proxy_dispatcher() {
    let (mut app, _folder) = controller(ready());
    let (tx, rx) = std::sync::mpsc::channel::<Box<dyn FnOnce() + Send>>();
    let dispatcher: crate::platform::desktop::MainThreadDispatcher =
        std::sync::Arc::new(move |job| {
            let _ = tx.send(job);
        });
    let proxy = crate::platform::desktop::DesktopProxy::new(
        dispatcher,
        ["Open".into(), "Start".into(), "Stop".into(), "Quit".into()],
    );
    let _ = rx.try_iter().count();
    app.desktop = Shell::Proxy(proxy);
    app.passed = true;
    let mut ui = Presentation::default();
    app.offer_update_for_test(&mut ui, Target::for_test("2.4.0", false), None, true);
    app.updates.offline = None;
    app.action(&mut ui, Action::UpdateReleaseNotes, "").unwrap();
    assert_eq!(rx.try_iter().count(), 1);
}

#[cfg(windows)]
#[test]
fn confirmed_update_owns_exit_until_the_operation_finishes() {
    let (mut app, _folder) = controller(ready());
    app.passed = true;
    app.runtime.config.options.close_to_tray = false;
    let mut ui = Presentation::default();
    let (tx, rx) = mpsc::channel();
    app.enqueue_confirmed_update_check_for_test(rx);
    app.resume_confirmed_update("v2.3.4");
    for action in [Action::Close, Action::Quit] {
        app.action(&mut ui, action, "").unwrap();
        assert!(app.exit.is_none());
    }
    let (download, rx) = mpsc::channel();
    app.enqueue_update_download_for_test(rx);
    tx.send(Ok(Check::Available(Target::for_test("2.3.4", false))))
        .unwrap();
    app.poll_updates(Instant::now());
    assert!(matches!(app.updates.status, UpdateStatus::Downloading(_)));
    app.action(&mut ui, Action::Quit, "").unwrap();
    assert!(app.exit.is_none());
    download.send(Err(anyhow!("offline"))).unwrap();
    app.poll_updates(Instant::now());
    app.action(&mut ui, Action::Quit, "").unwrap();
    assert!(app.exit.is_some());
}

#[cfg(windows)]
#[test]
fn elevated_update_waits_for_group_save_before_user_handoff() {
    let (mut app, _folder) = controller(ready());
    app.passed = true;
    app.status.elevated = true;
    let mut ui = Presentation::default();
    app.group_command(&mut ui, "create", "").unwrap();
    app.action(&mut ui, Action::Navigate, "3").unwrap();
    app.offer_update_for_test(&mut ui, Target::for_test("2.3.4", false), None, true);
    app.action(&mut ui, Action::AcceptUpdate, "").unwrap();
    assert_eq!(ui.update_status, UpdateStatus::Available);
    assert!(app.exit.is_none());
    let deadline = Instant::now() + Duration::from_secs(3);
    while app.pending_group_rules.is_some() {
        assert!(Instant::now() < deadline, "group save did not complete");
        app.runtime.poll();
        app.sync_group_operation(&mut ui);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(ui.update_status, UpdateStatus::Applying);
    assert!(matches!(
        app.exit,
        Some(super::super::ExitIntent::ApplyUpdate(_))
    ));
}

#[cfg(windows)]
#[test]
fn confirmed_update_handoff_opens_committing_dialog_and_blocks_elevation_while_preparing() {
    let (mut app, _folder) = controller(ready());
    app.passed = true;
    app.hidden = false;
    app.startup_pending = false;
    let mut ui = Presentation::default();

    let (tx, rx) = mpsc::channel();
    app.enqueue_confirmed_update_check_for_test(rx);
    app.resume_confirmed_update("v2.3.4");
    app.sync(&mut ui);

    assert!(
        app.updates.dialog,
        "confirmed handoff must open dialog immediately"
    );
    assert!(ui.update_dialog_open);
    assert_eq!(ui.update_status, UpdateStatus::Preparing);
    assert!(ui.update_status.committing());
    let offer = ui
        .update_offer
        .as_ref()
        .expect("confirmed handoff must populate offer immediately");
    assert_eq!(offer.tag, "v2.3.4");
    assert!(!offer.portable);
    assert_eq!(offer.installed_package_bytes, None);

    app.action(&mut ui, Action::Elevate, "").unwrap();
    assert!(
        app.exit.is_none(),
        "elevation must be blocked while confirmed update is preparing"
    );

    app.action(&mut ui, Action::RemindUpdateLater, "").unwrap();
    assert!(app.updates.dialog);
    app.action(&mut ui, Action::SkipUpdate, "").unwrap();
    assert!(app.updates.dialog);
    assert_eq!(app.runtime.config.options.skipped_update_version, None);

    let (_download, rx) = mpsc::channel();
    app.enqueue_update_download_for_test(rx);
    tx.send(Ok(Check::Available(Target::for_test("2.3.4", false))))
        .unwrap();
    app.poll_updates(Instant::now());
    app.sync(&mut ui);
    assert!(matches!(ui.update_status, UpdateStatus::Downloading(_)));
    assert!(app.updates.dialog);

    app.action(&mut ui, Action::Elevate, "").unwrap();
    assert!(
        app.exit.is_none(),
        "elevation must remain blocked while update is downloading"
    );
}

#[cfg(windows)]
#[test]
fn confirmed_update_check_failure_keeps_dialog_open_for_retry_and_dismissal_restores_elevation() {
    let (mut app, _folder) = controller(ready());
    app.passed = true;
    app.hidden = false;
    app.startup_pending = false;
    let mut ui = Presentation::default();

    let (tx1, rx1) = mpsc::channel();
    app.enqueue_confirmed_update_check_for_test(rx1);
    app.resume_confirmed_update("v2.3.4");
    tx1.send(Err(anyhow!("network timeout"))).unwrap();
    app.poll_updates(Instant::now());
    app.sync(&mut ui);

    assert_eq!(ui.update_status, UpdateStatus::CheckFailed);
    assert!(ui.update_dialog_open);
    let offer = ui.update_offer.as_ref().unwrap();
    assert_eq!(offer.tag, "v2.3.4");
    assert!(!offer.portable);

    app.action(&mut ui, Action::SetAutoCheckUpdates, "0")
        .unwrap();
    assert!(
        app.updates.dialog,
        "disabling auto check must not dismiss a failed confirmed update dialog"
    );

    app.action(&mut ui, Action::Elevate, "").unwrap();
    assert!(
        app.exit.is_none(),
        "elevation must remain blocked while a failed confirmed update dialog is open"
    );

    app.action(&mut ui, Action::UpdateReleaseNotes, "").unwrap();
    assert_eq!(
        app.updates.offline.as_ref().unwrap().opened,
        ["https://github.com/AuroraZiling/TapRelay/releases/tag/v2.3.4"]
    );

    let (tx2, rx2) = mpsc::channel();
    app.enqueue_confirmed_update_check_for_test(rx2);
    app.action(&mut ui, Action::AcceptUpdate, "").unwrap();
    app.sync(&mut ui);
    assert_eq!(ui.update_status, UpdateStatus::Preparing);
    assert!(ui.update_dialog_open);

    tx2.send(Err(anyhow!("still unreachable"))).unwrap();
    app.poll_updates(Instant::now());
    app.sync(&mut ui);
    assert_eq!(ui.update_status, UpdateStatus::CheckFailed);
    assert!(ui.update_dialog_open);

    app.action(&mut ui, Action::RemindUpdateLater, "").unwrap();
    app.sync(&mut ui);
    assert!(!ui.update_dialog_open);
    assert!(ui.update_offer.is_none());
    assert_eq!(app.runtime.config.options.skipped_update_version, None);

    app.action(&mut ui, Action::Elevate, "").unwrap();
    assert!(
        app.exit.is_some(),
        "elevation must be allowed again once the confirmed update is dismissed"
    );
}

#[cfg(windows)]
#[test]
fn confirmed_update_current_or_unsupported_closes_dialog_and_skip_persists_tag() {
    for (outcome, expected_status, expected_kind) in [
        (Check::Current, UpdateStatus::Current, FeedbackKind::Info),
        (
            Check::Unsupported,
            UpdateStatus::Unsupported,
            FeedbackKind::Error,
        ),
    ] {
        let (mut app, _folder) = controller(ready());
        app.passed = true;
        app.hidden = false;
        let mut ui = Presentation::default();
        let (tx, rx) = mpsc::channel();
        app.enqueue_confirmed_update_check_for_test(rx);
        app.resume_confirmed_update("v2.3.4");
        tx.send(Ok(outcome)).unwrap();
        app.poll_updates(Instant::now());
        app.sync(&mut ui);

        assert_eq!(ui.update_status, expected_status);
        assert!(!ui.update_dialog_open);
        assert!(ui.update_offer.is_none());
        let (kind, message) = app
            .take_feedback()
            .expect("terminal confirmed check should report feedback");
        assert_eq!(kind, expected_kind);
        assert!(!message.is_empty());
    }

    let (mut app, _folder) = controller(ready());
    app.passed = true;
    app.hidden = false;
    let mut ui = Presentation::default();
    let (tx, rx) = mpsc::channel();
    app.enqueue_confirmed_update_check_for_test(rx);
    app.resume_confirmed_update("v2.3.4");
    tx.send(Err(anyhow!("offline"))).unwrap();
    app.poll_updates(Instant::now());
    app.action(&mut ui, Action::SkipUpdate, "").unwrap();
    app.sync(&mut ui);
    assert!(!ui.update_dialog_open);
    assert_eq!(
        Config::load(&app.path)
            .unwrap()
            .options
            .skipped_update_version
            .as_deref(),
        Some("v2.3.4")
    );
}

#[cfg(windows)]
#[test]
fn confirmed_update_download_failure_survives_auto_check_toggle_and_skipped_tag() {
    let (mut app, _folder) = controller(ready());
    app.passed = true;
    app.hidden = false;
    app.startup_pending = false;
    app.runtime.config.options.skipped_update_version = Some("v2.3.4".into());
    let mut ui = Presentation::default();

    let (tx, rx) = mpsc::channel();
    app.enqueue_confirmed_update_check_for_test(rx);
    let (download, rx) = mpsc::channel();
    app.enqueue_update_download_for_test(rx);
    app.resume_confirmed_update("v2.3.4");
    tx.send(Ok(Check::Available(Target::for_test("2.3.4", false))))
        .unwrap();
    app.poll_updates(Instant::now());
    app.sync(&mut ui);
    assert!(matches!(ui.update_status, UpdateStatus::Downloading(_)));

    download.send(Err(anyhow!("offline"))).unwrap();
    app.poll_updates(Instant::now());
    app.sync(&mut ui);
    assert_eq!(ui.update_status, UpdateStatus::DownloadFailed);
    assert!(ui.update_dialog_open);
    app.action(&mut ui, Action::SetAutoCheckUpdates, "0")
        .unwrap();
    app.sync(&mut ui);
    assert!(
        ui.update_dialog_open,
        "disabling auto check must not dismiss a confirmed update after download failure"
    );

    app.action(&mut ui, Action::Elevate, "").unwrap();
    assert!(
        app.exit.is_none(),
        "elevation must stay blocked while download failure retry dialog is open"
    );

    app.action(&mut ui, Action::RemindUpdateLater, "").unwrap();
    app.sync(&mut ui);
    assert!(!ui.update_dialog_open);

    app.action(&mut ui, Action::Elevate, "").unwrap();
    assert!(app.exit.is_some());
}

#[cfg(windows)]
#[test]
fn hidden_committing_update_reshows_window_on_failure_and_terminal_check() {
    use crate::presenter::presentation::WindowCommand;

    // 1. CheckFailed while hidden in tray re-shows the window.
    let (mut app, _folder) = controller(ready());
    app.passed = true;
    app.hidden = false;
    app.startup_pending = false;
    app.runtime.config.options.close_to_tray = true;
    let mut ui = Presentation::default();
    let (tx, rx) = mpsc::channel();
    app.enqueue_confirmed_update_check_for_test(rx);
    app.resume_confirmed_update("v2.3.4");
    app.action(&mut ui, Action::Close, "").unwrap();
    assert!(app.hidden);
    ui.window_command = None;

    tx.send(Err(anyhow!("network timeout"))).unwrap();
    app.tick(&mut ui);
    assert_eq!(ui.update_status, UpdateStatus::CheckFailed);
    assert!(!app.hidden);
    assert_eq!(ui.window_command, Some(WindowCommand::Show));

    // 2. Preparing -> Downloading stays hidden, then DownloadFailed re-shows the window.
    let (mut app, _folder) = controller(ready());
    app.passed = true;
    app.hidden = false;
    app.startup_pending = false;
    app.runtime.config.options.close_to_tray = true;
    let mut ui = Presentation::default();
    let (tx, rx) = mpsc::channel();
    let (dl_tx, dl_rx) = mpsc::channel();
    app.enqueue_confirmed_update_check_for_test(rx);
    app.enqueue_update_download_for_test(dl_rx);
    app.resume_confirmed_update("v2.3.4");
    app.action(&mut ui, Action::Close, "").unwrap();
    assert!(app.hidden);
    ui.window_command = None;

    tx.send(Ok(Check::Available(Target::for_test("2.3.4", false))))
        .unwrap();
    app.tick(&mut ui);
    assert!(matches!(app.updates.status, UpdateStatus::Downloading(_)));
    assert!(app.hidden);
    assert_eq!(ui.window_command, None);

    dl_tx.send(Err(anyhow!("download reset"))).unwrap();
    app.tick(&mut ui);
    assert_eq!(ui.update_status, UpdateStatus::DownloadFailed);
    assert!(!app.hidden);
    assert_eq!(ui.window_command, Some(WindowCommand::Show));

    // 3. Check::Current while hidden in tray re-shows the window so feedback is visible.
    let (mut app, _folder) = controller(ready());
    app.passed = true;
    app.hidden = false;
    app.startup_pending = false;
    app.runtime.config.options.close_to_tray = true;
    let mut ui = Presentation::default();
    let (tx, rx) = mpsc::channel();
    app.enqueue_confirmed_update_check_for_test(rx);
    app.resume_confirmed_update("v2.3.4");
    app.action(&mut ui, Action::Close, "").unwrap();
    assert!(app.hidden);
    ui.window_command = None;

    tx.send(Ok(Check::Current)).unwrap();
    app.tick(&mut ui);
    assert_eq!(ui.update_status, UpdateStatus::Current);
    assert!(!app.hidden);
    assert_eq!(ui.window_command, Some(WindowCommand::Show));

    // 4. Apply failure while hidden in tray re-shows the window.
    let (mut app, dir) = controller(ready());
    app.passed = true;
    app.hidden = true;
    app.startup_pending = false;
    app.path = dir.path().join("missing").join("config.json");
    let mut ui = Presentation::default();
    app.offer_update_for_test(&mut ui, Target::for_test("2.3.4", false), None, true);
    app.updates.status = UpdateStatus::Applying;
    app.begin_user_update("v2.3.4").unwrap();
    ui.window_command = None;
    app.tick(&mut ui);
    assert_eq!(ui.update_status, UpdateStatus::ApplyFailed);
    assert!(!app.hidden);
    assert_eq!(ui.window_command, Some(WindowCommand::Show));
}

#[test]
fn hidden_download_failure_reshows_window_on_all_platforms() {
    use crate::presenter::presentation::WindowCommand;

    let (mut app, _folder) = controller(ready());
    app.passed = true;
    app.hidden = false;
    app.startup_pending = false;
    app.runtime.config.options.close_to_tray = true;
    let mut ui = Presentation::default();
    let (dl_tx, dl_rx) = mpsc::channel();
    app.enqueue_update_download_for_test(dl_rx);
    app.offer_update_for_test(&mut ui, Target::for_test("2.3.4", false), None, true);
    app.action(&mut ui, Action::AcceptUpdate, "").unwrap();
    assert!(matches!(app.updates.status, UpdateStatus::Downloading(_)));

    app.action(&mut ui, Action::Close, "").unwrap();
    assert!(app.hidden);
    ui.window_command = None;

    dl_tx.send(Err(anyhow!("connection dropped"))).unwrap();
    app.tick(&mut ui);
    assert_eq!(ui.update_status, UpdateStatus::DownloadFailed);
    assert!(!app.hidden);
    assert_eq!(ui.window_command, Some(WindowCommand::Show));
}
