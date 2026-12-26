use crate::config::{Config, Language};

use super::support::{open, open_with_config};

#[test]
fn window_close_preserves_unsaved_mapping_confirmation_and_close_to_tray() {
    let mut session = open();
    session.settle();

    session.app.press("id:0-1").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.press("id:mapping-create").unwrap();
    session
        .app
        .type_text("id:mapping-name", "Unsaved mapping")
        .unwrap();

    session.app.press_window_close("main").unwrap();
    assert_eq!(session.app.screen().matches("id:dialog-cancel"), Ok(true));
    assert!(!session.handle.read(|controller, _| controller.hidden));

    session.app.press("id:dialog-cancel").unwrap();
    assert_eq!(
        session.app.screen().input_text("id:mapping-name"),
        Ok(Some("Unsaved mapping"))
    );

    session.app.press_window_close("main").unwrap();
    assert_eq!(session.app.screen().matches("id:dialog-discard"), Ok(true));
    session.app.press("id:dialog-discard").unwrap();

    let (hidden, stopped, has_draft) = session.handle.read(|controller, _| {
        (
            controller.hidden,
            controller.runtime.stopped(),
            controller.mapping_draft.is_some(),
        )
    });
    assert!(hidden);
    assert!(!stopped);
    assert!(!has_draft);
}

#[test]
fn sidebar_state_is_saved_and_restored_when_the_view_is_recreated() {
    let mut session = open();
    for collapsed in [true, false] {
        session
            .app
            .set_environment("reduceMotion", |env| env.reduce_motion = true)
            .unwrap();
        session.app.press("id:collapse").unwrap();
        assert_eq!(
            session.handle.with(|ctx| ctx.sidebar_collapsed.get()),
            collapsed
        );

        let saved = Config::load(&session.path().join("config.json")).unwrap();
        assert_eq!(saved.options.sidebar_collapsed, collapsed);

        drop(session);
        session = open_with_config(900., 500., saved, None);
        assert_eq!(
            session.handle.with(|ctx| ctx.sidebar_collapsed.get()),
            collapsed
        );
    }
}

#[test]
fn sidebar_toggles_and_navigates_in_both_locales() {
    let mut session = open();
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();

    for language in ["en", "zh-CN"] {
        session.handle.update(true, move |controller, _| {
            controller.runtime.config.options.language = Language::from_name(language).unwrap();
        });
        session.app.run_for(std::time::Duration::ZERO).unwrap();

        assert!(!session.handle.with(|ctx| ctx.sidebar_collapsed.get()));
        let collapse_label = session.handle.with(|ctx| ctx.tr("nav.collapse"));
        let expand_label = session.handle.with(|ctx| ctx.tr("nav.expand"));
        assert_eq!(
            session
                .app
                .screen()
                .accessibility(Some("id:collapse"))
                .unwrap()
                .unwrap()
                .label
                .as_deref(),
            Some(collapse_label.as_str())
        );

        for collapsed in [true, false] {
            session.app.press("id:collapse").unwrap();
            assert_eq!(
                session.handle.with(|ctx| ctx.sidebar_collapsed.get()),
                collapsed
            );
            let expected = if collapsed {
                expand_label.as_str()
            } else {
                collapse_label.as_str()
            };
            assert_eq!(
                session
                    .app
                    .screen()
                    .accessibility(Some("id:collapse"))
                    .unwrap()
                    .unwrap()
                    .label
                    .as_deref(),
                Some(expected)
            );

            for (item, page) in [("id:0-0", 0), ("id:0-1", 1), ("id:0-2", 4), ("id:0-3", 2)] {
                session.app.press(item).unwrap();
                assert_eq!(session.handle.read(|_, ui| ui.page), page);
                assert_eq!(
                    session.handle.with(|ctx| ctx.sidebar_collapsed.get()),
                    collapsed
                );
            }

            session.app.press("id:nav-3").unwrap();
            assert_eq!(session.handle.read(|_, ui| ui.page), 3);
            assert_eq!(session.app.screen().matches("id:page-header"), Ok(true));
        }
    }
}
