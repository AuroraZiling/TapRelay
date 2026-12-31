use std::time::{Duration, Instant};

use crate::{
    config::{Config, Language},
    runtime::CapturePhase,
};
use nsh_core::{Bounds, Command, NodeId, Points, Size, prelude::px};
use taprelay_core::{
    function::{FunctionId, Shortcut},
    input::{InputCode, InputEvent, MouseButton},
    mapping::{CustomMapping, MappingOutput},
};

use super::support::{FocusObserver, TestSession, open, open_sized, open_with_config};
use crate::ui::context::UiCommand;

fn node_id_by_test_id(session: &TestSession, test_id: &str) -> Option<NodeId> {
    session
        .app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|node| !node.hidden && node.test_id.as_deref() == Some(test_id))
        .map(|node| node.id)
}

fn last_focused_command(session: &TestSession) -> Option<NodeId> {
    session
        .app
        .screen()
        .commands()
        .iter()
        .rev()
        .find_map(|(id, cmd)| matches!(cmd, Command::Focus | Command::FocusInPlace).then_some(*id))
}

#[test]
fn opening_mapping_editor_dismisses_the_edit_tooltip() {
    let mut config = Config::default();
    config.options.language = Language::from_name("zh-CN").unwrap();
    config.custom_mappings.push(CustomMapping {
        id: 1,
        name: "倍速".into(),
        enabled: true,
        shortcuts: vec![Shortcut::keyboard(Default::default(), 0x77)],
        output: MappingOutput::Keyboard {
            usage: 5,
            modifiers: 0,
        },
        groups: Default::default(),
    });

    let mut session = open_with_config(900.0, 620.0, config, None);
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();

    let edit_a11y = session
        .app
        .screen()
        .accessibility(Some("id:mapping-edit-1"))
        .unwrap()
        .expect("mapping-edit-1 must be accessible");
    assert_eq!(edit_a11y.name, "编辑 倍速");
    assert!(!session.app.screen().shows("编辑 倍速"));

    session.app.hover("id:mapping-edit-1").unwrap();
    session.app.wait(Duration::from_millis(600)).unwrap();
    assert!(session.app.screen().shows("编辑 倍速"));

    session
        .handle
        .dispatch(UiCommand::Mapping("edit", "1".to_owned()));
    session.app.wait_for("id:mapping-name").unwrap();
    assert!(!session.app.screen().matches("id:mapping-edit-1").unwrap());
    assert!(!session.app.screen().shows("编辑 倍速"));
    session.app.wait(Duration::from_secs(1)).unwrap();
    assert!(!session.app.screen().shows("编辑 倍速"));

    session.app.press("id:mapping-back").unwrap();
    session.app.wait_for("id:mapping-edit-1").unwrap();
    session.app.hover("id:mapping-edit-1").unwrap();
    session
        .handle
        .dispatch(UiCommand::Mapping("edit", "1".to_owned()));
    session.app.wait_for("id:mapping-name").unwrap();
    session.app.wait(Duration::from_millis(700)).unwrap();
    assert!(!session.app.screen().shows("编辑 倍速"));
}

#[test]
fn cancelling_output_capture_does_not_record_the_cancel_click() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();

    session.app.press("id:mapping-record-output").unwrap();
    session.wait_until(|controller, _| controller.recording());
    session.app.press_key("f8").unwrap();
    session.wait_until(|controller, _| !controller.recording());
    let original = session.handle.read(|_, ui| ui.mapping.selected_output);
    assert_eq!(original.value, "key/65");

    session.app.press("id:mapping-record-output").unwrap();
    session.wait_until(|controller, _| {
        controller.recording() && controller.runtime.capture_cancel_rect().is_some()
    });
    let cancel_rect = session
        .handle
        .read(|controller, _| controller.runtime.capture_cancel_rect())
        .expect("output cancel button must publish CaptureCancelRect");
    let cx = (cancel_rect.left + cancel_rect.right) / 2;
    let cy = (cancel_rect.top + cancel_rect.bottom) / 2;
    assert!(cancel_rect.contains(cx, cy));

    session.app.press("id:mapping-cancel-output").unwrap();
    session.settle();
    assert!(!session.handle.read(|controller, _| controller.recording()));
    assert_eq!(
        session.handle.read(|_, ui| ui.mapping.selected_output),
        original
    );

    session.app.press("id:mapping-record-output").unwrap();
    session.wait_until(|controller, _| {
        controller
            .runtime
            .capture()
            .is_some_and(|cap| cap.phase == CapturePhase::Recording)
    });
    session.handle.update(false, |controller, _| {
        for down in [true, false] {
            controller.runtime.window_key(InputEvent {
                code: InputCode::Mouse(MouseButton::Left),
                down,
                captured: Instant::now(),
            });
        }
    });
    session.wait_until(|controller, _| !controller.recording());
    assert_eq!(
        session
            .handle
            .read(|_, ui| ui.mapping.selected_output.value),
        "mouse/0"
    );
}

