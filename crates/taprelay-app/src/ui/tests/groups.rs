use std::{path::PathBuf, time::Duration};

use crate::{config::Config, presenter::controller::Shell};
use nsh_core::{Checked, Command, NodeId};
use taprelay_core::{
    foreground_app::ForegroundAppGroup,
    function::{FunctionId, Shortcut},
    mapping::{CustomMapping, MappingOutput},
};

use super::support::{TestSession, attach_focus_tracker, focused_node, open, open_with_config};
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

fn check_used_group_delete(mapping: bool) {
    let mut config = Config::default();
    config.foreground_app_rules.groups.insert(
        "work".into(),
        ForegroundAppGroup {
            name: "Work".into(),
            foreground_apps: vec![r"C:\Apps\editor.exe".into()],
        },
    );
    if mapping {
        config.custom_mappings.push(CustomMapping {
            id: 1,
            name: "Speed".into(),
            enabled: false,
            shortcuts: vec![Shortcut::keyboard(Default::default(), 0x77)],
            output: MappingOutput::Keyboard {
                usage: 5,
                modifiers: 0,
            },
            groups: ["work".to_owned()].into_iter().collect(),
        });
    } else {
        config.foreground_app_rules.assignments.insert(
            FunctionId::MediaPlayPause,
            ["work".to_owned()].into_iter().collect(),
        );
    }

    let mut session = open_with_config(900.0, 500.0, config, None);
    session.settle();
    session.app.press("id:0-2").unwrap();
    session.settle();
    if mapping {
        let usage = session
            .app
            .screen()
            .match_texts("id:group-bindings-work")
            .unwrap()
            .join(" ");
        assert!(usage.contains("Speed") && usage.contains("F8"));
        assert!(usage.contains(&session.handle.with(|ctx| ctx.tr("groups.disabled"))));
    }
    session.app.press("id:group-delete-work").unwrap();

    let (confirming_delete, warning) = session.handle.read(|_, ui| {
        (
            ui.groups.confirming_delete,
            ui.groups.deletion_warning.clone(),
        )
    });
    assert!(confirming_delete);
    let all_apps = session.handle.with(|ctx| ctx.tr("common.all_apps"));
    assert!(warning.contains(&all_apps));
    assert!(
        session
            .app
            .screen()
            .match_texts("id:group-delete-effects")
            .unwrap()
            .join(" ")
            .contains(&all_apps)
    );
    assert!(
        session
            .app
            .screen()
            .matches("id:group-delete-dialog")
            .unwrap()
    );
    if mapping {
        assert!(
            warning.contains("Speed"),
            "expected mapping name in warning, got {warning:?}"
        );
    }

    session
        .app
        .press("id:group-delete-dialog >> id:dialog-cancel")
        .unwrap();
    assert!(session.handle.read(|controller, _| {
        controller
            .runtime
            .config
            .foreground_app_rules
            .groups
            .contains_key("work")
    }));

    session.app.press("id:group-delete-work").unwrap();
    session.app.press("id:dialog-delete").unwrap();
    session.settle();

    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert!(saved.foreground_app_rules.groups.is_empty());
    assert!(saved.foreground_app_rules.assignments.is_empty());
    if mapping {
        assert!(saved.custom_mappings[0].groups.is_empty());
    }
}

#[test]
fn deleting_a_group_used_by_a_function_requires_confirmation() {
    check_used_group_delete(false);
}

#[test]
fn deleting_a_group_used_by_a_disabled_mapping_requires_confirmation() {
    check_used_group_delete(true);
}

