use crate::{config::Config, presenter::action::Action, runtime::commands::BindingCommand};
use nsh_core::prelude::px;
use taprelay_core::function::{FunctionId, Shortcut};

use super::support::{attach_focus_tracker, focused_node, open, open_sized};
use crate::ui::context::UiCommand;

#[test]
fn toggling_a_binding_persists_without_blocking_unrelated_controls() {
    let mut session = open();
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();
    session.settle();
    session
        .handle
        .dispatch(UiCommand::App(Action::Navigate, "1".to_owned()));
    session.settle();
    session.app.wait_for("id:custom-mappings").unwrap();

    for expected in [false, true] {
        session.handle.with(|ctx| ctx.set_auto_pump(false));
        session
            .app
            .press("id:binding-enabled-media.play-pause")
            .unwrap();
        session.app.settle();

        let (busy, groups_busy, row_pending) = session.handle.read(|controller, ui| {
            let pending = ui
                .binding
                .rows
                .iter()
                .find(|row| row.id == "media.play-pause")
                .is_some_and(|row| row.pending);
            (controller.runtime.busy(), ui.groups.busy, pending)
        });
        assert!(busy);
        assert!(!groups_busy);
        assert!(row_pending);
        assert!(
            session
                .app
                .screen()
                .enabled("id:binding-enabled-media.previous")
                .unwrap()
        );
        assert!(session.app.screen().enabled("id:custom-mappings").unwrap());
        assert!(
            session
                .app
                .screen()
                .enabled("id:scope-media.previous")
                .unwrap()
        );

        session.handle.with(|ctx| ctx.set_auto_pump(true));
        session.settle();

        assert_eq!(
            session.handle.read(|controller, _| {
                controller.runtime.config.functions[&FunctionId::MediaPlayPause].enabled
            }),
            expected
        );
        session
            .handle
            .update(false, |controller, ui| controller.tick(ui));
        assert_eq!(
            Config::load(&session.path().join("config.json"))
                .unwrap()
                .functions[&FunctionId::MediaPlayPause]
                .enabled,
            expected
        );
    }
}

#[test]
fn completing_an_unchanged_binding_toggle_still_clears_its_pending_presentation() {
    let mut session = open();
    session.handle.with(|ctx| ctx.set_auto_pump(false));
    session
        .handle
        .dispatch(UiCommand::Binding(BindingCommand::SetFunctionEnabled {
            id: FunctionId::MediaPlayPause,
            enabled: true,
        }));
    session.app.settle();

    let pending = session.handle.read(|_, ui| ui.binding);
    assert!(pending.rows.iter().any(|row| row.pending));

    session.handle.with(|ctx| ctx.set_auto_pump(true));
    session.settle();

    let current = session.handle.read(|_, ui| ui.binding);
    assert_ne!(current, pending);
    assert!(current.rows.iter().all(|row| !row.pending));
}

#[test]
fn capture_escape_keeps_existing_shortcuts_and_restores_focus() {
    let mut session = open();
    let tracker = attach_focus_tracker(&mut session);
    session.app.press("id:0-1").unwrap();
    session.settle();

    let (row_id, before) = session.handle.read(|controller, ui| {
        let id = ui
            .binding
            .rows
            .iter()
            .find(|row| row.enabled && row.shortcuts.len() < 2)
            .expect("expected an enabled row with an open shortcut slot")
            .id
            .clone();
        (id, controller.runtime.config.functions.clone())
    });
    let add_selector = format!("id:binding-add-{row_id}");
    let target_id = session
        .app
        .screen()
        .press_target(&add_selector)
        .unwrap()
        .expect("binding add button must be pressable");

    for _ in 0..32 {
        if focused_node(&session, &tracker) == Some(target_id) {
            break;
        }
        session.app.press_key("tab").unwrap();
    }
    assert_eq!(focused_node(&session, &tracker), Some(target_id));

    session.app.press_key("enter").unwrap();
    session.wait_until(|controller, _| controller.recording());
    assert!(session.handle.read(|controller, _| controller.recording()));

    session.app.press(&add_selector).unwrap();
    session.pump();
    assert!(session.handle.read(|controller, _| controller.recording()));

    session.app.clear_commands();
    session.app.press_key("escape").unwrap();
    session.wait_until(|controller, _| !controller.recording());
    session.settle();

    assert!(!session.handle.read(|controller, _| controller.recording()));
    assert_eq!(
        session
            .handle
            .read(|controller, _| controller.runtime.config.functions.clone()),
        before
    );
    assert_eq!(focused_node(&session, &tracker), Some(target_id));
}