#[test]
fn saving_an_invalid_mapping_from_the_leave_dialog_returns_to_editor_with_error() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session.app.type_text("id:mapping-name", "Unsaved").unwrap();

    session.app.press("id:mapping-save").unwrap();
    assert!(!session.handle.read(|_, ui| ui.mapping.error.is_empty()));

    session.app.press("id:mapping-back").unwrap();
    assert!(
        session
            .app
            .screen()
            .matches("id:mapping-leave-dialog")
            .unwrap()
    );

    session.app.clear_commands();
    session.app.press("id:dialog-save").unwrap();
    session.settle();

    assert!(
        !session
            .app
            .screen()
            .matches("id:mapping-leave-dialog")
            .unwrap()
    );
    assert!(session.handle.read(|_, ui| ui.mapping.editor));
    assert!(
        session
            .app
            .screen()
            .matches("id:mapping-form-error")
            .unwrap()
    );
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-add-input")
    );
    assert_eq!(
        session.handle.read(|_, ui| ui.mapping.error),
        session.handle.read(|c, _| c.tr("mappings.missing_input"))
    );
    session.app.press("id:mapping-add-input").unwrap();
    session.wait_until(|c, _| c.recording());
    session.app.press_key("f8").unwrap();
    session.wait_until(|c, _| !c.recording());
    session.app.clear_commands();
    session.app.press("id:mapping-save").unwrap();
    session.settle();
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-record-output")
    );
    assert_eq!(
        session.handle.read(|_, ui| ui.mapping.error),
        session.handle.read(|c, _| c.tr("mappings.missing_output"))
    );
}

#[test]
fn mapping_shortcuts_cancel_recording_without_changing_inputs_and_remove_without_recording() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();

    session.app.press("id:mapping-add-input").unwrap();
    session.wait_until(|controller, _| controller.recording());
    session.app.press_key("f8").unwrap();
    session.wait_until(|controller, _| !controller.recording());

    let expected = vec![Shortcut::keyboard(Default::default(), 0x77)];
    for trigger in ["id:mapping-input-0", "id:mapping-add-input"] {
        session.app.press(trigger).unwrap();
        session.wait_until(|controller, _| controller.recording());
        assert!(session.handle.read(|controller, _| controller.recording()));
        assert!(
            session
                .app
                .screen()
                .enabled("id:mapping-cancel-capture")
                .unwrap()
        );
        session.app.press("id:mapping-cancel-capture").unwrap();
        session.wait_until(|controller, _| !controller.recording());
        session.settle();
        assert!(!session.handle.read(|controller, _| controller.recording()));
        assert_eq!(
            session.handle.read(|controller, _| {
                controller
                    .mapping_draft
                    .as_ref()
                    .unwrap()
                    .mapping
                    .shortcuts
                    .clone()
            }),
            expected
        );
    }

    session.app.press("id:mapping-remove-input-0").unwrap();
    session.settle();
    assert!(session.handle.read(|_, ui| ui.mapping.inputs.is_empty()));
    assert!(!session.handle.read(|controller, _| controller.recording()));
}

#[test]
fn adding_and_removing_an_alternate_shortcut_keeps_keyboard_focus_in_the_editor() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    for key in ["f7", "f8"] {
        session.app.press("id:mapping-add-input").unwrap();
        session.wait_until(|c, _| c.recording());
        session.app.press_key(key).unwrap();
        session.wait_until(|c, _| !c.recording());
    }
    session.settle();
    assert!(
        !session
            .app
            .screen()
            .matches("id:mapping-add-input")
            .unwrap()
    );
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-input-1")
    );
    session.app.press_key("enter").unwrap();
    session.wait_until(|c, ui| c.recording() && ui.mapping.capture_slot == 1);
    session.app.press_key("f9").unwrap();
    session.wait_until(|c, _| !c.recording());
    session.app.press("id:mapping-remove-input-0").unwrap();
    session.settle();
    assert_eq!(
        session
            .handle
            .read(|_, ui| ui.mapping.inputs[0].keys.clone()),
        ["F9"]
    );
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-input-0")
    );
    session.app.press_key("tab").unwrap();
    session.app.press_key("enter").unwrap();
    session.settle();
    assert!(session.handle.read(|_, ui| ui.mapping.inputs.is_empty()));
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-add-input")
    );
}

#[test]
fn searchable_output_choice_hides_mouse_modifiers_and_restores_keyboard_modifiers() {
    let ctrl_label = if cfg!(target_os = "macos") {
        "Control"
    } else {
        "Ctrl"
    };
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();

    for value in ["key/66", "mouse/4", "key/67"] {
        let option = session.handle.read(move |_, ui| {
            ui.mapping
                .output_options
                .iter()
                .find(|item| item.value == value)
                .expect("output option must exist")
                .clone()
        });

        session.app.press("id:mapping-output-choice").unwrap();
        session
            .app
            .type_text("id:mapping-output-search", &option.label)
            .unwrap();
        session
            .app
            .press(&format!("role:option[{}]", option.label))
            .unwrap();
        session.settle();

        assert_eq!(
            session
                .handle
                .read(|_, ui| ui.mapping.selected_output.value),
            value
        );

        if option.is_mouse() {
            for idx in 0..4 {
                assert!(
                    !session
                        .app
                        .screen()
                        .matches(&format!("id:output-modifier-{idx}"))
                        .unwrap()
                );
            }
            let preview = session
                .app
                .screen()
                .match_texts("id:mapping-output-preview")
                .unwrap()
                .join(" ");
            assert!(preview.contains(&option.label));
            assert!(!preview.contains(ctrl_label));
        } else {
            for idx in 0..4 {
                assert!(
                    session
                        .app
                        .screen()
                        .matches(&format!("id:output-modifier-{idx}"))
                        .unwrap()
                );
            }
            if value == "key/66" {
                session.app.press("id:output-modifier-0").unwrap();
                assert!(session.handle.read(|_, ui| ui.mapping.ctrl));
            }
            let preview = session
                .app
                .screen()
                .match_texts("id:mapping-output-preview")
                .unwrap()
                .join(" ");
            assert!(
                preview.contains(ctrl_label),
                "expected Ctrl modifier preserved in preview, got {preview:?}"
            );
        }
    }
}

