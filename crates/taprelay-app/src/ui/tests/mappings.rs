use std::time::{Duration, Instant};

use crate::{
    config::{Config, Language},
    runtime::CapturePhase,
};
use nsh_core::{Command, NodeId};
use taprelay_core::{
    function::{FunctionId, Shortcut},
    input::{InputCode, InputEvent, MouseButton},
    mapping::{CustomMapping, MappingOutput},
};

use super::support::{TestSession, open, open_with_config};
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
        node_id_by_test_id(&session, "mapping-name")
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
fn searchable_output_choice_hides_mouse_modifiers_and_restores_keyboard_modifiers() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session.app.press("id:entry-mode-1").unwrap();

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

        if option.is_mouse {
            for mode in ["id:entry-mode-0", "id:entry-mode-1"] {
                session.app.press(mode).unwrap();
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
                assert!(!preview.contains("Ctrl"));
            }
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
                preview.contains("Ctrl"),
                "expected Ctrl modifier preserved in preview, got {preview:?}"
            );
        }
    }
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

    session.app.press("id:entry-mode-1").unwrap();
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
fn mapping_conflict_identifies_existing_function_without_saving() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session
        .app
        .type_text("id:mapping-name", "Duplicate")
        .unwrap();

    let shortcut = Shortcut::keyboard(Default::default(), 0x77);
    session.handle.update(true, move |controller, ui| {
        controller
            .runtime
            .config
            .functions
            .get_mut(&FunctionId::MediaPlayPause)
            .unwrap()
            .shortcuts
            .push(shortcut.clone());
        controller
            .mapping_draft
            .as_mut()
            .unwrap()
            .mapping
            .shortcuts
            .push(shortcut);
        controller
            .mapping_command(ui, "select-output", "key/5")
            .unwrap();
    });
    session.settle();

    session.app.press("id:mapping-save").unwrap();
    session.settle();

    let (editor_open, conflict_target, has_error, mappings_empty) =
        session.handle.read(|controller, ui| {
            (
                ui.mapping.editor,
                ui.mapping.conflict_target.clone(),
                !ui.mapping.error.is_empty(),
                controller.runtime.config.custom_mappings.is_empty(),
            )
        });
    assert!(editor_open);
    assert_eq!(conflict_target, "function/media.play-pause");
    assert!(session.app.screen().matches("id:mapping-conflict").unwrap());
    assert!(mappings_empty);
    assert!(!session.path().join("config.json").exists());
    assert!(has_error);
}

#[test]
fn output_recording_accepts_tab_and_escape_cancels_without_changing_output() {
    let mut session = open();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();

    for (key, expected_output) in [
        ("tab", "key/43"),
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

    session.app.press("id:entry-mode-1").unwrap();
    session.app.press("id:mapping-output-choice").unwrap();
    session
        .app
        .type_text("id:mapping-output-search", "F9")
        .unwrap();
    session.app.press_key("enter").unwrap();
    session.settle();
    let choice_text = session
        .app
        .screen()
        .match_texts("id:mapping-output-choice")
        .unwrap()
        .join(" ");
    assert!(choice_text.contains("F9"));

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
