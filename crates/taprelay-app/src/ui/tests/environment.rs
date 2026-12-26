use std::time::{Duration, Instant};

use crate::config::Language;
use nsh_core::AccessibilityRole;

use super::support::{FocusObserver, open};

#[test]
fn startup_failure_can_copy_diagnostics_with_the_keyboard() {
    let mut session = open();
    let focus = FocusObserver::install(&mut session.app);

    session.handle.update(true, |controller, _| {
        controller.runtime.config.options.language = Language::from_name("zh-CN").unwrap();
        controller.fatal = Some("private startup failure".into());
    });
    session.app.run_for(Duration::ZERO).unwrap();

    let copy_node = session
        .app
        .screen()
        .accessibility(Some("id:copy-connection-diagnostics"))
        .unwrap()
        .unwrap();
    assert_eq!(copy_node.label.as_deref(), Some("复制连接诊断"));

    focus.tab_to(&mut session.app, "copy-connection-diagnostics", 12);
    session.app.press_key("enter").unwrap();

    let report = session
        .app
        .screen()
        .clipboard()
        .expect("diagnostics must be written to clipboard");
    assert!(report.contains("Receiver: none selected"));
    assert!(!report.contains("private startup failure"));

    session
        .app
        .wait_for("id:toast-host >> role:status")
        .unwrap();
    let toast_node = session
        .app
        .screen()
        .accessibility(Some("id:toast-host >> role:status"))
        .unwrap()
        .unwrap();
    assert_eq!(toast_node.role, Some(AccessibilityRole::Status));
    assert_eq!(toast_node.label.as_deref(), Some("已复制连接诊断"));
}

#[test]
fn environment_retry_waits_for_startup_checks() {
    let mut session = open();
    session.settle();
    session.app.pause_clock().unwrap();

    for busy in [true, false] {
        let started = Instant::now() - Duration::from_secs(1);
        session.handle.update(false, move |controller, ui| {
            controller.started = started;
            ui.mode = 0;
            ui.busy = busy;
            ui.problem_busy = false;
            ui.problem_retry_allowed = true;
        });
        session.app.run_for(Duration::ZERO).unwrap();

        let retry_node = session
            .app
            .screen()
            .accessibility(Some("id:retry-checks"))
            .unwrap()
            .unwrap();
        assert_eq!(retry_node.disabled, busy);

        if busy {
            assert!(session.app.press("id:retry-checks").is_err());
        } else {
            session.app.press("id:retry-checks").unwrap();
        }
        assert_eq!(
            session.handle.read(|controller, _| controller.started) == started,
            busy
        );
    }
}