#[test]
fn recording_and_search_edit_the_same_output_without_losing_modifiers() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session.app.press("id:output-modifier-1").unwrap();
    session.app.press("id:mapping-output-choice").unwrap();
    session
        .app
        .type_text("id:mapping-output-search", "F9")
        .unwrap();
    session.app.press_key("enter").unwrap();
    session.settle();

    for (key, expected) in [("escape", "F9"), ("f10", "F10")] {
        session.app.press("id:mapping-record-output").unwrap();
        session.wait_until(|controller, _| controller.recording());
        session.app.press_key(key).unwrap();
        session.wait_until(|controller, _| !controller.recording());
        let preview = session
            .app
            .screen()
            .match_texts("id:mapping-output-preview")
            .unwrap()
            .join(" ");
        assert!(preview.contains("Shift") && preview.contains(expected));
    }

    session.app.press("id:mapping-output-choice").unwrap();
    session.app.press_key("escape").unwrap();
    session.settle();
    assert!(session.handle.read(|_, ui| ui.mapping.editor
        && !ui.mapping.leave_open
        && ui.mapping.shift
        && ui.mapping.selected_output.label == "F10"));
}

#[test]
fn footer_cancel_returns_immediately_or_confirms_unsaved_changes() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session.app.press("id:mapping-cancel").unwrap();
    session.settle();
    assert!(session.app.screen().matches("id:mapping-create").unwrap());

    session.app.press("id:mapping-create").unwrap();
    session
        .app
        .type_text("id:mapping-name", "Playback")
        .unwrap();
    session.app.press("id:mapping-cancel").unwrap();
    session
        .app
        .press("id:mapping-leave-dialog >> id:dialog-cancel")
        .unwrap();
    session.settle();
    assert!(session.handle.read(|_, ui| ui.mapping.editor
        && !ui.mapping.leave_open
        && ui.mapping.name == "Playback"));
    session.app.press("id:mapping-cancel").unwrap();
    session.app.press("id:dialog-discard").unwrap();
    session.settle();
    assert!(session.handle.read(|c, ui| !ui.mapping.editor
        && c.mapping_draft.is_none()
        && c.runtime.config.custom_mappings.is_empty()));
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-create")
    );
}

#[test]
fn edits_mapping_text_and_keeps_or_discards_the_draft() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session
        .app
        .type_text("id:mapping-name", "Playback 中文")
        .unwrap();

    session.app.press("id:mapping-output-choice").unwrap();
    assert!(
        session
            .app
            .screen()
            .matches("id:mapping-output-search")
            .unwrap()
    );

    session.app.press_key("escape").unwrap();
    session.settle();
    assert!(
        !session
            .app
            .screen()
            .matches("id:mapping-output-search")
            .unwrap()
    );
    let (editor_open, leave_open) = session
        .handle
        .read(|_, ui| (ui.mapping.editor, ui.mapping.leave_open));
    assert!(editor_open);
    assert!(!leave_open);

    session.app.type_text("id:mapping-name", "").unwrap();
    session.app.press_key("escape").unwrap();
    assert!(session.app.screen().matches("id:dialog-discard").unwrap());

    session
        .app
        .press("id:mapping-leave-dialog >> id:dialog-cancel")
        .unwrap();
    assert_eq!(
        session.handle.read(|_, ui| ui.mapping.name),
        "Playback 中文"
    );

    session.app.press("id:mapping-back").unwrap();
    session.app.clear_commands();
    session.app.press("id:dialog-discard").unwrap();
    session.settle();

    assert!(session.app.screen().matches("id:mapping-create").unwrap());
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-create")
    );
    assert!(!session.handle.read(|_, ui| ui.mapping.editor));
    assert!(
        session
            .handle
            .read(|controller, _| controller.runtime.config.custom_mappings.is_empty())
    );
}