#[test]
fn group_deletion_distinguishes_global_shortcuts_from_those_keeping_a_scope() {
    let mut config = Config::default();
    for name in ["Office", "Games"] {
        config.foreground_app_rules.groups.insert(
            name.to_owned(),
            ForegroundAppGroup {
                name: name.to_owned(),
                foreground_apps: vec![format!(r"C:\Apps\{name}.exe")],
            },
        );
    }
    for (id, key, scopes) in [
        (FunctionId::MediaMute, 0x75, vec!["Office"]),
        (FunctionId::MediaNext, 0x76, vec!["Office", "Games"]),
    ] {
        let binding = config.functions.get_mut(&id).unwrap();
        binding.enabled = true;
        binding.shortcuts = vec![Shortcut::keyboard(Default::default(), key)];
        config
            .foreground_app_rules
            .assignments
            .insert(id, scopes.into_iter().map(String::from).collect());
    }
    let mut session = open_with_config(900., 500., config, None);
    session.settle();
    session.app.press("id:0-2").unwrap();
    session.settle();
    session.app.press("id:group-edit-Office").unwrap();
    session.settle();
    session.app.press("id:group-delete-Office").unwrap();
    let all = session.handle.with(|ctx| ctx.tr("common.all_apps"));
    let changes = session
        .app
        .screen()
        .match_texts("id:group-delete-effects")
        .unwrap()
        .join("\n");
    assert!(
        changes
            .lines()
            .any(|line| line.contains("F6") && line.contains(&all))
    );
    assert!(
        changes
            .lines()
            .any(|line| line.contains("F7") && line.contains("Games") && !line.contains(&all))
    );
    session.app.press("id:dialog-delete").unwrap();
    session.settle();
    let scopes = Config::load(&session.path().join("config.json"))
        .unwrap()
        .foreground_app_rules
        .assignments;
    assert!(!scopes.contains_key(&FunctionId::MediaMute));
    assert_eq!(
        scopes[&FunctionId::MediaNext],
        ["Games".to_owned()].into_iter().collect()
    );
}

#[test]
fn deleting_an_unused_group_keeps_it_on_save_failure_and_allows_retry() {
    let mut session = open();
    session.settle();
    session.app.press("id:0-2").unwrap();
    session.settle();
    session.app.press("id:group-create").unwrap();
    session.app.clear("id:group-name").unwrap();
    session.app.type_text("id:group-name", "Unused").unwrap();
    session.app.submit("id:group-name").unwrap();
    session.settle();

    let id = session.handle.read(|_, ui| ui.groups.groups[0].id.clone());
    let delete_selector = format!("id:group-delete-{id}");
    let rules = session
        .handle
        .read(|controller, _| controller.runtime.config.foreground_app_rules.clone());
    let config_path = session.path().join("config.json");
    let bad_path = session.path().to_path_buf();

    session.handle.update(false, move |controller, _| {
        controller.path = bad_path;
    });
    session.app.press(&delete_selector).unwrap();
    assert!(!session.handle.read(|_, ui| ui.groups.confirming_delete));
    session.settle();

    assert!(session.app.screen().matches(&delete_selector).unwrap());
    assert!(session.app.screen().matches("id:groups-error").unwrap());
    assert!(!session.handle.read(|_, ui| ui.groups.error.is_empty()));
    assert_eq!(
        session
            .handle
            .read(|controller, _| controller.runtime.config.foreground_app_rules.clone()),
        rules
    );
    assert_eq!(
        Config::load(&config_path).unwrap().foreground_app_rules,
        rules
    );

    let good_path = config_path.clone();
    session.handle.update(false, move |controller, _| {
        controller.path = good_path;
    });
    session.app.press(&delete_selector).unwrap();
    session.settle();

    assert!(
        Config::load(&config_path)
            .unwrap()
            .foreground_app_rules
            .groups
            .is_empty()
    );
    assert!(session.handle.read(|_, ui| ui.groups.error.is_empty()));
}

fn picker_application(session: &TestSession) -> (PathBuf, &'static str) {
    if cfg!(target_os = "macos") {
        let app = session.path().join("Editor.app");
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        std::fs::write(
            app.join("Contents/Info.plist"),
            br#"<?xml version="1.0"?><plist version="1.0"><dict>
            <key>CFBundleIdentifier</key><string>org.taprelay.picker-test</string>
            <key>CFBundleName</key><string>Editor</string>
            </dict></plist>"#,
        )
        .unwrap();
        (app, "bundle:org.taprelay.picker-test")
    } else {
        let path = r"C:\Apps\Editor.exe";
        (PathBuf::from(path), path)
    }
}

