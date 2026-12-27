use crate::config::{Config, Language};
use nsh_core::prelude::px;
use taprelay_core::{
    function::{FunctionId, Shortcut},
    mapping::{CustomMapping, MappingOutput},
};

use super::support::{
    TestSession, open_with_config, open_with_transport,
    receiver::{Call, Receiver},
};

#[test]
fn wizard_requires_a_ready_receiver_and_persists_completion() {
    let receiver = Receiver::new();
    let mut session = open_with_transport(900., 500., Some(Box::new(receiver.clone())));

    session.app.press("id:nav-3").unwrap();
    session.settle();
    session.app.scroll("id:settings", px(f32::MAX)).unwrap();
    session.settle();

    session.app.press("id:wizard").unwrap();
    session.settle();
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

    session.app.press("id:device-tablet").unwrap();
    session.settle();

    assert!(session.app.press("id:wizard-next").is_err());
    assert_eq!(session.handle.read(|_, ui| ui.wizard_page), 2);

    receiver.connected();
    session.wait_until(|_, ui| ui.receiver_next_allowed);

    session.app.press("id:wizard-next").unwrap();
    assert_eq!(session.handle.read(|_, ui| ui.wizard_page), 0);
    assert_eq!(
        session
            .app
            .screen()
            .matches("id:binding-add-media.play-pause"),
        Ok(true)
    );
    assert_eq!(
        session.app.screen().matches("id:binding-add-media.next"),
        Ok(false)
    );
    session.app.press("id:wizard-back").unwrap();
    assert_eq!(session.handle.read(|_, ui| ui.wizard_page), 2);
    session.app.press("id:wizard-next").unwrap();
    session.app.press("id:wizard-next").unwrap();
    assert_eq!(
        session.app.screen().matches("id:wizard-no-shortcut"),
        Ok(true)
    );
    session.app.press("id:wizard-back").unwrap();
    assert_eq!(session.handle.read(|_, ui| ui.wizard_page), 0);
    session.app.press("id:wizard-next").unwrap();
    assert_eq!(session.handle.read(|_, ui| ui.wizard_page), 3);
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:test-receiver"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some(crate::i18n::tr("en", "wizard.manual").as_str())
    );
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
    assert!(
        saved.functions[&FunctionId::MediaPlayPause]
            .shortcuts
            .is_empty()
    );
}

fn start_setup(mut config: Config, receiver: &Receiver) -> TestSession {
    config.options.language = Language::from_name("en").unwrap();
    config.options.notifications = false;
    let mut session = open_with_config(900., 500., config, Some(Box::new(receiver.clone())));
    session.handle.update(false, |controller, ui| {
        controller.passed = false;
        controller.tick(ui);
    });
    session.settle();
    session
}