#[test]
fn mapping_save_failure_keeps_draft_then_retry_and_delete_persist() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session
        .app
        .type_text("id:mapping-name", "Save retry 中文")
        .unwrap();

    let missing_path = session.path().join("missing").join("config.json");
    session.handle.update(true, move |controller, ui| {
        controller
            .mapping_draft
            .as_mut()
            .unwrap()
            .mapping
            .shortcuts
            .push(Shortcut::keyboard(Default::default(), 0x77));
        controller
            .mapping_command(ui, "select-output", "key/5")
            .unwrap();
        controller.path = missing_path;
    });

    session.app.press("id:mapping-save").unwrap();
    session.settle();

    assert!(session.handle.read(|_, ui| ui.mapping.editor));
    assert!(
        session
            .app
            .screen()
            .matches("id:mapping-form-error")
            .unwrap()
    );
    assert_eq!(
        session.handle.read(|_, ui| ui.mapping.name),
        "Save retry 中文"
    );
    assert_eq!(
        session.app.screen().input_text("id:mapping-name").unwrap(),
        Some("Save retry 中文")
    );

    let valid_path = session.path().join("config.json");
    session.handle.update(false, move |controller, _| {
        controller.path = valid_path;
    });
    session.app.clear_commands();
    session.app.press("id:mapping-save").unwrap();
    session.settle();

    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(saved.custom_mappings.len(), 1);
    assert_eq!(saved.custom_mappings[0].name, "Save retry 中文");
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-create")
    );

    let id = saved.custom_mappings[0].id;
    session
        .app
        .press(&format!("id:mapping-delete-{id}"))
        .unwrap();
    session.settle();

    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert!(saved.custom_mappings.is_empty());
    assert!(!session.app.screen().matches("id:mapping-undo").unwrap());
}

#[test]
fn new_mapping_focuses_record_without_starting_and_retries_a_conflict_in_place() {
    let mut config = super::scopes::scope_config();
    config.options.language = Language::from_name("zh-CN").unwrap();
    config.wizard.dismissed = true;
    config.custom_mappings.push(CustomMapping {
        id: 1,
        name: "视频倍速".into(),
        enabled: true,
        shortcuts: vec![Shortcut::keyboard(Default::default(), 0x77)],
        output: MappingOutput::Keyboard {
            usage: 5,
            modifiers: 0,
        },
        groups: ["video".into()].into(),
    });
    let mut session = open_with_config(900.0, 500.0, config, None);
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session.settle();
    assert!(!session.handle.read(|c, _| c.recording()));
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-add-input")
    );
    session.app.press_key("enter").unwrap();
    session.wait_until(|c, _| c.recording());
    session.app.press_key("f8").unwrap();
    session.app.wait_for("id:mapping-capture-error").unwrap();
    let error = session
        .app
        .screen()
        .match_texts("id:mapping-capture-error")
        .unwrap()
        .join("");
    assert!(
        error.contains("视频倍速") && error.contains("Video"),
        "{error}"
    );
    session.app.press_key("f9").unwrap();
    session.wait_until(|c, ui| !c.recording() && ui.mapping.inputs.len() == 1);
    assert!(
        !session
            .app
            .screen()
            .matches("id:mapping-capture-error")
            .unwrap()
    );
    assert!(
        session
            .app
            .screen()
            .match_texts("id:mapping-input-preview")
            .unwrap()
            .join("")
            .contains("F9")
    );
}

#[test]
fn mapping_conflict_rerecords_only_the_overlapping_slot_without_leaving_or_losing_the_draft() {
    let mut config = super::scopes::scope_config();
    config.options.language = Language::from_name("en").unwrap();
    config.wizard.dismissed = true;
    let play = FunctionId::MediaPlayPause;
    let function = config.functions.get_mut(&play).unwrap();
    function.enabled = true;
    function
        .shortcuts
        .push(Shortcut::keyboard(Default::default(), 0x77));
    config
        .foreground_app_rules
        .assignments
        .insert(play, ["video".into()].into());
    let mut session = open_with_config(900.0, 500.0, config, None);
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session
        .app
        .type_text("id:mapping-name", "Duplicate")
        .unwrap();
    session.app.press("id:mapping-scope-choice").unwrap();
    session.app.press("id:mapping-scope-work").unwrap();

    for (start, key) in [
        ("id:mapping-add-input", "f7"),
        ("id:mapping-add-input", "f8"),
        ("id:mapping-record-output", "f9"),
    ] {
        session.app.press(start).unwrap();
        session.wait_until(|c, _| c.recording());
        session.app.press_key(key).unwrap();
        session.wait_until(|c, _| !c.recording());
    }
    assert!(!session.app.screen().matches("id:mapping-conflict").unwrap());
    session.app.press("id:mapping-scope-choice").unwrap();
    session.app.press("id:mapping-scope-all").unwrap();
    session.app.wait_for("id:mapping-conflict").unwrap();
    let error = session
        .app
        .screen()
        .match_texts("id:mapping-input-error")
        .unwrap()
        .join(" ");
    for detail in ["F8", "Play / Pause", "Video"] {
        assert!(error.contains(detail), "missing {detail}: {error}");
    }
    session.app.press("id:mapping-save").unwrap();
    session.settle();
    assert!(session.handle.read(|c, ui| ui.mapping.editor
        && !ui.mapping.error.is_empty()
        && c.runtime.config.custom_mappings.is_empty()));
    assert!(!session.path().join("config.json").exists());
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-conflict")
    );

    for key in ["escape", "f10"] {
        session.app.press("id:mapping-conflict").unwrap();
        session.wait_until(|c, ui| c.recording() && ui.mapping.capture_slot == 1);
        assert!(session.handle.read(|_, ui| ui.mapping.editor
            && !ui.mapping.leave_open
            && ui.mapping.name == "Duplicate"
            && ui.mapping.selected_output.label == "F9"));
        session.app.press_key(key).unwrap();
        session.wait_until(|c, _| !c.recording());
    }
    assert!(!session.app.screen().matches("id:mapping-conflict").unwrap());
    session.app.press("id:mapping-save").unwrap();
    session.settle();
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    let mapping = &saved.custom_mappings[0];
    assert_eq!(mapping.name, "Duplicate");
    assert_eq!(
        mapping.shortcuts,
        [
            Shortcut::keyboard(Default::default(), 0x76),
            Shortcut::keyboard(Default::default(), 0x79)
        ]
    );
    assert_eq!(
        mapping.output,
        MappingOutput::Keyboard {
            usage: 66,
            modifiers: 0
        }
    );
    assert!(mapping.groups.is_empty());
    assert_eq!(
        saved.functions[&play].shortcuts,
        [Shortcut::keyboard(Default::default(), 0x77)]
    );
    let keys = session
        .app
        .screen()
        .match_texts(&format!("id:mapping-keys-{}", mapping.id))
        .unwrap()
        .join(" ");
    for key in ["F7", "F10", "F9"] {
        assert!(keys.contains(key), "missing {key}: {keys}");
    }
}