#[test]
fn browsing_an_executable_is_async_and_handles_cancel_invalid_and_selected_paths() {
    let mut session = open();
    let invalid_path = session.path().join("notes.txt");
    let (valid_path, expected_identity) = picker_application(&session);
    session.settle();
    session.app.press("id:0-2").unwrap();
    session.settle();
    session.app.press("id:group-create").unwrap();

    session.app.on_open_dialog(Vec::new()).unwrap();
    session.app.press("id:group-browse").unwrap();
    session.settle();
    let (apps_len, err_empty) = session.handle.read(|_, ui| {
        (
            ui.groups.foreground_apps.len(),
            ui.groups.form_error.is_empty(),
        )
    });
    assert_eq!(apps_len, 0);
    assert!(err_empty);

    session.app.on_open_dialog(vec![invalid_path]).unwrap();
    session.app.press("id:group-browse").unwrap();
    session.settle();
    let (apps_len, err_empty) = session.handle.read(|_, ui| {
        (
            ui.groups.foreground_apps.len(),
            ui.groups.form_error.is_empty(),
        )
    });
    assert_eq!(apps_len, 0);
    assert!(!err_empty);

    session.app.on_open_dialog(vec![valid_path]).unwrap();
    session.app.press("id:group-browse").unwrap();
    session.settle();
    let (apps_len, picked_identity, choosing_running, err_empty) = session.handle.read(|_, ui| {
        (
            ui.groups.foreground_apps.len(),
            ui.groups
                .foreground_apps
                .first()
                .map(|app| app.path.clone())
                .unwrap_or_default(),
            ui.groups.choosing_running,
            ui.groups.form_error.is_empty(),
        )
    });
    assert_eq!(apps_len, 1);
    assert_eq!(picked_identity, expected_identity);
    assert!(!choosing_running);
    assert!(err_empty);
    assert_eq!(session.app.screen().file_requests().len(), 3);

    session.settle();

    let saved = Config::load(&session.path().join("config.json")).unwrap();
    let saved_group = saved.foreground_app_rules.groups.values().next().unwrap();
    assert_eq!(saved_group.foreground_apps, [expected_identity]);
}

#[test]
fn a_late_file_picker_result_does_not_change_another_group_editor() {
    let mut session = open();
    let (stale_path, _) = picker_application(&session);
    session.app.on_open_dialog(vec![stale_path]).unwrap();
    session.app.press("id:0-2").unwrap();
    session.settle();
    session.app.press("id:group-create").unwrap();

    // Queue `browse` and a fresh `create` on the engine thread before `Headless` drains
    // the resulting `FileRequest` batch so the picker answer resolves against the new group.
    session
        .handle
        .dispatch(UiCommand::Group("browse", String::new()));
    session
        .handle
        .dispatch(UiCommand::Group("create", String::new()));
    session.settle();

    assert_eq!(session.app.screen().file_requests().len(), 1);
    let (editor_open, apps_empty) = session
        .handle
        .read(|_, ui| (ui.groups.editor_open, ui.groups.foreground_apps.is_empty()));
    assert!(editor_open);
    assert!(apps_empty);
}

#[test]
fn invalid_group_name_stays_in_editor_escape_reverts_and_submit_persists() {
    let mut session = open();
    session.settle();
    session.app.press("id:0-2").unwrap();
    session.settle();
    session.app.press("id:group-create").unwrap();
    session.app.clear("id:group-name").unwrap();
    session.app.type_text("id:group-name", "Games").unwrap();

    session.app.submit("id:group-name").unwrap();
    session.settle();

    let id = session.handle.read(|_, ui| ui.groups.groups[0].id.clone());
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(saved.foreground_app_rules.groups[&id].name, "Games");

    session.app.clear("id:group-name").unwrap();
    session.app.clear_commands();
    session.app.submit("id:group-name").unwrap();

    let (editor_open, has_error) = session
        .handle
        .read(|_, ui| (ui.groups.editor_open, !ui.groups.form_error.is_empty()));
    assert!(editor_open);
    assert!(has_error);
    assert!(session.app.screen().matches("id:group-form-error").unwrap());
    assert_eq!(
        last_focused_command(&session),
        node_id_by_test_id(&session, "group-name")
    );

    session.app.press_key("escape").unwrap();
    session.settle();
    assert_eq!(
        session.app.screen().input_text("id:group-name"),
        Ok(Some("Games"))
    );
    assert!(session.handle.read(|_, ui| ui.groups.form_error.is_empty()));

    session.app.clear("id:group-name").unwrap();
    session.app.type_text("id:group-name", "Work").unwrap();
    session.app.submit("id:group-name").unwrap();
    session.settle();

    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(saved.foreground_app_rules.groups[&id].name, "Work");
}