#[test]
fn shortcut_button_records_cancels_and_removes_without_cross_triggering() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session
        .app
        .press("id:binding-add-media.play-pause")
        .unwrap();
    session.wait_until(|controller, _| controller.recording());
    assert!(session.handle.read(|controller, _| controller.recording()));

    session.app.press_key("f8").unwrap();
    session.wait_until(|controller, _| !controller.recording());

    let recorded_text = session
        .app
        .screen()
        .match_texts("id:binding-media.play-pause-0")
        .unwrap()
        .join("");
    assert!(
        recorded_text.contains("F8"),
        "expected F8 on recorded chip, got {recorded_text:?}"
    );
    session.settle();
    let add = session
        .app
        .screen()
        .accessibility(Some("id:binding-add-media.play-pause"))
        .unwrap()
        .unwrap();
    assert_eq!(
        add.label.as_deref(),
        Some("Add a shortcut for Play / Pause")
    );
    session
        .handle
        .update(false, |controller, ui| controller.tick(ui));
    assert_eq!(
        Config::load(&session.path().join("config.json"))
            .unwrap()
            .functions[&FunctionId::MediaPlayPause]
            .shortcuts,
        vec![Shortcut::keyboard(Default::default(), 0x77)]
    );

    let before = session
        .handle
        .read(|controller, _| controller.runtime.config.functions.clone());
    for trigger in [
        "id:binding-media.play-pause-0",
        "id:binding-add-media.play-pause",
    ] {
        session.app.press(trigger).unwrap();
        session.wait_until(|controller, _| controller.recording());
        assert!(session.handle.read(|controller, _| controller.recording()));
        assert!(
            session
                .app
                .screen()
                .enabled("id:capture-cancel-media.play-pause")
                .unwrap()
        );
        session
            .app
            .press("id:capture-cancel-media.play-pause")
            .unwrap();
        session.wait_until(|controller, _| !controller.recording());
        session.settle();
        assert!(!session.handle.read(|controller, _| controller.recording()));
        assert_eq!(
            session
                .handle
                .read(|controller, _| controller.runtime.config.functions.clone()),
            before
        );
    }

    session.app.press("id:remove-media.play-pause-0").unwrap();
    session.settle();
    session
        .handle
        .update(false, |controller, ui| controller.tick(ui));
    assert!(!session.handle.read(|controller, _| controller.recording()));
    assert!(
        session
            .app
            .screen()
            .matches("id:binding-add-media.play-pause")
            .unwrap()
    );
    assert!(session.handle.read(|controller, _| {
        controller.runtime.config.functions[&FunctionId::MediaPlayPause]
            .shortcuts
            .is_empty()
    }));
    assert!(
        Config::load(&session.path().join("config.json"))
            .unwrap()
            .functions[&FunctionId::MediaPlayPause]
            .shortcuts
            .is_empty()
    );
}

#[test]
fn cancel_button_layout_updates_capture_cancel_rect_and_preempts_left_mouse_capture() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    assert_eq!(
        session
            .handle
            .read(|controller, _| controller.runtime.capture_cancel_rect()),
        None
    );

    let before = session
        .handle
        .read(|controller, _| controller.runtime.config.functions.clone());

    session
        .app
        .press("id:binding-add-media.play-pause")
        .unwrap();
    session.wait_until(|controller, _| {
        controller.recording() && controller.runtime.capture_cancel_rect().is_some()
    });

    let center = session.hook_center("id:capture-cancel-media.play-pause");
    session.click_at_hook_point(center);
    assert!(!session.handle.read(|c, _| c.recording()));

    assert_eq!(
        session
            .handle
            .read(|controller, _| controller.runtime.capture_cancel_rect()),
        None
    );
    assert_eq!(
        session
            .handle
            .read(|controller, _| controller.runtime.config.functions.clone()),
        before
    );
}

#[test]
fn cancel_rect_tracks_ancestor_scroll_for_function_shortcuts() {
    let mut session = open_sized(900.0, 500.0);
    session.app.press("id:0-1").unwrap();
    session.settle();

    let before = session
        .handle
        .read(|controller, _| controller.runtime.config.functions.clone());

    session
        .app
        .press("id:binding-add-media.play-pause")
        .unwrap();
    session.wait_until(|controller, _| {
        controller.recording() && controller.runtime.capture_cancel_rect().is_some()
    });

    let cancel = "id:capture-cancel-media.play-pause";
    let old_point = session.hook_center(cancel);
    let mut previous = old_point;
    for delta in [10.0, 30.0] {
        session.app.scroll("id:bindings", px(delta)).unwrap();
        let current = session.hook_center(cancel);
        assert!(current.1 < previous.1);
        let rect = session
            .handle
            .read(|c, _| c.runtime.capture_cancel_rect())
            .unwrap();
        assert!(rect.contains(current.0, current.1));
        previous = current;
    }
    let rect = session
        .handle
        .read(|c, _| c.runtime.capture_cancel_rect())
        .unwrap();
    assert!(!rect.contains(old_point.0, old_point.1));
    session.click_at_hook_point(previous);
    assert!(!session.handle.read(|c, _| c.recording()));
    assert_eq!(
        session.handle.read(|c, _| c.runtime.capture_cancel_rect()),
        None
    );
    assert_eq!(
        session
            .handle
            .read(|c, _| c.runtime.config.functions.clone()),
        before
    );
}

#[test]
fn builtin_bindings_only_show_hold_badges_for_distinct_hold_actions() {
    let mut session = open();
    session.settle();
    session.app.press("id:0-1").unwrap();
    session.settle();

    assert_eq!(
        session.app.screen().matches("id:gesture-media.previous-1"),
        Ok(true)
    );
    assert_eq!(
        session.app.screen().matches("id:gesture-media.next-1"),
        Ok(true)
    );
    for id in [
        "id:gesture-media.volume-up-1",
        "id:gesture-media.volume-down-1",
        "id:gesture-media.mute-1",
    ] {
        assert_eq!(session.app.screen().matches(id), Ok(false), "{id}");
    }
}