#[test]
fn output_recording_accepts_navigation_keys_and_escape_preserves_the_output() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();

    for (key, expected_output) in [
        ("enter", "key/40"),
        ("tab", "key/43"),
        ("space", "key/44"),
        ("shift+tab", "key/43"),
        ("escape", "key/43"),
    ] {
        session.app.press("id:mapping-record-output").unwrap();
        session.wait_until(|controller, _| controller.recording());
        assert!(session.handle.read(|controller, _| controller.recording()));
        session.app.press_key(key).unwrap();
        session.wait_until(|controller, _| !controller.recording());
        assert_eq!(
            session
                .handle
                .read(|_, ui| ui.mapping.selected_output.value),
            expected_output
        );
    }
}

#[test]
fn records_input_selects_a_filtered_output_and_saves_through_controls() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session
        .app
        .type_text("id:mapping-name", "Recorded mapping 中文")
        .unwrap();

    session.app.press("id:mapping-add-input").unwrap();
    session.wait_until(|controller, _| controller.recording());
    assert!(session.handle.read(|controller, _| controller.recording()));
    session.app.press_key("f8").unwrap();
    session.wait_until(|controller, _| !controller.recording());
    let input_chip = session
        .app
        .screen()
        .match_texts("id:mapping-input-0")
        .unwrap()
        .join("");
    assert!(input_chip.contains("F8"));

    session.app.press("id:mapping-output-choice").unwrap();
    session
        .app
        .type_text("id:mapping-output-search", "F9")
        .unwrap();
    session.app.press_key("enter").unwrap();
    session.settle();
    let output_preview = session
        .app
        .screen()
        .match_texts("id:mapping-output-preview")
        .unwrap()
        .join(" ");
    assert!(output_preview.contains("F9"));

    session.app.clear_commands();
    session.app.press("id:mapping-save").unwrap();
    session.settle();

    assert!(session.app.screen().matches("id:mapping-create").unwrap());
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-create")
    );
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(saved.custom_mappings.len(), 1);
    assert_eq!(saved.custom_mappings[0].name, "Recorded mapping 中文");
    assert_eq!(
        saved.custom_mappings[0].shortcuts,
        vec![Shortcut::keyboard(Default::default(), 0x77)]
    );
    assert_eq!(
        saved.custom_mappings[0].output,
        MappingOutput::Keyboard {
            usage: 0x42,
            modifiers: 0,
        }
    );
}

#[test]
fn save_shortcut_applies_the_description_only_while_editing() {
    let mut session = open();
    let save = if cfg!(target_os = "macos") {
        "cmd+s"
    } else {
        "ctrl+s"
    };
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    for (button, key) in [
        ("id:mapping-add-input", "f7"),
        ("id:mapping-record-output", "f8"),
    ] {
        session.app.press(button).unwrap();
        session.wait_until(|c, _| c.recording());
        session.app.press_key(key).unwrap();
        session.wait_until(|c, _| !c.recording());
    }
    session.app.type_text("id:mapping-name", "Replay").unwrap();
    session.app.press("id:mapping-cancel").unwrap();
    session.app.press_key(save).unwrap();
    session.settle();
    assert!(
        session
            .app
            .screen()
            .matches("id:mapping-leave-dialog")
            .unwrap()
    );
    session.app.press_key("escape").unwrap();
    session.app.press_key(save).unwrap();
    session.settle();
    assert!(session.app.screen().matches("id:mapping-create").unwrap());
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(saved.custom_mappings[0].name, "Replay");
}

