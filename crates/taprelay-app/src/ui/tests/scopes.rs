use std::collections::BTreeSet;

use crate::{config::Config, presenter::action::Action};
use nsh_core::{Checked, platform::Os};
use taprelay_core::{foreground_app::ForegroundAppGroup, function::FunctionId};

use super::support::{
    TestSession, attach_focus_tracker, focused_node, open_sized, open_with_config,
};
use crate::ui::context::UiCommand;

const FUNCTION: FunctionId = FunctionId::MediaPlayPause;

fn group(name: &str, exe: &str) -> ForegroundAppGroup {
    ForegroundAppGroup {
        name: name.into(),
        foreground_apps: vec![exe.into()],
    }
}

pub(super) fn scope_config() -> Config {
    let mut config = Config::default();
    let app = |name: &str| {
        if cfg!(target_os = "macos") {
            format!("mac-path:/Applications/{name}.app")
        } else {
            format!(r"C:\Apps\{name}.exe")
        }
    };
    for (id, label, exe) in [
        ("games", "Games", app("Game")),
        ("video", "Video", app("Player")),
        ("work", "Work", app("Editor")),
    ] {
        config
            .foreground_app_rules
            .groups
            .insert(id.into(), group(label, &exe));
    }
    config
}

fn open_scopes_page(width: f32, height: f32) -> TestSession {
    let mut session = open_with_config(width, height, scope_config(), None);
    session.settle();
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();
    session.app.press("id:0-1").unwrap();
    session.settle();
    session
}

#[test]
fn changing_scope_does_not_block_unrelated_binding_controls() {
    let mut session = open_scopes_page(900.0, 500.0);
    session.handle.with(|ctx| ctx.set_auto_pump(false));

    session.app.press("id:scope-media.play-pause").unwrap();
    session.app.press("role:menuitemcheckbox[Games]").unwrap();
    session.app.settle();

    let (saving_rules, groups_busy, saving_scope, selected) = session.handle.with(|ctx| {
        let ui = ctx.ui.get_untracked();
        let scopes = ctx.scope_assignments.get_untracked();
        ctx.with_controller(|controller| {
            (
                controller.runtime.saving_foreground_app_rules(),
                ui.groups.busy,
                controller.runtime.saving_function_scope(FUNCTION),
                scopes.get(&FUNCTION).cloned().unwrap_or_default(),
            )
        })
    });
    assert!(saving_rules);
    assert!(!groups_busy);
    assert!(saving_scope);
    assert_eq!(selected, BTreeSet::from(["games".to_owned()]));
    assert!(
        session
            .app
            .screen()
            .enabled("id:scope-media.previous")
            .unwrap()
    );
    assert!(
        session
            .app
            .screen()
            .enabled("id:binding-enabled-media.previous")
            .unwrap()
    );

    session.handle.with(|ctx| ctx.set_auto_pump(true));
    session.settle();
}

