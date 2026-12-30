use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};

use crate::presenter::action::Action;
use nsh_core::{AccessibilityRole, LiveRegion, NodeId};
use nsh_engine::Os;

use super::support::{
    FocusTracker, TestSession, attach_focus_tracker, focused_node, open, open_with_os,
};
use crate::ui::context::UiCommand;

fn attach_observer(session: &mut TestSession) -> Arc<Mutex<FocusTracker>> {
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();
    attach_focus_tracker(session)
}

fn node_id_by_test_id(session: &TestSession, test_id: &str) -> Option<NodeId> {
    session
        .app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|node| !node.hidden && node.test_id.as_deref() == Some(test_id))
        .map(|node| node.id)
}

fn test_id_of_node(session: &TestSession, id: NodeId) -> Option<String> {
    session
        .app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|node| node.id == id)
        .and_then(|node| node.test_id.map(|tid| tid.to_string()))
}

fn assert_in_viewport(session: &TestSession, id: NodeId, width: f32, height: f32, context: &str) {
    let selector = format!("view:{id}");
    let layout = session
        .app
        .screen()
        .layout(&selector)
        .unwrap()
        .unwrap_or_else(|| panic!("focused node {id} missing layout ({context})"));
    assert!(
        !layout.hidden,
        "focused node {id} is hidden ({context}): {layout:?}"
    );
    assert!(
        !layout.clipped,
        "focused node {id} remained clipped inside scroll region ({context}): {layout:?}"
    );
    assert!(
        layout.bounds.origin.x.0 >= -1.0
            && layout.bounds.origin.y.0 >= -1.0
            && (layout.bounds.origin.x.0 + layout.bounds.size.width.0) <= width + 1.0
            && (layout.bounds.origin.y.0 + layout.bounds.size.height.0) <= height + 1.0,
        "focused node {id} outside {width}x{height} viewport ({context}): {:?}",
        layout.bounds
    );
}

#[test]
fn sidebar_destinations_are_named_and_keyboard_operable_in_both_states() {
    for os in [Os::Windows, Os::MacOs] {
        for collapsed in [false, true] {
            let mut session = open_with_os(os);
            let tracker = attach_observer(&mut session);
            session.handle.update(true, move |controller, _| {
                controller.runtime.config.options.sidebar_collapsed = collapsed;
            });
            session.handle.with(move |ctx| {
                ctx.sidebar_collapsed.set(collapsed);
            });
            session.app.settle();

            let collapse_id = session
                .app
                .screen()
                .press_target("id:collapse")
                .unwrap()
                .expect("collapse button must exist");
            session.app.press_key("tab").unwrap();
            assert_eq!(focused_node(&session, &tracker), Some(collapse_id));

            let collapse_a11y = session
                .app
                .screen()
                .accessibility(Some("id:collapse"))
                .unwrap()
                .unwrap();
            assert_eq!(collapse_a11y.role, Some(AccessibilityRole::Button));
            assert!(!collapse_a11y.name.is_empty());

            session.app.press_key("space").unwrap();
            session.settle();
            assert_eq!(
                session.handle.read(|controller, _| controller
                    .runtime
                    .config
                    .options
                    .sidebar_collapsed),
                !collapsed
            );
            assert_eq!(focused_node(&session, &tracker), Some(collapse_id));
            session.app.press_key("enter").unwrap();
            session.settle();
            assert_eq!(
                session.handle.read(|controller, _| controller
                    .runtime
                    .config
                    .options
                    .sidebar_collapsed),
                collapsed
            );
            assert_eq!(focused_node(&session, &tracker), Some(collapse_id));

            for (selector, page) in [
                ("id:0-0", 0i32),
                ("id:0-1", 1),
                ("id:0-2", 4),
                ("id:0-3", 2),
            ] {
                session.app.press_key("tab").unwrap();
                let target_id = session
                    .app
                    .screen()
                    .press_target(selector)
                    .unwrap()
                    .unwrap();
                assert_eq!(focused_node(&session, &tracker), Some(target_id));
                let node_a11y = session
                    .app
                    .screen()
                    .accessibility(Some(selector))
                    .unwrap()
                    .unwrap();
                assert_eq!(node_a11y.role, Some(AccessibilityRole::Button));
                assert!(!node_a11y.name.is_empty());

                session.app.press_key("enter").unwrap();
                session.app.settle();
                assert_eq!(session.handle.read(|_, ui| ui.page), page);
            }

            session.app.press_key("tab").unwrap();
            let settings_id = session
                .app
                .screen()
                .press_target("id:nav-3")
                .unwrap()
                .unwrap();
            assert_eq!(focused_node(&session, &tracker), Some(settings_id));
            let settings_a11y = session
                .app
                .screen()
                .accessibility(Some("id:nav-3"))
                .unwrap()
                .unwrap();
            assert_eq!(settings_a11y.role, Some(AccessibilityRole::Button));
            assert!(!settings_a11y.name.is_empty());

            session.app.press_key("space").unwrap();
            session.app.settle();
            assert_eq!(session.handle.read(|_, ui| ui.page), 3);
        }
    }
}