#[test]
fn mapping_input_and_output_cancel_rects_follow_scroll_while_left_click_output_still_records() {
    let mut session = open_sized(900.0, 500.0);
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session
        .app
        .set_viewport(Size::new(px(900.0), px(295.0)))
        .unwrap();
    session
        .app
        .type_text("id:mapping-name", "Scroll test")
        .unwrap();

    // Seed an existing input and output so cancellation proves the draft stays intact.
    session.app.press("id:mapping-add-input").unwrap();
    session.wait_until(|controller, _| controller.recording());
    session.app.press_key("f8").unwrap();
    session.wait_until(|controller, _| !controller.recording());

    session.app.press("id:mapping-record-output").unwrap();
    session.wait_until(|controller, _| controller.recording());
    session.app.press_key("f8").unwrap();
    session.wait_until(|controller, _| !controller.recording());
    let saved_inputs = session
        .handle
        .read(|c, _| c.mapping_draft.as_ref().unwrap().mapping.shortcuts.clone());
    let saved_output = session.handle.read(|_, ui| ui.mapping.selected_output);

    let cancel_after_scroll = |session: &mut TestSession, start: &str, cancel: &str, delta: f32| {
        session.app.press(start).unwrap();
        session.wait_until(|c, _| c.recording() && c.runtime.capture_cancel_rect().is_some());
        let old = session.hook_center(cancel);
        let before = session
            .handle
            .read(|c, _| c.runtime.capture_cancel_rect())
            .unwrap();
        assert!(before.contains(old.0, old.1));
        session.app.scroll("id:mapping-editor", px(delta)).unwrap();
        let current = session.hook_center(cancel);
        let after = session
            .handle
            .read(|c, _| c.runtime.capture_cancel_rect())
            .unwrap();
        assert!(current.1 < old.1);
        assert!(after.contains(current.0, current.1));
        assert!(!after.contains(old.0, old.1));

        session.click_at_hook_point(current);
        assert!(!session.handle.read(|c, _| c.recording()));
        assert_eq!(
            session.handle.read(|c, _| c.runtime.capture_cancel_rect()),
            None
        );
        assert_eq!(
            session
                .handle
                .read(|c, _| c.mapping_draft.as_ref().unwrap().mapping.shortcuts.clone()),
            saved_inputs
        );
        assert_eq!(
            session.handle.read(|_, ui| ui.mapping.selected_output),
            saved_output
        );
        old
    };

    session.app.scroll("id:mapping-editor", px(65.0)).unwrap();
    cancel_after_scroll(
        &mut session,
        "id:mapping-add-input",
        "id:mapping-cancel-capture",
        35.0,
    );
    session.app.scroll("id:mapping-editor", px(-55.0)).unwrap();
    let output_old_point = cancel_after_scroll(
        &mut session,
        "id:mapping-record-output",
        "id:mapping-cancel-output",
        40.0,
    );

    session.app.press("id:mapping-record-output").unwrap();
    session.wait_until(|c, _| {
        c.runtime
            .capture()
            .is_some_and(|cap| cap.phase == CapturePhase::Recording)
            && c.runtime.capture_cancel_rect().is_some()
    });
    session.click_at_hook_point(output_old_point);
    assert!(!session.handle.read(|c, _| c.recording()));
    assert_eq!(
        session
            .handle
            .read(|_, ui| ui.mapping.selected_output.value),
        "mouse/0"
    );
}

#[test]
fn returning_from_existing_mapping_editor_restores_focus_and_preserves_tooltip() {
    let mut config = Config::default();
    config.options.language = Language::from_name("en").unwrap();
    config.wizard.dismissed = true;
    config.custom_mappings.push(CustomMapping {
        id: 1,
        name: "Speed".into(),
        enabled: true,
        shortcuts: vec![Shortcut::keyboard(Default::default(), 0x77)],
        output: MappingOutput::Keyboard {
            usage: 5,
            modifiers: 0,
        },
        groups: Default::default(),
    });

    let mut session = open_with_config(900.0, 500.0, config, None);
    session.settle();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();

    // 1. Esc from existing mapping editor restores focus to `mapping-edit-1`, so Enter reopens it.
    session.app.press("id:mapping-edit-1").unwrap();
    assert!(session.handle.read(|_, ui| ui.mapping.editor));

    session.app.clear_commands();
    session.app.press_key("escape").unwrap();
    session.settle();
    assert!(!session.handle.read(|_, ui| ui.mapping.editor));
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-edit-1")
    );

    session.app.press_key("enter").unwrap();
    assert!(session.handle.read(|_, ui| ui.mapping.editor));
    assert_eq!(session.handle.read(|_, ui| ui.mapping.name), "Speed");

    // 2. Back button also restores focus to `mapping-edit-1`.
    session.app.clear_commands();
    session.app.press("id:mapping-back").unwrap();
    session.settle();
    assert!(!session.handle.read(|_, ui| ui.mapping.editor));
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-edit-1")
    );

    // 3. Saving an edited existing mapping restores focus to `mapping-edit-1` and tooltip works.
    session.app.press_key("enter").unwrap();
    session.app.clear("id:mapping-name").unwrap();
    session
        .app
        .type_text("id:mapping-name", "Speed 2x")
        .unwrap();
    session.app.clear_commands();
    session.app.press("id:mapping-save").unwrap();
    session.settle();
    assert!(!session.handle.read(|_, ui| ui.mapping.editor));
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-edit-1")
    );

    session.app.hover("id:mapping-edit-1").unwrap();
    session.app.wait(Duration::from_millis(600)).unwrap();
    assert!(session.app.screen().shows("Edit Speed 2x"));

    // 4. Returning from a new mapping restores focus to `mapping-create`.
    session.app.press("id:mapping-create").unwrap();
    session.app.clear_commands();
    session.app.press_key("escape").unwrap();
    session.settle();
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "mapping-create")
    );
}