#[test]
fn scope_combobox_persists_multiple_groups_and_restores_all_apps() {
    let mut session = open_scopes_page(900.0, 620.0);
    let tracker = attach_focus_tracker(&mut session);

    let trigger_id = session
        .app
        .screen()
        .press_target("id:scope-media.play-pause")
        .unwrap()
        .expect("scope trigger button must exist");
    let closed_a11y = session
        .app
        .screen()
        .accessibility(Some("id:scope-media.play-pause"))
        .unwrap()
        .expect("scope trigger accessibility node");
    assert_eq!(closed_a11y.expanded, Some(false));

    for _ in 0..32 {
        if focused_node(&session, &tracker) == Some(trigger_id) {
            break;
        }
        session.app.press_key("tab").unwrap();
    }
    assert_eq!(focused_node(&session, &tracker), Some(trigger_id));

    session.app.press_key("enter").unwrap();
    let open_a11y = session
        .app
        .screen()
        .accessibility(Some("id:scope-media.play-pause"))
        .unwrap()
        .unwrap();
    assert_eq!(open_a11y.expanded, Some(true));

    session.app.press("role:menuitemcheckbox[Games]").unwrap();
    session.settle();
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("role:menuitemcheckbox[Games]"))
            .unwrap()
            .unwrap()
            .checked,
        Some(Checked::True)
    );
    assert_eq!(
        session.handle.read(|controller, _| {
            controller
                .runtime
                .config
                .foreground_app_rules
                .assignments
                .get(&FUNCTION)
                .cloned()
        }),
        Some(["games".to_owned()].into_iter().collect())
    );

    session.app.press("role:menuitemcheckbox[Work]").unwrap();
    session.settle();
    assert_eq!(
        session.handle.read(|controller, _| {
            controller
                .runtime
                .config
                .foreground_app_rules
                .assignments
                .get(&FUNCTION)
                .cloned()
        }),
        Some(
            ["games".to_owned(), "work".to_owned()]
                .into_iter()
                .collect()
        )
    );
    let narrow_texts = session
        .app
        .screen()
        .match_texts("id:scope-media.play-pause")
        .unwrap()
        .join(" ");
    assert!(
        narrow_texts.contains("+1"),
        "expected compact +1 overflow chip at 900pt width, got {narrow_texts:?}"
    );

    let all_apps = session
        .handle
        .read(|controller, _| controller.tr("common.all_apps"));
    let all_apps_selector = format!("role:menuitemcheckbox[{all_apps}]");
    session.app.press(&all_apps_selector).unwrap();
    session.settle();
    assert!(session.handle.read(|controller, _| {
        !controller
            .runtime
            .config
            .foreground_app_rules
            .assignments
            .contains_key(&FUNCTION)
    }));

    session.app.press("role:menuitemcheckbox[Games]").unwrap();
    session.settle();
    session.app.press("role:menuitemcheckbox[Games]").unwrap();
    session.settle();
    let trigger_texts = session
        .app
        .screen()
        .match_texts("id:scope-media.play-pause")
        .unwrap()
        .join(" ");
    assert!(trigger_texts.contains(&all_apps));

    session.app.press_key("escape").unwrap();
    session.settle();
    let closed_again = session
        .app
        .screen()
        .accessibility(Some("id:scope-media.play-pause"))
        .unwrap()
        .unwrap();
    assert_eq!(closed_again.expanded, Some(false));
    session.app.press_key("tab").unwrap();
    session.app.press_key("shift+tab").unwrap();
    assert_eq!(focused_node(&session, &tracker), Some(trigger_id));

    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert!(
        !saved
            .foreground_app_rules
            .assignments
            .contains_key(&FUNCTION)
    );
}

#[test]
fn scope_combobox_reverts_to_saved_groups_after_a_write_failure() {
    let mut session = open_scopes_page(900.0, 500.0);
    session.app.press("id:scope-media.play-pause").unwrap();
    session.app.press("role:menuitemcheckbox[Games]").unwrap();
    session.settle();

    let bad_path = session.path().to_path_buf();
    session.handle.update(false, move |controller, _| {
        controller.path = bad_path;
    });

    session.app.press("role:menuitemcheckbox[Work]").unwrap();
    session.settle();

    let expected = BTreeSet::from(["games".to_owned()]);
    assert_eq!(
        session.handle.with(|ctx| {
            ctx.scope_assignments
                .get_untracked()
                .get(&FUNCTION)
                .cloned()
                .unwrap_or_default()
        }),
        expected
    );
    assert_eq!(
        session.handle.read(|controller, _| {
            controller
                .runtime
                .config
                .foreground_app_rules
                .assignments
                .get(&FUNCTION)
                .cloned()
        }),
        Some(expected.clone())
    );
    let trigger_texts = session
        .app
        .screen()
        .match_texts("id:scope-media.play-pause")
        .unwrap()
        .join(" ");
    assert!(trigger_texts.contains("Games"));
    assert!(!trigger_texts.contains("Work"));

    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(
        saved.foreground_app_rules.assignments.get(&FUNCTION),
        Some(&expected)
    );
}