#[test]
fn first_run_only_enables_play_pause_after_a_valid_capture_and_shows_the_key_for_testing() {
    let receiver = Receiver::new();
    let mut config = Config::default();
    config.options.auto_listen = false;
    config
        .functions
        .get_mut(&FunctionId::MediaNext)
        .unwrap()
        .shortcuts = vec![Shortcut::keyboard(Default::default(), 0x78)];
    let original = config.functions.clone();
    let mut session = start_setup(config, &receiver);
    assert_eq!(
        session.handle.read(|_, ui| (ui.mode, ui.wizard_page)),
        (1, 2)
    );
    session.app.press("id:device-tablet").unwrap();
    session.settle();
    receiver.connected();
    session.wait_until(|_, ui| ui.receiver_next_allowed);
    session.app.press("id:wizard-next").unwrap();
    session
        .app
        .press("id:binding-add-media.play-pause")
        .unwrap();
    session.wait_until(|controller, _| controller.recording());
    assert!(!session.app.screen().enabled("id:wizard-next").unwrap());
    assert!(!session.app.screen().enabled("id:wizard-back").unwrap());
    session.app.press_key("f9").unwrap();
    session.wait_until(|_, ui| !ui.binding.capture.error.is_empty());
    assert_eq!(
        session.app.screen().matches("id:binding-capture-error"),
        Ok(true)
    );
    session.app.press_key("escape").unwrap();
    session.wait_until(|controller, _| !controller.recording());
    assert_eq!(
        session
            .handle
            .read(|c, _| c.runtime.config.functions.clone()),
        original
    );
    session
        .app
        .press("id:binding-add-media.play-pause")
        .unwrap();
    session.wait_until(|controller, _| controller.recording());
    session.app.press_key("f8").unwrap();
    session.wait_until(|controller, _| !controller.recording());
    session.app.press("id:wizard-next").unwrap();
    assert_eq!(session.app.screen().matches("id:test-receiver"), Ok(false));
    let device = session.handle.read(|_, ui| ui.device_name);
    let paused_hint = session
        .handle
        .with(move |ctx| ctx.tr_device("wizard.play_paused", &device));
    assert!(
        session
            .app
            .screen()
            .match_texts("id:wizard-test")
            .unwrap()
            .join("")
            .contains(&paused_hint)
    );
    assert!(
        session
            .app
            .screen()
            .match_texts("id:wizard-keys")
            .unwrap()
            .join("")
            .contains("F8")
    );
    session.app.press("id:listen").unwrap();
    session.wait_until(|_, ui| ui.listening);
    assert_eq!(session.app.screen().matches("id:listen"), Ok(false));
    assert_eq!(
        session
            .app
            .screen()
            .match_texts("id:wizard-input-count")
            .unwrap()
            .join(""),
        crate::i18n::tr("en", "wizard.input.waiting")
    );
    session.app.pause_clock().unwrap();
    session.handle.with(|ctx| ctx.set_auto_pump(false));
    session
        .handle
        .update(false, |_, ui| ui.receiver_next_allowed = false);
    session.app.run_for(std::time::Duration::ZERO).unwrap();
    assert_eq!(
        session.app.screen().matches("id:wizard-input-count"),
        Ok(false)
    );
    assert_eq!(session.app.screen().matches("id:test-receiver"), Ok(false));
    assert!(session.app.screen().enabled("id:wizard-reconnect").unwrap());
    session.handle.with(|ctx| ctx.set_auto_pump(true));
    session.app.press("id:wizard-next").unwrap();
    session.settle();
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert!(!saved.options.auto_listen);
    let playback = &saved.functions[&FunctionId::MediaPlayPause];
    assert!(playback.enabled);
    assert_eq!(
        playback.shortcuts,
        [Shortcut::keyboard(Default::default(), 0x77)]
    );
    assert_eq!(
        saved.functions[&FunctionId::MediaNext],
        original[&FunctionId::MediaNext]
    );
}

fn resume_playback_test(mut config: Config) -> TestSession {
    let receiver = Receiver::new();
    receiver.state.lock().unwrap().selected = Some("tablet".into());
    receiver.connected();
    config.remembered_device = Some(crate::config::Device::from_target(
        &receiver.state.lock().unwrap().targets[0],
    ));
    config.wizard.page = 3;
    let mut session = start_setup(config, &receiver);
    session.wait_until(|_, ui| ui.listening && ui.ready);
    session
}