const PICKER_APPS: [&str; 2] = if cfg!(target_os = "macos") {
    [
        "mac-path:/Applications/Editor",
        "mac-path:/Applications/Browser",
    ]
} else {
    [r"C:\Apps\Editor.exe", r"C:\Apps\Browser.exe"]
};

fn open_groups_with_running_apps(config: Config, apps: [&'static str; 2]) -> TestSession {
    let mut session = open_with_config(900.0, 500.0, config, None);
    session.settle();
    session.handle.update(false, move |controller, _| {
        let Shell::Headless { running_apps, .. } = &mut controller.desktop else {
            unreachable!()
        };
        running_apps.extend(apps.map(str::to_owned));
    });
    session.app.press("id:0-2").unwrap();
    session.settle();
    session
}

fn app_checked(session: &TestSession, selector: &str) -> Checked {
    session
        .app
        .screen()
        .accessibility(Some(selector))
        .unwrap()
        .unwrap()
        .checked
        .expect("each app must expose its selection state")
}

#[test]
fn creates_selects_removes_and_deletes_an_application_group_through_controls() {
    let [editor, browser] = PICKER_APPS;
    let mut session = open_groups_with_running_apps(Config::default(), PICKER_APPS);
    session.app.press("id:group-create").unwrap();
    session.app.clear("id:group-name").unwrap();
    session
        .app
        .type_text("id:group-name", "Editors 中文")
        .unwrap();

    let editor_row = format!("id:group-app-{editor}");
    let browser_row = format!("id:group-app-{browser}");
    session.app.press(&editor_row).unwrap();
    session.app.press(&browser_row).unwrap();
    assert_eq!(app_checked(&session, &editor_row), Checked::True);
    assert_eq!(app_checked(&session, &browser_row), Checked::True);
    let count = session
        .handle
        .with(|ctx| ctx.tr_count("groups.selection_count", 2));
    assert!(session.app.screen().shows(&count));
    session.app.press(&browser_row).unwrap();
    assert_eq!(app_checked(&session, &browser_row), Checked::False);
    assert_eq!(app_checked(&session, &editor_row), Checked::True);

    session.app.press("id:group-tab-selected").unwrap();
    assert!(!session.app.screen().matches(&browser_row).unwrap());
    session.app.press(&editor_row).unwrap();
    let selected_empty = session.handle.with(|ctx| ctx.tr("groups.no_apps"));
    assert!(session.app.screen().shows(&selected_empty));
    assert!(
        session
            .handle
            .read(|_, ui| ui.groups.foreground_apps.is_empty())
    );

    session.app.press("id:group-tab-running").unwrap();
    assert_eq!(app_checked(&session, &editor_row), Checked::False);
    session.app.press(&editor_row).unwrap();
    session.app.press(&browser_row).unwrap();
    session.app.submit("id:group-name").unwrap();
    session.settle();

    let saved = Config::load(&session.path().join("config.json")).unwrap();
    let (id, group) = saved.foreground_app_rules.groups.iter().next().unwrap();
    assert_eq!(group.name, "Editors 中文");
    assert_eq!(group.foreground_apps, PICKER_APPS);

    let delete_selector = format!("id:group-delete-{id}");
    session.app.press(&delete_selector).unwrap();
    assert!(!session.handle.read(|_, ui| ui.groups.confirming_delete));
    session.settle();

    assert!(!session.app.screen().matches(&delete_selector).unwrap());
    assert!(session.app.screen().matches("id:groups-empty").unwrap());
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert!(saved.foreground_app_rules.groups.is_empty());
}

#[test]
fn rapid_group_app_toggles_coalesce_without_busy_errors_and_persist_all() {
    let apps = if cfg!(target_os = "macos") {
        [
            "mac-path:/Applications/One",
            "mac-path:/Applications/Two",
            "mac-path:/Applications/Three",
        ]
    } else {
        [r"C:\Apps\One.exe", r"C:\Apps\Two.exe", r"C:\Apps\Three.exe"]
    };
    let mut session = open_with_config(900.0, 500.0, Config::default(), None);
    session.settle();
    session.handle.update(false, move |controller, _| {
        let Shell::Headless { running_apps, .. } = &mut controller.desktop else {
            unreachable!()
        };
        running_apps.extend(apps.map(str::to_owned));
    });
    session.app.press("id:0-2").unwrap();
    session.settle();
    session.app.press("id:group-create").unwrap();
    session.app.run_for(Duration::ZERO).unwrap();

    for app in apps {
        session.app.press(&format!("id:group-app-{app}")).unwrap();
    }
    let (error, form_error) = session
        .handle
        .read(|_, ui| (ui.groups.error.clone(), ui.groups.form_error.clone()));
    assert!(error.is_empty(), "unexpected error: {error}");
    assert!(form_error.is_empty(), "unexpected form error: {form_error}");
    session.settle();

    let saved = Config::load(&session.path().join("config.json")).unwrap();
    let group = saved.foreground_app_rules.groups.values().next().unwrap();
    assert_eq!(group.foreground_apps, apps);
}

#[test]
fn group_search_filters_by_name_and_filename_and_switching_groups_flushes_or_reverts_name() {
    let [editor, browser] = PICKER_APPS;
    let mut config = Config::default();
    config.foreground_app_rules.groups.insert(
        "work".into(),
        ForegroundAppGroup {
            name: "Work".into(),
            foreground_apps: vec![editor.into()],
        },
    );
    config.foreground_app_rules.groups.insert(
        "play".into(),
        ForegroundAppGroup {
            name: "Play".into(),
            foreground_apps: Vec::new(),
        },
    );
    let mut session = open_groups_with_running_apps(config, PICKER_APPS);
    session.app.press("id:group-edit-work").unwrap();
    let editor_row = format!("id:group-app-{editor}");
    let browser_row = format!("id:group-app-{browser}");
    assert_eq!(app_checked(&session, &editor_row), Checked::True);
    assert!(!session.app.screen().matches(&browser_row).unwrap());
    session.app.type_text("id:group-search", "browser").unwrap();
    assert!(session.app.screen().matches("id:group-apps-empty").unwrap());

    session.app.press("id:group-tab-running").unwrap();
    assert_eq!(app_checked(&session, &editor_row), Checked::True);
    session.handle.update(false, move |controller, ui| {
        controller
            .foreground_app_icons
            .borrow_mut()
            .insert_for_test(browser, Some("Orbit"), None);
        ui.groups.icon_revision = ui.groups.icon_revision.wrapping_add(1);
    });
    session.app.type_text("id:group-search", "oRBiT").unwrap();
    assert!(!session.app.screen().matches(&editor_row).unwrap());
    session.app.press(&browser_row).unwrap();
    session.app.press("id:group-tab-selected").unwrap();
    assert_eq!(app_checked(&session, &editor_row), Checked::True);
    assert_eq!(app_checked(&session, &browser_row), Checked::True);
    session.app.type_text("id:group-search", "BROWS").unwrap();
    assert!(!session.app.screen().matches(&editor_row).unwrap());
    assert_eq!(app_checked(&session, &browser_row), Checked::True);
    session.app.press("id:group-search-clear").unwrap();
    assert_eq!(app_checked(&session, &editor_row), Checked::True);
    session.app.press(&browser_row).unwrap();
    session
        .app
        .type_text("id:group-search", "unrelated")
        .unwrap();
    session
        .handle
        .dispatch(UiCommand::Group("picked", browser.to_owned()));
    session.settle();
    assert_eq!(app_checked(&session, &browser_row), Checked::True);

    session.app.clear("id:group-name").unwrap();
    session.app.press("id:group-edit-play").unwrap();
    session.settle();
    assert_eq!(
        session.app.screen().input_text("id:group-name"),
        Ok(Some("Play"))
    );
    session.app.clear("id:group-name").unwrap();
    session.app.type_text("id:group-name", "Games").unwrap();
    session.app.press("id:group-edit-work").unwrap();
    session.settle();
    assert_eq!(
        session.app.screen().input_text("id:group-name"),
        Ok(Some("Work"))
    );
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(saved.foreground_app_rules.groups["play"].name, "Games");
}

#[test]
fn group_picker_distinguishes_same_files_and_keeps_keyboard_focus_on_toggle() {
    let paths = if cfg!(target_os = "macos") {
        [
            "mac-path:/Apps/Alpha/bin/Editor",
            "mac-path:/Apps/Beta/bin/Editor",
        ]
    } else {
        [
            r"C:\Apps\Alpha\bin\Editor.exe",
            r"C:\Apps\Beta\bin\Editor.exe",
        ]
    };
    let mut session = open_groups_with_running_apps(Config::default(), paths);
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();
    let tracker = attach_focus_tracker(&mut session);
    session.app.press("id:group-create").unwrap();
    let first = format!("id:group-app-{}", paths[0]);
    let target = session.app.screen().press_target(&first).unwrap().unwrap();
    for _ in 0..12 {
        session.app.press_key("tab").unwrap();
        if focused_node(&session, &tracker) == Some(target) {
            break;
        }
    }
    assert_eq!(focused_node(&session, &tracker), Some(target));
    session.app.press_key("space").unwrap();
    assert_eq!(app_checked(&session, &first), Checked::True);
    assert_eq!(focused_node(&session, &tracker), Some(target));
    session.app.press_key("space").unwrap();
    assert_eq!(app_checked(&session, &first), Checked::False);

    for id in paths {
        let (_, detail) = id.split_once("Apps").unwrap();
        assert!(session.app.screen().shows(&detail[1..]));
    }
    session.app.hover(&first).unwrap();
    let path = paths[0].trim_start_matches("mac-path:");
    session
        .app
        .wait_until("full path tooltip", Duration::from_secs(2), |screen| {
            screen.shows(path)
        })
        .unwrap();
}

#[test]
fn group_editor_reuses_loaded_app_icons_and_tracks_updates_and_eviction() {
    let [app_path, other_path] = PICKER_APPS;
    let mut config = Config::default();
    config.foreground_app_rules.groups.insert(
        "work".into(),
        ForegroundAppGroup {
            name: "Work".into(),
            foreground_apps: vec![app_path.into()],
        },
    );

    let mut session = open_with_config(900.0, 500.0, config, None);
    session.settle();
    session.app.press("id:0-2").unwrap();
    session.settle();
    session.app.press("id:group-edit-work").unwrap();
    session.settle();

    session.handle.update(false, move |controller, ui| {
        controller
            .foreground_app_icons
            .borrow_mut()
            .insert_for_test(
                app_path,
                Some("Editor"),
                Some(crate::platform::IconPixels {
                    size: 2,
                    rgba: vec![255; 16],
                }),
            );
        ui.groups.icon_revision = ui.groups.icon_revision.wrapping_add(1);
    });
    session.app.run_for(std::time::Duration::ZERO).unwrap();

    let before = session
        .handle
        .with(|ctx| ctx.icon_src_build_count_for_test());
    let first_src = session
        .handle
        .with(move |ctx| ctx.foreground_icon(app_path))
        .expect("loaded app icon should produce an ImageSrc");
    assert_eq!(before, 1);
    assert_eq!(
        session.handle.with(|ctx| ctx.cached_icon_count_for_test()),
        1
    );

    // Editing the unrelated group name must not rebuild the cached ImageSrc.
    session.app.type_text("id:group-name", "A").unwrap();
    session.app.type_text("id:group-name", "B").unwrap();
    session.app.type_text("id:group-name", "C").unwrap();
    session.app.run_for(std::time::Duration::ZERO).unwrap();
    assert_eq!(
        session.handle.read(|_, ui| ui.groups.selected_name.clone()),
        "WorkABC"
    );
    assert_eq!(
        session
            .handle
            .with(|ctx| ctx.icon_src_build_count_for_test()),
        1
    );

    // Routine timer ticks must not rebuild the cached ImageSrc either.
    session
        .app
        .run_for(std::time::Duration::from_millis(120))
        .unwrap();
    assert_eq!(
        session
            .handle
            .with(|ctx| ctx.icon_src_build_count_for_test()),
        1
    );

    // Another app loading advances `icon_revision`, but unchanged pixels reuse the same ImageSrc.
    session.handle.update(false, move |controller, ui| {
        controller
            .foreground_app_icons
            .borrow_mut()
            .insert_for_test(
                other_path,
                Some("Browser"),
                Some(crate::platform::IconPixels {
                    size: 2,
                    rgba: vec![64; 16],
                }),
            );
        ui.groups.icon_revision = ui.groups.icon_revision.wrapping_add(1);
    });
    session.app.run_for(std::time::Duration::ZERO).unwrap();
    assert_eq!(
        session
            .handle
            .with(|ctx| ctx.icon_src_build_count_for_test()),
        1
    );
    let reused_src = session
        .handle
        .with(move |ctx| ctx.foreground_icon(app_path))
        .expect("icon should remain available");
    assert_eq!(reused_src, first_src);

    // Replacing the app's pixel resource must mint a fresh ImageSrc.
    session.handle.update(false, move |controller, ui| {
        controller
            .foreground_app_icons
            .borrow_mut()
            .insert_for_test(
                app_path,
                Some("Editor"),
                Some(crate::platform::IconPixels {
                    size: 2,
                    rgba: vec![128; 16],
                }),
            );
        ui.groups.icon_revision = ui.groups.icon_revision.wrapping_add(1);
    });
    session.app.run_for(std::time::Duration::ZERO).unwrap();
    assert_eq!(
        session
            .handle
            .with(|ctx| ctx.icon_src_build_count_for_test()),
        2
    );
    let updated_src = session
        .handle
        .with(move |ctx| ctx.foreground_icon(app_path))
        .expect("updated icon should produce a new ImageSrc");
    assert_ne!(updated_src, first_src);

    // Evicting the app from IconCache must prune the UI cache and fall back to None.
    session.handle.update(false, move |controller, ui| {
        controller
            .foreground_app_icons
            .borrow_mut()
            .remove_for_test(app_path);
        ui.groups.icon_revision = ui.groups.icon_revision.wrapping_add(1);
    });
    session.app.run_for(std::time::Duration::ZERO).unwrap();
    assert_eq!(
        session.handle.with(|ctx| ctx.cached_icon_count_for_test()),
        0
    );
    assert!(
        session
            .handle
            .with(move |ctx| ctx.foreground_icon(app_path))
            .is_none()
    );

    // Re-inserting pixels after eviction constructs a new ImageSrc cleanly.
    session.handle.update(false, move |controller, ui| {
        controller
            .foreground_app_icons
            .borrow_mut()
            .insert_for_test(
                app_path,
                Some("Editor"),
                Some(crate::platform::IconPixels {
                    size: 2,
                    rgba: vec![200; 16],
                }),
            );
        ui.groups.icon_revision = ui.groups.icon_revision.wrapping_add(1);
    });
    session.app.run_for(std::time::Duration::ZERO).unwrap();
    assert_eq!(
        session
            .handle
            .with(|ctx| ctx.icon_src_build_count_for_test()),
        3
    );
    assert_eq!(
        session.handle.with(|ctx| ctx.cached_icon_count_for_test()),
        1
    );
}