#[test]
fn scope_combobox_refreshes_labels_without_recreating_state() {
    let mut session = open_sized(900.0, 500.0);
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();
    session.app.press("id:0-1").unwrap();
    session.settle();

    let original_trigger = session
        .app
        .screen()
        .press_target("id:scope-media.play-pause")
        .unwrap()
        .expect("scope trigger button must exist");

    session.handle.update(true, |controller, ui| {
        controller
            .runtime
            .config
            .foreground_app_rules
            .groups
            .insert("work".into(), group("Work renamed", "editor.exe"));
        controller
            .runtime
            .config
            .foreground_app_rules
            .assignments
            .insert(FUNCTION, ["work".to_owned()].into_iter().collect());
        controller.sync_foreground_app_groups(ui);
    });
    session.app.settle();

    assert_eq!(
        session
            .app
            .screen()
            .press_target("id:scope-media.play-pause")
            .unwrap(),
        Some(original_trigger)
    );
    let renamed_text = session
        .app
        .screen()
        .match_texts("id:scope-media.play-pause")
        .unwrap()
        .join(" ");
    assert!(
        renamed_text.contains("Work renamed"),
        "expected renamed group label on trigger, got {renamed_text:?}"
    );

    session.handle.update(true, |controller, ui| {
        controller
            .runtime
            .config
            .foreground_app_rules
            .assignments
            .remove(&FUNCTION);
        controller
            .runtime
            .config
            .foreground_app_rules
            .groups
            .remove("work");
        controller.sync_foreground_app_groups(ui);
    });
    session
        .handle
        .dispatch(UiCommand::App(Action::Language, "zh-CN".to_owned()));
    session.app.settle();

    assert_eq!(
        session
            .app
            .screen()
            .press_target("id:scope-media.play-pause")
            .unwrap(),
        Some(original_trigger)
    );
    let zh_text = session
        .app
        .screen()
        .match_texts("id:scope-media.play-pause")
        .unwrap()
        .join(" ");
    assert!(
        zh_text.contains("所有应用"),
        "expected zh-CN All apps label on trigger, got {zh_text:?}"
    );
    assert!(
        !session
            .handle
            .read(|controller, _| controller.runtime.busy())
    );
}

