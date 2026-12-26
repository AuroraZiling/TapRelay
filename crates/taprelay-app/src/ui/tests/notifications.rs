use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use crate::{
    presenter::controller::Shell,
    runtime::passthrough::{Notice, Status},
};
use nsh_base::ToastTransitionStatus;
use nsh_core::{AccessibilityRole, LiveRegion, MountItem};
use taprelay_ui::ToastKey;

use super::support::open;

type SeenRegions = Arc<Mutex<Vec<(String, Option<String>, LiveRegion)>>>;

#[test]
fn feedback_notifications_deduplicate_dismiss_and_auto_hide() {
    let mut session = open();
    session.app.pause_clock().unwrap();

    session.handle.update(false, |controller, _| {
        controller.say("Test sent".into());
    });
    session.app.run_for(Duration::ZERO).unwrap();

    assert_eq!(session.handle.with(|ctx| ctx.toasts.visible().len()), 1);
    let status_node = session
        .app
        .screen()
        .accessibility(Some("id:toast-host >> role:status"))
        .unwrap()
        .unwrap();
    assert_eq!(status_node.role, Some(AccessibilityRole::Status));
    assert_eq!(status_node.label.as_deref(), Some("Test sent"));

    session.handle.update(false, |controller, _| {
        controller.say("Test sent".into());
    });
    session.app.run_for(Duration::ZERO).unwrap();
    assert_eq!(session.handle.with(|ctx| ctx.toasts.visible().len()), 1);

    session.app.hover("id:toast-host >> role:status").unwrap();
    assert_eq!(
        session.app.screen().count("id:toast-host >> role:button"),
        Ok(1),
        "the notification must have exactly one close button, including on hover"
    );

    session
        .app
        .press("id:toast-host >> role:button[Close]")
        .unwrap();
    let after_close = session.handle.with(|ctx| ctx.toasts.visible());
    assert!(
        after_close
            .iter()
            .all(|toast| toast.status == ToastTransitionStatus::Ending),
        "the close button must dismiss the notification: {after_close:?}"
    );
    session.app.hover("id:page-header").unwrap();
    session.app.run_for(Duration::from_millis(500)).unwrap();
    let after_exit = session.handle.with(|ctx| ctx.toasts.visible());
    assert!(after_exit.is_empty(), "{after_exit:?}");

    session.handle.update(false, |controller, _| {
        controller.say("Test sent".into());
    });
    session.app.run_for(Duration::ZERO).unwrap();
    assert_eq!(session.handle.with(|ctx| ctx.toasts.visible().len()), 1);

    session.app.run_for(Duration::from_millis(11_000)).unwrap();
    let after_timeout = session.handle.with(|ctx| ctx.toasts.visible());
    assert!(after_timeout.is_empty(), "{after_timeout:?}");
}

#[test]
fn notification_content_exposes_a_polite_live_region_in_both_languages() {
    let mut session = open();
    let seen_regions: SeenRegions = Arc::new(Mutex::new(Vec::new()));
    let tracked = seen_regions.clone();

    session.app.observe(move |_, batch| {
        let mut records = tracked.lock().unwrap();
        for item in &batch.items {
            if let MountItem::ViewProps { props, .. } = item
                && props.accessibility.role == AccessibilityRole::Status
                && let Some(label) = &props.accessibility.label
            {
                records.push((
                    label.to_string(),
                    props
                        .accessibility
                        .value
                        .as_ref()
                        .and_then(|v| v.text.as_deref().map(str::to_owned)),
                    props.accessibility.live_region,
                ));
            }
        }
    });

    for (locale, message) in [("en", "Connected to Tablet"), ("zh-CN", "已连接到平板")] {
        seen_regions.lock().unwrap().clear();
        let text = message.to_owned();
        session.handle.update(false, move |controller, ui| {
            ui.locale = locale.to_owned();
            controller.say(text);
        });
        session.app.run_for(Duration::ZERO).unwrap();

        let selector = format!("id:toast-host >> role:status[{message}]");
        let node = session
            .app
            .screen()
            .accessibility(Some(&selector))
            .unwrap()
            .unwrap();
        assert_eq!(node.role, Some(AccessibilityRole::Status));
        assert_eq!(node.label.as_deref(), Some(message));
        assert_eq!(node.value.as_deref(), Some(message));
        let dismiss = crate::i18n::tr(locale, "common.dismiss");
        assert!(
            session
                .app
                .screen()
                .matches(&format!("id:toast-host >> role:button[{dismiss}]"))
                .unwrap()
        );

        let records = seen_regions.lock().unwrap();
        assert!(
            records.iter().any(|(label, value, live)| {
                label == message && value.as_deref() == Some(message) && *live == LiveRegion::Polite
            }),
            "status toast `{message}` must mount with LiveRegion::Polite"
        );
    }
}