#[test]
fn playback_test_excludes_other_shortcuts_and_custom_mappings() {
    let mut config = Config::default();
    for (id, key) in [
        (FunctionId::MediaPlayPause, 0x77),
        (FunctionId::MediaNext, 0x78),
    ] {
        let binding = config.functions.get_mut(&id).unwrap();
        binding.enabled = true;
        binding.shortcuts = vec![Shortcut::keyboard(Default::default(), key)];
    }
    config.custom_mappings.push(CustomMapping {
        id: 1,
        name: "Editor".into(),
        enabled: true,
        shortcuts: vec![Shortcut::keyboard(Default::default(), 0x79)],
        output: MappingOutput::Keyboard {
            usage: 5,
            modifiers: 0,
        },
        groups: Default::default(),
    });
    let mut session = resume_playback_test(config);
    for (key, total, hits) in [
        (0x78, 1, 0),
        (0x79, 2, 0),
        (0x77, 3, 1),
        (0x78, 4, 1),
        (0x77, 5, 2),
    ] {
        session.handle.update(false, move |controller, _| {
            controller.runtime.headless_press_key(key).unwrap();
        });
        session.settle();
        assert_eq!(session.handle.read(|_, ui| ui.input_count), total);
        let expected = if hits == 0 {
            crate::i18n::tr("en", "wizard.input.waiting")
        } else {
            crate::i18n::tr_count("en", "wizard.input.count", hits)
        };
        assert_eq!(
            session
                .app
                .screen()
                .match_texts("id:wizard-input-count")
                .unwrap()
                .join(""),
            expected
        );
    }
}

#[test]
fn resumed_playback_test_shows_the_saved_keys_and_where_to_try_them() {
    let mut config = super::scopes::scope_config();
    config
        .foreground_app_rules
        .toggle_scope(FunctionId::MediaPlayPause, "work");
    let binding = config
        .functions
        .get_mut(&FunctionId::MediaPlayPause)
        .unwrap();
    binding.enabled = true;
    binding.shortcuts = vec![
        Shortcut::keyboard(Default::default(), 0x77),
        Shortcut::keyboard(Default::default(), 0x78),
    ];
    let session = resume_playback_test(config);
    let keys = session
        .app
        .screen()
        .match_texts("id:wizard-keys")
        .unwrap()
        .join("");
    for label in ["F8", "F9", "Work"] {
        assert!(keys.contains(label), "{keys}");
    }
    assert_eq!(session.app.screen().matches("id:test-receiver"), Ok(false));
    assert_eq!(
        session
            .app
            .screen()
            .matches("id:wizard-keys >> role:button"),
        Ok(false)
    );
    assert_eq!(
        session
            .app
            .screen()
            .match_texts("id:wizard-input-count")
            .unwrap()
            .join(""),
        crate::i18n::tr("en", "wizard.input.scoped")
    );
}

#[test]
fn saved_shortcut_pages_resume_without_replacing_or_enabling_a_disabled_shortcut() {
    for page in [0, 1] {
        let receiver = Receiver::new();
        let mut config = Config::default();
        config.wizard.page = page;
        config
            .functions
            .get_mut(&FunctionId::MediaPlayPause)
            .unwrap()
            .shortcuts = vec![Shortcut::keyboard(Default::default(), 0x77)];
        let original = config.functions.clone();
        let mut session = start_setup(config, &receiver);
        assert_eq!(
            session
                .app
                .screen()
                .matches("id:binding-enabled-media.play-pause"),
            Ok(true)
        );
        assert_eq!(session.app.screen().matches("id:wizard-lost"), Ok(true));
        assert!(!session.app.screen().enabled("id:wizard-next").unwrap());
        session.app.press("id:wizard-back").unwrap();
        session.app.press("id:device-tablet").unwrap();
        session.settle();
        receiver.connected();
        session.wait_until(|_, ui| ui.receiver_next_allowed);
        session.app.press("id:wizard-next").unwrap();
        session.app.press("id:wizard-next").unwrap();
        assert_eq!(
            session.app.screen().matches("id:wizard-no-shortcut"),
            Ok(true)
        );
        receiver.state.lock().unwrap().ready = false;
        session.wait_until(|_, ui| !ui.ready);
        assert!(!session.app.screen().enabled("id:test-receiver").unwrap());
        session.app.press("id:wizard-reconnect").unwrap();
        session.settle();
        assert_eq!(session.handle.read(|_, ui| ui.wizard_page), 2);
        session.app.press("id:wizard-skip").unwrap();
        session.settle();
        let saved = Config::load(&session.path().join("config.json")).unwrap();
        assert!(saved.wizard.dismissed);
        assert_eq!(saved.functions, original);
    }
}
