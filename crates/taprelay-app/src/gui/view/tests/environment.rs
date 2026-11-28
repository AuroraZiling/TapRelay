use super::support::{open, settle};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext};
use std::time::{Duration, Instant};

#[gpui_kit::test]
async fn startup_failure_can_copy_diagnostics_with_the_keyboard(cx: &mut TestAppContext) {
    use crate::config::Language;
    use gpui_kit::test::TestAppContextExt;

    let (handle, view, _folder) = open(cx);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view._pump = gpui_kit::Task::ready(());
            view.controller.runtime.config.options.language = Language::from_name("zh-CN").unwrap();
            view.controller.fatal = Some("private startup failure".into());
            view.controller.sync(&mut view.ui);
            view.focus.focus(window, cx);
            cx.notify();
        });
        window.render_frame(cx);
        let id = "copy-connection-diagnostics";
        assert_eq!(window.find(id).label(), Some("复制连接诊断"));
        for _ in 0..12 {
            if window.find(id).focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
        }
        assert_eq!(window.find(id).focused(), Some(true));
        window.press("enter", cx);
        let report = cx.read_from_clipboard().unwrap().text().unwrap();
        assert!(report.contains("Receiver: none selected"));
        assert!(!report.contains("private startup failure"));
    })
    .unwrap();
    cx.wait_for(handle, Duration::from_secs(1), |window, _| {
        window
            .try_find("notification-message")
            .is_some_and(|message| {
                message.role() == Some(gpui_kit::Role::Status)
                    && message.label() == Some("已复制连接诊断")
            })
    })
    .await;
}

#[gpui_kit::test]
fn environment_retry_waits_for_startup_checks(cx: &mut TestAppContext) {
    let (handle, view, _folder) = open(cx);
    settle(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| {
        for busy in [true, false] {
            let started = Instant::now() - Duration::from_secs(1);
            view.update(cx, |view, cx| {
                view.controller.started = started;
                view.ui.mode = 0;
                view.ui.busy = busy;
                view.ui.problem_busy = false;
                view.ui.problem_retry_allowed = true;
                cx.notify();
            });
            window.render_frame(cx);
            window.click("retry-checks", cx);
            assert_eq!(view.read(cx).controller.started == started, busy);
        }
    })
    .unwrap();
}