#[test]
fn tab_and_reverse_tab_reveal_controls_in_compact_scroll_regions() {
    let mut session = open();
    let tracker = attach_observer(&mut session);

    for language in ["en", "zh-CN"] {
        for page in [1usize, 3] {
            session
                .handle
                .dispatch(UiCommand::App(Action::Language, language.to_owned()));
            session
                .handle
                .dispatch(UiCommand::App(Action::Navigate, page.to_string()));
            session.app.settle();

            let mut visited = Vec::new();
            for key in ["tab", "shift+tab"] {
                for step in 0..45 {
                    session.app.press_key(key).unwrap();
                    let id = focused_node(&session, &tracker).unwrap_or_else(|| {
                        panic!(
                            "expected focused control on {language} page {page} {key} step {step}"
                        )
                    });
                    let selector = format!("view:{id}");
                    let node = session
                        .app
                        .screen()
                        .accessibility(Some(&selector))
                        .unwrap()
                        .unwrap_or_else(|| {
                            panic!("focused node {id} missing from accessibility tree")
                        });
                    if matches!(
                        node.role,
                        Some(
                            AccessibilityRole::Button
                                | AccessibilityRole::Link
                                | AccessibilityRole::Checkbox
                                | AccessibilityRole::Switch
                                | AccessibilityRole::Textbox
                                | AccessibilityRole::Combobox
                        )
                    ) {
                        assert_in_viewport(
                            &session,
                            id,
                            900.0,
                            620.0,
                            &format!("{language} page {page} {key} step {step} ({})", node.name),
                        );
                        visited.push(node.name);
                    }
                }
            }

            if page == 3 {
                let expected = session.handle.read(|controller, _| {
                    [
                        "settings.repository",
                        "settings.homepage",
                        "settings.license",
                        "settings.third.party.notices",
                        "settings.app.folder",
                        "logs.folder",
                        "settings.wizard",
                        "settings.star",
                    ]
                    .into_iter()
                    .map(|k| controller.tr(k))
                    .collect::<Vec<_>>()
                });
                for label in expected {
                    assert!(
                        visited.iter().any(|name| name == &label),
                        "{language} settings Tab order missed {label:?}; visited: {visited:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn mapping_editor_reveals_manual_controls_and_keeps_escape_available_as_output() {
    let mut session = open();
    let tracker = attach_observer(&mut session);
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session.app.press("id:entry-mode-1").unwrap();

    let output_combobox = session
        .app
        .screen()
        .press_target("id:mapping-output-choice >> role:combobox")
        .unwrap()
        .expect("manual output combobox trigger must exist");
    let mut saw_output_combobox = false;

    for key in ["tab", "shift+tab"] {
        for step in 0..25 {
            session.app.press_key(key).unwrap();
            let id = focused_node(&session, &tracker)
                .unwrap_or_else(|| panic!("expected focus on mapping editor {key} step {step}"));
            if id == output_combobox {
                saw_output_combobox = true;
            }
            let selector = format!("view:{id}");
            let node = session
                .app
                .screen()
                .accessibility(Some(&selector))
                .unwrap()
                .unwrap();
            if matches!(
                node.role,
                Some(
                    AccessibilityRole::Button
                        | AccessibilityRole::Checkbox
                        | AccessibilityRole::Textbox
                        | AccessibilityRole::Combobox
                )
            ) {
                assert_in_viewport(
                    &session,
                    id,
                    900.0,
                    620.0,
                    &format!("mapping editor {key} step {step} ({})", node.name),
                );
            }
        }
    }
    assert!(saw_output_combobox);

    let esc_label = session.handle.read(|_, ui| {
        ui.mapping
            .output_options
            .iter()
            .find(|item| item.value == "key/41")
            .expect("Escape key/41 must be selectable as a mapping output")
            .label
            .clone()
    });
    session.app.press("id:mapping-output-choice").unwrap();
    session
        .app
        .type_text("id:mapping-output-search", &esc_label)
        .unwrap();
    session
        .app
        .press(&format!("role:option[{esc_label}]"))
        .unwrap();
    session.settle();
    assert_eq!(
        session
            .handle
            .read(|_, ui| ui.mapping.selected_output.value),
        "key/41"
    );
}

#[test]
fn errors_headings_and_live_regions_publish_content_and_urgency() {
    let mut session = open();
    let tracker = attach_observer(&mut session);

    let page_heading = session
        .app
        .screen()
        .accessibility(Some("id:page-heading-row >> role:header >> nth=0"))
        .unwrap()
        .expect("page H1 header must be exposed");
    assert_eq!(page_heading.role, Some(AccessibilityRole::Header));
    assert_eq!(page_heading.level, Some(1));
    assert_eq!(
        page_heading.name,
        session
            .handle
            .read(|controller, _| controller.tr("nav.overview"))
    );

    let card_heading = session
        .app
        .screen()
        .accessibility(Some("id:status-card >> role:header >> nth=0"))
        .unwrap()
        .expect("status card H2 header must be exposed");
    assert_eq!(card_heading.role, Some(AccessibilityRole::Header));
    assert_eq!(card_heading.level, Some(2));
    assert!(!card_heading.name.is_empty());

    session.handle.with(|ctx| {
        ctx.toasts.info("Connected to Workstation");
    });
    session.app.wait_for("id:toast-host").unwrap();
    let toast_status = session
        .app
        .screen()
        .accessibility(Some("id:toast-host >> role:status"))
        .unwrap()
        .expect("polite toast status region must be exposed");
    assert_eq!(toast_status.role, Some(AccessibilityRole::Status));
    assert_eq!(toast_status.name, "Connected to Workstation");
    assert_eq!(
        toast_status.value.as_deref(),
        Some("Connected to Workstation")
    );

    session.app.press("id:0-2").unwrap();
    session.settle();
    session.app.press("id:group-create").unwrap();
    session.app.clear("id:group-name").unwrap();
    session.app.submit("id:group-name").unwrap();
    session.app.wait_for("id:group-form-error").unwrap();

    let alert_id =
        node_id_by_test_id(&session, "group-form-error").expect("group-form-error must mount");
    let alert_a11y = session
        .app
        .screen()
        .accessibility(Some("id:group-form-error"))
        .unwrap()
        .expect("assertive error alert must be exposed");
    assert_eq!(alert_a11y.role, Some(AccessibilityRole::Alert));
    assert!(!alert_a11y.name.is_empty());

    let (has_polite, alert_live) = {
        let state = tracker.lock().unwrap_or_else(|e| e.into_inner());
        (
            state
                .live_regions
                .values()
                .any(|region| *region == LiveRegion::Polite),
            state.live_regions.get(&alert_id).copied(),
        )
    };
    assert!(has_polite);
    assert_eq!(alert_live, Some(LiveRegion::Assertive));
}

#[test]
fn discard_dialog_has_a_name_traps_focus_and_returns_to_the_trigger() {
    let mut session = open();
    let tracker = attach_observer(&mut session);
    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();

    let name_input_id =
        node_id_by_test_id(&session, "mapping-name").expect("mapping-name input must exist");
    session.app.type_text("id:mapping-name", "Unsaved").unwrap();
    assert_eq!(focused_node(&session, &tracker), Some(name_input_id));

    session.app.press_key("escape").unwrap();
    session.app.wait_for("id:mapping-leave-dialog").unwrap();

    let dialog_a11y = session
        .app
        .screen()
        .accessibility(Some("role:dialog"))
        .unwrap()
        .expect("leave confirmation modal must expose role:dialog");
    assert_eq!(dialog_a11y.role, Some(AccessibilityRole::Dialog));
    assert_eq!(
        dialog_a11y.name,
        session
            .handle
            .read(|controller, _| controller.tr("mappings.save_changes"))
    );

    let allowed = ["dialog-cancel", "dialog-discard", "dialog-save"];
    let mut seen_buttons = HashSet::new();
    for key in ["tab", "shift+tab"] {
        for _ in 0..6 {
            session.app.press_key(key).unwrap();
            let id = focused_node(&session, &tracker)
                .expect("Tab inside modal dialog must land on a dialog action button");
            let tid = test_id_of_node(&session, id).unwrap_or_default();
            assert!(
                allowed.contains(&tid.as_str()),
                "focus escaped modal dialog action buttons onto {tid:?} (node {id})"
            );
            seen_buttons.insert(tid);
        }
    }
    assert_eq!(seen_buttons.len(), 3);

    session.app.press_key("escape").unwrap();
    session.settle();

    assert!(
        !session
            .app
            .screen()
            .matches("id:mapping-leave-dialog")
            .unwrap()
    );
    assert_eq!(focused_node(&session, &tracker), Some(name_input_id));
}
