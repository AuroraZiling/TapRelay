use crate::config::{Config, Geometry, Theme};
use taprelay_core::foreground_app::{ForegroundAppGroup, ForegroundAppRules};

use super::support::{open, open_sized};

#[test]
fn window_geometry_stays_in_memory_until_close() {
    let mut session = open_sized(1200., 700.);
    let path = session.path().join("config.json");

    session.handle.update(false, |controller, ui| {
        controller.tick(ui);
    });
    session.app.run_for(std::time::Duration::ZERO).unwrap();

    assert!(!path.exists());
    let geometry = session.handle.read(|_, ui| ui.geometry);
    assert_eq!(geometry.width, 1200.);
    assert_eq!(geometry.height, 700.);

    session.app.press("id:nav-3").unwrap();
    session.app.press("id:theme-2").unwrap();
    let saved = Config::load(&path).unwrap();
    assert_eq!(saved.options.theme, Theme::Dark);
    assert_eq!(saved.window, Geometry::default());

    session.app.press_window_close("main").unwrap();
    let saved = Config::load(&path).unwrap();
    let (final_geometry, hidden) = session
        .handle
        .read(|controller, ui| (ui.geometry, controller.hidden));
    assert_eq!(saved.window, final_geometry);
    assert!(saved.options.close_hint_seen);
    assert!(hidden);
}

#[test]
fn failed_preference_save_is_reported_and_retried_on_the_next_change() {
    let mut session = open();
    let parent = session.path().join("unavailable");
    let path = parent.join("config.json");

    let path_for_controller = path.clone();
    session.handle.update(false, move |controller, _| {
        controller.path = path_for_controller;
    });

    session.app.press("id:nav-3").unwrap();
    session.app.press("id:theme-2").unwrap();

    assert_eq!(session.handle.with(|ctx| ctx.toasts.visible().len()), 1);
    assert!(!path.exists());

    std::fs::create_dir(&parent).unwrap();
    session.handle.update(false, |controller, ui| {
        controller.tick(ui);
    });
    session.app.run_for(std::time::Duration::ZERO).unwrap();
    assert!(!path.exists());

    session.app.press("id:start-hidden").unwrap();
    let saved = Config::load(&path).unwrap();
    assert_eq!(saved.options.theme, Theme::Dark);
    assert!(saved.options.start_hidden);
}

#[test]
fn preference_changed_during_a_group_save_preserves_both_changes() {
    let mut session = open();
    let path = session.path().join("config.json");
    let mut rules = ForegroundAppRules::default();
    rules.groups.insert(
        "games".into(),
        ForegroundAppGroup {
            name: "Games".into(),
            foreground_apps: vec![r"C:\Games\game.exe".into()],
        },
    );

    let rules_for_save = rules.clone();
    let path_for_save = path.clone();
    session.handle.update(false, move |controller, _| {
        controller
            .runtime
            .set_foreground_app_rules(rules_for_save, &path_for_save)
            .unwrap();
    });

    session.app.press("id:collapse").unwrap();
    assert!(session.handle.read(|controller, _| controller.save_pending));

    session.settle();
    session.handle.update(false, |controller, ui| {
        controller.tick(ui);
    });
    session.app.run_for(std::time::Duration::ZERO).unwrap();

    let saved = Config::load(&path).unwrap();
    assert!(saved.options.sidebar_collapsed);
    assert_eq!(saved.foreground_app_rules, rules);
}