fn bounds_overlap(a: Bounds<Points>, b: Bounds<Points>) -> bool {
    let overlap = a.intersect(&b);
    overlap.size.width > Points::ZERO && overlap.size.height > Points::ZERO
}

fn assert_output_controls_do_not_overlap(
    session: &TestSession,
    control_id: &str,
    expect_modifiers: bool,
) {
    let left_col = session
        .app
        .screen()
        .layout("id:mapping-input-column")
        .unwrap()
        .expect("left column must be laid out")
        .bounds;
    let right_col = session
        .app
        .screen()
        .layout("id:mapping-output-column")
        .unwrap()
        .expect("right column must be laid out")
        .bounds;
    let control = session
        .app
        .screen()
        .layout(&format!("id:{control_id}"))
        .unwrap()
        .expect("output control must be laid out")
        .bounds;

    assert!(
        !bounds_overlap(control, left_col),
        "control `{control_id}` {control:?} overlapped left column {left_col:?}"
    );
    assert!(
        control.origin.x >= right_col.origin.x - Points(1.0)
            && control.origin.x + control.size.width
                <= right_col.origin.x + right_col.size.width + Points(1.0),
        "control `{control_id}` {control:?} escaped right column {right_col:?}"
    );

    // Every rendered text child inside the output control must fit within its button bounds
    // and never spill into the left column or modifier checkboxes.
    for node in session.app.screen().layout_nodes() {
        if !node.hidden
            && node.bounds.origin.y >= control.origin.y - Points(1.0)
            && node.bounds.origin.y + node.bounds.size.height
                <= control.origin.y + control.size.height + Points(1.0)
            && node.bounds.origin.x >= right_col.origin.x - Points(1.0)
            && node.bounds.origin.x < control.origin.x + control.size.width
            && node.test_id.is_none()
        {
            assert!(
                !bounds_overlap(node.bounds, left_col),
                "child inside `{control_id}` {:?} overlapped left column {left_col:?}",
                node.bounds
            );
        }
    }

    if expect_modifiers {
        for idx in 0..4 {
            let mod_bounds = session
                .app
                .screen()
                .layout(&format!("id:output-modifier-{idx}"))
                .unwrap()
                .expect("modifier checkbox must be laid out")
                .bounds;
            assert!(
                !bounds_overlap(control, mod_bounds),
                "control `{control_id}` {control:?} overlapped modifier {idx} {mod_bounds:?}"
            );
            assert!(
                !bounds_overlap(mod_bounds, left_col),
                "modifier {idx} {mod_bounds:?} overlapped left column {left_col:?}"
            );
        }
    } else {
        for idx in 0..4 {
            assert!(
                !session
                    .app
                    .screen()
                    .matches(&format!("id:output-modifier-{idx}"))
                    .unwrap()
            );
        }
    }
}

#[test]
fn compact_and_wide_mapping_output_controls_avoid_overlap_and_remain_tab_reachable() {
    for language in ["en", "zh-CN"] {
        for (width, height) in [(900.0, 500.0), (1280.0, 650.0)] {
            for collapsed in [false, true] {
                let mut config = Config::default();
                config.options.language = Language::from_name(language).unwrap();
                config.options.sidebar_collapsed = collapsed;
                config.wizard.dismissed = true;

                let mut session = open_with_config(width, height, config, None);
                let focus = FocusObserver::install(&mut session.app);
                session.settle();
                session.app.press("id:0-1").unwrap();
                session.settle();
                session.app.press("id:custom-mappings").unwrap();
                session.app.press("id:mapping-create").unwrap();

                assert_output_controls_do_not_overlap(&session, "mapping-record-output", true);
                assert_output_controls_do_not_overlap(&session, "mapping-output-choice", true);
                focus.tab_to(&mut session.app, "mapping-record-output", 24);
                for idx in 0..4 {
                    focus.tab_to(&mut session.app, &format!("output-modifier-{idx}"), 16);
                }
                focus.tab_to(&mut session.app, "mapping-cancel", 24);

                session.app.press("id:mapping-record-output").unwrap();
                session.wait_until(|c, _| c.recording());
                assert_output_controls_do_not_overlap(&session, "mapping-cancel-output", true);
                session.app.press("id:mapping-cancel-output").unwrap();
                session.wait_until(|c, _| !c.recording());

                assert_output_controls_do_not_overlap(&session, "mapping-output-choice", true);
                for idx in 0..4 {
                    focus.tab_to(&mut session.app, &format!("output-modifier-{idx}"), 24);
                }

                session.handle.update(true, |controller, ui| {
                    controller
                        .mapping_command(ui, "select-output", "mouse/0")
                        .unwrap();
                });
                session.app.run_for(Duration::ZERO).unwrap();
                assert_output_controls_do_not_overlap(&session, "mapping-output-choice", false);
                assert_output_controls_do_not_overlap(&session, "mapping-record-output", false);
            }
        }
    }
}

