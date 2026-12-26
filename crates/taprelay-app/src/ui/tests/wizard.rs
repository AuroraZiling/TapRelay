use crate::config::Config;
use nsh_core::geometry::{point, px};

use super::support::{
    open_with_transport,
    receiver::{Call, Receiver},
};

#[test]
fn wizard_requires_a_ready_receiver_and_persists_completion() {
    let receiver = Receiver::new();
    let mut session = open_with_transport(900., 1800., Some(Box::new(receiver.clone())));

    session.app.press("id:nav-3").unwrap();
    session.settle();

    session
        .app
        .wheel("id:settings", point(px(0.0), px(2000.0)))
        .unwrap();
    session.app.press("id:wizard").unwrap();

    assert_eq!(
        session
            .app
            .screen()
            .matches("id:binding-enabled-media.play-pause"),
        Ok(true)
    );
    assert_eq!(session.handle.read(|_, ui| ui.wizard_page), 0);

    assert!(
        session
            .app
            .screen()
            .accessibility(Some("id:wizard-back"))
            .unwrap()
            .unwrap()
            .disabled
    );
    assert!(session.app.press("id:wizard-back").is_err());
    assert_eq!(session.handle.read(|_, ui| ui.wizard_page), 0);

    session.app.press("id:wizard-next").unwrap();
    assert_eq!(
        session.app.screen().matches("id:receiver-refresh"),
        Ok(true)
    );
    assert_eq!(session.handle.read(|_, ui| ui.wizard_page), 2);

    assert!(
        session
            .app
            .screen()
            .accessibility(Some("id:wizard-next"))
            .unwrap()
            .unwrap()
            .disabled
    );
    assert!(session.app.press("id:wizard-next").is_err());
    assert_eq!(session.handle.read(|_, ui| ui.wizard_page), 2);

    session.app.press("id:wizard-back").unwrap();
    assert_eq!(session.handle.read(|_, ui| ui.wizard_page), 0);

    session.app.press("id:wizard-next").unwrap();
    session.app.press("id:device-tablet").unwrap();
    session.settle();

    assert!(session.app.press("id:wizard-next").is_err());
    assert_eq!(session.handle.read(|_, ui| ui.wizard_page), 2);

    receiver.connected();
    session.wait_until(|_, ui| ui.receiver_next_allowed);

    session.app.press("id:wizard-next").unwrap();
    assert_eq!(session.handle.read(|_, ui| ui.wizard_page), 3);
    assert_eq!(session.app.screen().matches("id:test-receiver"), Ok(true));
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:wizard-next"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("Finish")
    );

    session.app.press("id:test-receiver").unwrap();
    session
        .wait_until(|controller, ui| !controller.runtime.busy() && ui.progress_message.is_empty());
    assert_eq!(
        *receiver.calls.lock().unwrap(),
        [Call::Select("tablet".into()), Call::Send]
    );
    assert!(session.handle.read(|_, ui| ui.progress_message.is_empty()));
    session
        .app
        .wait_until(
            "the finished test's progress toast to leave",
            std::time::Duration::from_secs(2),
            |screen| screen.matches("id:toast-host >> role:status[Sending…]") == Ok(false),
        )
        .unwrap();

    session.app.press("id:wizard-next").unwrap();
    session.settle();
    assert_eq!(session.handle.read(|_, ui| ui.mode), 2);
    assert_eq!(session.app.screen().matches("id:status-card"), Ok(true));
    assert_eq!(session.app.screen().matches("id:wizard-next"), Ok(false));

    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert!(saved.wizard.dismissed);
    assert_eq!(saved.wizard.page, 3);
}