#[test]
fn passthrough_feedback_does_not_emit_window_or_system_notifications() {
    let session = open();
    session.handle.update(false, |controller, ui| {
        controller.runtime.config.options.passthrough_overlay = false;
        controller.hidden = true;
        controller.runtime.config.options.notifications = true;
        let Shell::Headless { foreground, .. } = &mut controller.desktop else {
            unreachable!()
        };
        *foreground = false;

        for status in [Status::Controlling, Status::Stopped, Status::Disconnected] {
            controller.passthrough_feedback(
                Some(Notice {
                    status,
                    device: "Tablet".into(),
                }),
                ui,
            );
            assert!(controller.pending_notification.is_none());
        }

        let Shell::Headless { notifications, .. } = &controller.desktop else {
            unreachable!()
        };
        assert!(notifications.borrow().is_empty());
    });
}

#[test]
fn foreground_errors_keep_window_feedback_without_consuming_system_notification_cooldown() {
    let mut session = open();
    let operation_error = session.handle.with(|ctx| ctx.tr("error.operation"));

    session.handle.update(false, move |controller, _| {
        controller.runtime.config.options.notifications = true;
        controller.error("Foreground failure");
        assert_eq!(
            controller.pending_notification.as_deref(),
            Some(operation_error.as_str())
        );

        let Shell::Headless {
            foreground,
            notifications,
            ..
        } = &mut controller.desktop
        else {
            unreachable!()
        };
        assert!(notifications.borrow().is_empty());
        *foreground = false;
        assert!(!controller.hidden);

        controller.runtime.config.options.notifications = false;
        controller.notify_error("Disabled");
        controller.runtime.config.options.notifications = true;
        controller.notify_error("Background failure");
        controller.notify_error("Repeated failure");

        let Shell::Headless { notifications, .. } = &controller.desktop else {
            unreachable!()
        };
        assert_eq!(
            *notifications.borrow(),
            vec![("TapRelay".into(), "Background failure".into())]
        );
    });
    session.app.run_for(Duration::ZERO).unwrap();

    assert_eq!(session.handle.with(|ctx| ctx.toasts.visible().len()), 1);
}

#[test]
fn progress_notifications_persist_and_clear_without_removing_feedback() {
    let mut session = open();
    session.app.pause_clock().unwrap();

    session.handle.update(false, |_, ui| {
        ui.progress_message = "Sending…".into();
    });
    session.app.run_for(Duration::ZERO).unwrap();

    // Advance the manual clock directly without running `controller.sync`, which would clear the
    // synthetic `ui.progress_message` before the 6-second persistence window finishes.
    let six_secs_later = session.app.clock().now() + Duration::from_secs(6);
    session.app.clock().advance_to(six_secs_later);
    session.handle.with(|ctx| ctx.toasts.advance());
    session.app.run_for(Duration::ZERO).unwrap();

    assert_eq!(session.handle.with(|ctx| ctx.toasts.visible().len()), 1);
    assert_eq!(
        session
            .app
            .screen()
            .matches("id:toast-host >> role:status[Sending…]"),
        Ok(true)
    );

    session.handle.update(false, |controller, _| {
        controller.say("Test sent".into());
    });
    session.app.run_for(Duration::ZERO).unwrap();
    assert_eq!(session.handle.with(|ctx| ctx.toasts.visible().len()), 2);

    session.handle.update(true, |_, ui| {
        assert!(ui.progress_message.is_empty());
    });
    let after_exit = session.app.clock().now() + Duration::from_secs(1);
    session.app.clock().advance_to(after_exit);
    session.handle.with(|ctx| ctx.toasts.advance());
    session.app.run_for(Duration::ZERO).unwrap();

    let remaining = session.handle.with(|ctx| ctx.toasts.visible());
    assert_eq!(remaining.len(), 1);
    assert_ne!(remaining[0].key, ToastKey::Progress);
    assert_ne!(remaining[0].status, ToastTransitionStatus::Ending);
    assert_eq!(
        session
            .app
            .screen()
            .matches("id:toast-host >> role:status[Test sent]"),
        Ok(true)
    );
}
