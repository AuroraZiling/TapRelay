use std::collections::BTreeSet;

use crate::{config::Config, presenter::action::Action};
use nsh_core::Checked;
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

fn scope_config() -> Config {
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