#[test]
fn scope_picker_arrow_key_navigation_selects_multi_selects_deselects_and_restores_focus() {
    let mut session = open_scopes_page(900.0, 500.0);
    let tracker = attach_focus_tracker(&mut session);
    let trigger_id = session
        .app
        .screen()
        .press_target("id:scope-media.play-pause")
        .unwrap()
        .expect("scope trigger button must exist");

    session.app.press("id:scope-media.play-pause").unwrap();
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:scope-media.play-pause"))
            .unwrap()
            .unwrap()
            .expanded,
        Some(true)
    );

    // Down -> All apps, Down -> Games, Enter -> selects and saves Games.
    session.app.press_key("down").unwrap();
    session.app.press_key("down").unwrap();
    let games_node = session
        .app
        .screen()
        .press_target("role:menuitemcheckbox[Games]")
        .unwrap()
        .expect("Games option must be mounted");
    assert_eq!(
        focused_node(&session, &tracker),
        Some(games_node),
        "visible focus must land on Games after Down, Down"
    );

    session.app.press_key("enter").unwrap();
    session.settle();
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("role:menuitemcheckbox[Games]"))
            .unwrap()
            .unwrap()
            .checked,
        Some(Checked::True)
    );
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(
        saved.foreground_app_rules.assignments.get(&FUNCTION),
        Some(&BTreeSet::from(["games".to_owned()]))
    );

    // Continue multi-selecting Work via keyboard without reopening the menu.
    session.app.press_key("down").unwrap();
    session.app.press_key("down").unwrap();
    session.app.press_key("enter").unwrap();
    session.settle();
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("role:menuitemcheckbox[Work]"))
            .unwrap()
            .unwrap()
            .checked,
        Some(Checked::True)
    );
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(
        saved.foreground_app_rules.assignments.get(&FUNCTION),
        Some(&BTreeSet::from(["games".to_owned(), "work".to_owned()]))
    );

    // Wrap around to All apps with Down + Enter.
    session.app.press_key("down").unwrap();
    session.app.press_key("enter").unwrap();
    session.settle();
    let all_apps = session.handle.read(|c, _| c.tr("common.all_apps"));
    let all_apps_selector = format!("role:menuitemcheckbox[{all_apps}]");
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some(&all_apps_selector))
            .unwrap()
            .unwrap()
            .checked,
        Some(Checked::True)
    );
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert!(
        !saved
            .foreground_app_rules
            .assignments
            .contains_key(&FUNCTION)
    );

    // Select Games, then deselect Games with Enter to fall back to All apps.
    session.app.press_key("down").unwrap();
    session.app.press_key("enter").unwrap();
    session.settle();
    assert_eq!(
        session.handle.read(|c, _| {
            c.runtime
                .config
                .foreground_app_rules
                .assignments
                .get(&FUNCTION)
                .cloned()
        }),
        Some(BTreeSet::from(["games".to_owned()]))
    );

    session.app.press_key("enter").unwrap();
    session.settle();
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some(&all_apps_selector))
            .unwrap()
            .unwrap()
            .checked,
        Some(Checked::True)
    );
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert!(
        !saved
            .foreground_app_rules
            .assignments
            .contains_key(&FUNCTION)
    );

    // Escape closes the popup and immediately restores focus to the trigger.
    session.app.press_key("escape").unwrap();
    session.settle();
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:scope-media.play-pause"))
            .unwrap()
            .unwrap()
            .expanded,
        Some(false)
    );
    assert_eq!(focused_node(&session, &tracker), Some(trigger_id));
}

#[test]
fn escape_returns_to_the_scope_trigger_during_and_after_saving() {
    for os in [Os::Windows, Os::MacOs] {
        for pending in [true, false] {
            let mut session = open_scopes_page(900.0, 500.0);
            session
                .app
                .set_environment("os", |env| env.os = os)
                .unwrap();
            session.handle.with(|ctx| ctx.set_auto_pump(false));
            session.app.press("id:scope-media.play-pause").unwrap();
            for key in ["down", "down", "enter"] {
                session.app.press_key(key).unwrap();
            }
            if !pending {
                session.settle();
            }
            assert_eq!(
                session
                    .handle
                    .read(|c, _| c.runtime.saving_function_scope(FUNCTION)),
                pending
            );
            session.app.press_key("escape").unwrap();
            assert!(
                !session
                    .app
                    .screen()
                    .matches("role:menuitemcheckbox[Games]")
                    .unwrap()
            );
            session.handle.with(|ctx| ctx.set_auto_pump(true));
            session.settle();
            session.app.press_key("enter").unwrap();
            assert_eq!(
                session
                    .app
                    .screen()
                    .accessibility(Some("id:scope-media.play-pause"))
                    .unwrap()
                    .unwrap()
                    .expanded,
                Some(true),
                "Enter after Escape must reopen the scope menu ({os:?}, pending={pending})"
            );
        }
    }
}

#[test]
fn finishing_a_scope_save_does_not_steal_focus_after_escape_and_tab() {
    let mut session = open_scopes_page(900.0, 500.0);
    let tracker = attach_focus_tracker(&mut session);
    session.handle.with(|ctx| ctx.set_auto_pump(false));
    session.app.press("id:scope-media.play-pause").unwrap();
    session.app.press("role:menuitemcheckbox[Games]").unwrap();
    session.app.press_key("escape").unwrap();
    session.app.press_key("tab").unwrap();
    let next = focused_node(&session, &tracker).expect("Tab should focus the next control");
    session.handle.with(|ctx| ctx.set_auto_pump(true));
    session.settle();
    assert!(tracker.lock().unwrap().ring_nodes.contains(&next));
}

