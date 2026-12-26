use crate::presenter::action::Action;

use super::support::open;
use crate::ui::context::UiCommand;

#[test]
fn renders_every_page_in_both_languages_in_a_compact_window() {
    let mut session = open();
    session.app.pause_clock().unwrap();

    for language in ["en", "zh-CN"] {
        for (page, landmark) in [
            (0, "id:status-card"),
            (1, "id:custom-mappings"),
            (2, "id:receiver-refresh"),
            (3, "id:theme-0"),
            (4, "id:group-create"),
        ] {
            session
                .handle
                .dispatch(UiCommand::App(Action::Language, language.to_owned()));
            session
                .handle
                .dispatch(UiCommand::App(Action::Navigate, page.to_string()));
            session.pump();
            assert_eq!(session.app.screen().matches("id:page-header"), Ok(true));
            assert_eq!(session.app.screen().matches(landmark), Ok(true));
            assert_eq!(session.handle.read(|_, ui| ui.page), page);
        }
    }

    session
        .handle
        .dispatch(UiCommand::App(Action::Navigate, "1".to_owned()));
    session
        .handle
        .dispatch(UiCommand::Mapping("open", String::new()));
    session.pump();
    assert_eq!(session.app.screen().matches("id:mapping-create"), Ok(true));

    session
        .handle
        .dispatch(UiCommand::Mapping("create", String::new()));
    session.pump();
    assert_eq!(session.app.screen().matches("id:mapping-name"), Ok(true));

    session
        .handle
        .dispatch(UiCommand::Mapping("back", String::new()));
    session.pump();
    assert_eq!(session.app.screen().matches("id:mapping-create"), Ok(true));

    session
        .handle
        .dispatch(UiCommand::App(Action::Navigate, "4".to_owned()));
    session.pump();
    assert_eq!(session.app.screen().matches("id:group-create"), Ok(true));

    session
        .handle
        .dispatch(UiCommand::Group("create", String::new()));
    session.pump();
    assert_eq!(session.app.screen().matches("id:group-name"), Ok(true));

    session
        .handle
        .dispatch(UiCommand::Group("cancel", String::new()));
    session.pump();
    assert_eq!(session.app.screen().matches("id:group-create"), Ok(true));

    for (step, landmark) in [
        (0, "id:binding-enabled-media.play-pause"),
        (2, "id:receiver-refresh"),
        (3, "id:test-receiver"),
    ] {
        session.handle.update(false, move |_, ui| {
            ui.mode = 1;
            ui.wizard_page = step;
        });
        session.app.run_for(std::time::Duration::ZERO).unwrap();
        assert_eq!(session.app.screen().matches("id:wizard-next"), Ok(true));
        assert_eq!(session.app.screen().matches(landmark), Ok(true));
    }

    for mode in [0, 3] {
        session.handle.update(false, move |_, ui| {
            ui.mode = mode;
        });
        session.app.run_for(std::time::Duration::ZERO).unwrap();
        assert_eq!(session.app.screen().matches("id:startup-quit"), Ok(true));
    }
}