#[test]
fn manual_output_search_matches_key_category_and_combined_category_key_in_both_locales() {
    for (language, keyboard_cat, mouse_cat, combined_f9) in [
        ("en", "Keyboard", "Mouse", "Keyboard F9"),
        ("zh-CN", "键盘", "鼠标", "键盘 F9"),
    ] {
        let mut config = Config::default();
        config.options.language = Language::from_name(language).unwrap();
        config.wizard.dismissed = true;

        let mut session = open_with_config(900.0, 500.0, config, None);
        session.settle();
        session.app.press("id:0-1").unwrap();
        session.settle();
        session.app.press("id:custom-mappings").unwrap();
        session.app.press("id:mapping-create").unwrap();

        let mut selected_values = Vec::new();
        for query in ["F9", combined_f9] {
            // Reset output to a different key first so each query genuinely changes selection.
            session.handle.update(true, |controller, ui| {
                controller
                    .mapping_command(ui, "select-output", "key/4")
                    .unwrap();
            });
            session.app.run_for(Duration::ZERO).unwrap();

            session.app.press("id:mapping-output-choice").unwrap();
            assert_eq!(
                session
                    .app
                    .screen()
                    .input_text("id:mapping-output-search")
                    .unwrap()
                    .unwrap_or(""),
                "",
                "search box must start empty on each open ({language}: {query})"
            );
            session
                .app
                .type_text("id:mapping-output-search", query)
                .unwrap();
            session.app.press("role:option[F9]").unwrap();
            session.settle();

            let chosen = session.handle.read(|_, ui| ui.mapping.selected_output);
            assert_eq!(chosen.label, "F9");
            assert_eq!(chosen.value, "key/66");
            selected_values.push(chosen.value);
        }
        assert_eq!(selected_values, vec!["key/66", "key/66"]);

        // Searching category alone finds keyboard items (excluding mouse items); searching mouse
        // category finds mouse items.
        let first_keyboard_label = session.handle.read(|_, ui| {
            ui.mapping
                .output_options
                .iter()
                .find(|opt| !opt.is_mouse())
                .expect("keyboard option must exist")
                .label
                .clone()
        });
        let mouse_left_label = session.handle.read(|_, ui| {
            ui.mapping
                .output_options
                .iter()
                .find(|opt| opt.value == "mouse/0")
                .expect("mouse/0 option must exist")
                .label
                .clone()
        });
        session.app.press("id:mapping-output-choice").unwrap();
        session
            .app
            .type_text("id:mapping-output-search", keyboard_cat)
            .unwrap();
        assert!(
            session
                .app
                .screen()
                .matches(&format!("role:option[{first_keyboard_label}]"))
                .unwrap()
        );
        assert!(
            !session
                .app
                .screen()
                .matches(&format!("role:option[{mouse_left_label}]"))
                .unwrap()
        );
        session.app.press_key("escape").unwrap();

        session.app.press("id:mapping-output-choice").unwrap();
        session
            .app
            .type_text("id:mapping-output-search", mouse_cat)
            .unwrap();
        session
            .app
            .press(&format!("role:option[{mouse_left_label}]"))
            .unwrap();
        session.settle();
        assert_eq!(
            session
                .handle
                .read(|_, ui| ui.mapping.selected_output.value),
            "mouse/0"
        );

        // Unmatched query shows the empty state.
        let empty_msg = session
            .handle
            .read(|c, _| c.tr("mappings.no_output_matches"));
        session.app.press("id:mapping-output-choice").unwrap();
        session
            .app
            .type_text("id:mapping-output-search", "no-such-output-zzz")
            .unwrap();
        assert!(session.app.screen().shows(&empty_msg));
        session.app.press_key("escape").unwrap();
    }
}

#[test]
fn back_cancels_a_mapping_capture_before_the_worker_reports_it_started() {
    let mut session = open();
    session.handle.update(true, |c, ui| {
        c.mapping_command(ui, "create", "").unwrap();
        c.mapping_command(ui, "capture-input", "0").unwrap();
        assert!(c.runtime.capture_may_be_active() && !c.recording());
        c.mapping_command(ui, "back", "").unwrap();
    });
    session.settle();
    assert!(session.handle.read(|c, ui| !ui.mapping.editor
        && !ui.mapping.leave_open
        && !c.runtime.capture_may_be_active()));
}

#[test]
fn back_confirms_a_completed_output_capture_before_the_next_ui_sync() {
    let mut session = open();
    session.handle.update(true, |c, ui| {
        c.mapping_command(ui, "create", "").unwrap();
        c.mapping_command(ui, "capture-output", "").unwrap();
    });
    session.wait_until(|c, _| {
        c.runtime
            .capture()
            .is_some_and(|cap| cap.phase == CapturePhase::Recording)
    });
    session.handle.update(true, |c, ui| {
        c.runtime.headless_press_key(0x78).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while c.runtime.busy() {
            c.runtime.poll();
            assert!(Instant::now() < deadline, "capture did not finish");
            std::thread::yield_now();
        }
        assert!(c.runtime.custom_capture_result.is_some());
        assert!(ui.mapping.selected_output.value.is_empty());
        c.mapping_command(ui, "back", "").unwrap();
    });
    assert!(session.handle.read(|c, ui| ui.mapping.editor
        && ui.mapping.leave_open
        && c.mapping_draft.is_some()
        && ui.mapping.selected_output.value == "key/66"));
}