#[test]
fn clicking_another_scope_while_saving_leaves_the_keyboard_in_the_new_menu() {
    let mut session = open_scopes_page(900.0, 500.0);
    session.handle.with(|ctx| ctx.set_auto_pump(false));
    session.app.press("id:scope-media.previous").unwrap();
    session.app.press("role:menuitemcheckbox[Work]").unwrap();
    session.app.press("id:scope-media.play-pause").unwrap();
    session.app.press_key("down").unwrap();
    session.app.press_key("down").unwrap();
    session.handle.with(|ctx| ctx.set_auto_pump(true));
    session.settle();
    session.app.press_key("enter").unwrap();
    session.settle();
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    let scopes = saved.foreground_app_rules.assignments;
    assert_eq!(scopes[&FUNCTION], BTreeSet::from(["games".to_owned()]));
    assert_eq!(
        scopes[&FunctionId::MediaPrevious],
        BTreeSet::from(["work".to_owned()])
    );
}

#[test]
fn open_scope_popover_protects_against_second_selection_while_saving_and_skips_noop_writes() {
    let mut session = open_scopes_page(900.0, 500.0);
    session.handle.with(|ctx| ctx.set_auto_pump(false));

    session.app.press("id:scope-media.play-pause").unwrap();
    session.app.press("role:menuitemcheckbox[Games]").unwrap();
    session.app.settle();

    assert!(
        session.handle.read(|c, ui| {
            c.runtime.saving_function_scope(FUNCTION) && ui.groups.error.is_empty()
        })
    );
    assert!(
        !session
            .app
            .screen()
            .enabled("role:menuitemcheckbox[Work]")
            .unwrap(),
        "options inside the open scope popup must be disabled while that function is saving"
    );
    assert!(
        session
            .app
            .screen()
            .enabled("id:scope-media.previous")
            .unwrap()
    );

    // Attempting to activate another option while saving must not error or desync UI from disk.
    let _ = session.app.press("role:menuitemcheckbox[Work]");
    session.app.settle();
    let (ui_error, selected_ui) = session.handle.with(|ctx| {
        (
            ctx.ui.get_untracked().groups.error,
            ctx.scope_assignments
                .get_untracked()
                .get(&FUNCTION)
                .cloned()
                .unwrap_or_default(),
        )
    });
    assert!(
        ui_error.is_empty(),
        "expected no busy error, got {ui_error:?}"
    );
    assert_eq!(selected_ui, BTreeSet::from(["games".to_owned()]));
    assert!(!session.app.screen().matches("id:bindings-error").unwrap());

    // Finish saving, then continue multi-selecting Work cleanly.
    session.handle.with(|ctx| ctx.set_auto_pump(true));
    session.settle();
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(
        saved.foreground_app_rules.assignments.get(&FUNCTION),
        Some(&BTreeSet::from(["games".to_owned()]))
    );

    session.app.press("role:menuitemcheckbox[Work]").unwrap();
    session.settle();
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(
        saved.foreground_app_rules.assignments.get(&FUNCTION),
        Some(&BTreeSet::from(["games".to_owned(), "work".to_owned()]))
    );

    // Restoring All apps and clicking All apps again must not trigger a redundant disk write.
    let all_apps = session.handle.read(|c, _| c.tr("common.all_apps"));
    let all_apps_selector = format!("role:menuitemcheckbox[{all_apps}]");
    session.app.press(&all_apps_selector).unwrap();
    session.settle();

    session.handle.with(|ctx| ctx.set_auto_pump(false));
    session.app.press(&all_apps_selector).unwrap();
    session.app.settle();
    assert!(
        !session
            .handle
            .read(|c, _| c.runtime.saving_function_scope(FUNCTION) || c.runtime.busy()),
        "selecting unchanged All apps must not enqueue a redundant save"
    );
    session.handle.with(|ctx| ctx.set_auto_pump(true));
}
