use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use crate::{presenter::presentation::BindingRow, runtime::TestStatus};
use nsh_core::{
    MountItem,
    animation::{AnimationOp, Driver},
    geometry::px,
};

use super::support::{FocusObserver, open};

#[test]
fn overview_opens_the_missing_setup_step_and_returns_from_custom_shortcuts() {
    let mut session = open();
    session.settle();
    session.app.press("id:choose-device").unwrap();
    session.app.wait_for("id:receiver-settings").unwrap();
    session.app.press("id:0-0").unwrap();
    session.app.press("id:manage-bindings").unwrap();
    session.settle();
    session.app.press("id:custom-mappings").unwrap();
    session.app.wait_for("id:mapping-create").unwrap();
    session.app.press("id:mappings-back").unwrap();
    session
        .app
        .wait_for("id:binding-enabled-media.play-pause")
        .unwrap();
}

#[test]
fn overview_exposes_the_action_scope_and_actual_passthrough_exit_shortcut() {
    use taprelay_core::function::{FunctionId, Shortcut};
    let mut config = super::scopes::scope_config();
    config.options.language = crate::config::Language::from_name("en").unwrap();
    config.wizard.dismissed = true;
    for (id, key) in [
        (FunctionId::MediaPlayPause, 0x77),
        (FunctionId::AppTogglePassthrough, 0x78),
    ] {
        let f = config.functions.get_mut(&id).unwrap();
        f.enabled = true;
        f.shortcuts = vec![Shortcut::keyboard(Default::default(), key)];
    }
    config
        .foreground_app_rules
        .assignments
        .insert(FunctionId::MediaPlayPause, ["work".into()].into());
    let mut session = super::support::open_with_config(900., 500., config, None);
    session.settle();
    let keys = session
        .app
        .screen()
        .match_texts("id:overview-shortcuts")
        .unwrap()
        .join(" ");
    for expected in ["F8", "Play", "Work", "This computer"] {
        assert!(keys.contains(expected), "{keys}");
    }
    let work_pos = keys.find("Work").unwrap();
    let local_pos = keys.find("This computer").unwrap();
    assert!(work_pos < local_pos, "{keys}");
    assert_eq!(session.app.screen().matches("id:choose-device"), Ok(true));
    session.handle.with(|ctx| ctx.set_auto_pump(false));
    session
        .handle
        .update(false, |_, ui| ui.device_selected = true);
    session.app.run_for(Duration::ZERO).unwrap();
    assert_eq!(session.app.screen().matches("id:choose-device"), Ok(false));
    session.handle.update(false, |_, ui| ui.passthrough = true);
    session.app.run_for(Duration::ZERO).unwrap();
    let exit = session
        .app
        .screen()
        .match_texts("id:exit-passthrough")
        .unwrap()
        .join(" ");
    assert!(exit.contains("F9") && !exit.contains("F8"), "{exit}");
    session.handle.update(false, |_, ui| ui.passthrough = false);
    session.app.run_for(Duration::ZERO).unwrap();
    assert!(!session.app.screen().matches("id:exit-passthrough").unwrap());
}

#[test]
fn receiver_retry_respects_disabled_state_and_accepts_pointer_and_keyboard() {
    let mut session = open();
    session.settle();
    session.app.pause_clock().unwrap();
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();
    let focus = FocusObserver::install(&mut session.app);

    for (busy, keyboard) in [(true, false), (false, false), (false, true)] {
        let started = Instant::now() - Duration::from_secs(3);
        session.handle.update(false, move |controller, ui| {
            controller.started = started;
            ui.device_selected = true;
            ui.ready = false;
            ui.state_color = 2;
            ui.problem_busy = busy;
        });
        session.app.run_for(Duration::ZERO).unwrap();

        let retry_node = session
            .app
            .screen()
            .accessibility(Some("id:retry-receiver"))
            .unwrap()
            .unwrap();
        let expected_label = session.handle.with(|ctx| ctx.tr("common.retry"));
        assert_eq!(retry_node.label.as_deref(), Some(expected_label.as_str()));
        assert_eq!(retry_node.disabled, busy);

        if busy {
            assert!(session.app.press("id:retry-receiver").is_err());
        } else if keyboard {
            focus.tab_to(&mut session.app, "retry-receiver", 16);
            session.app.press_key("enter").unwrap();
        } else {
            session.app.press("id:retry-receiver").unwrap();
        }

        assert_eq!(
            session.handle.read(|controller, _| controller.started) == started,
            busy
        );
    }
}

#[test]
fn overview_listener_control_tracks_runtime_and_rejects_testing_without_receiver() {
    let mut session = open();

    for listening in [true, false] {
        session.app.press("id:listen").unwrap();
        session.settle();

        assert_eq!(
            session
                .handle
                .read(|controller, _| controller.runtime.listening),
            listening
        );
        let expected_label = session.handle.with(move |ctx| {
            ctx.tr(if listening {
                "listening.stop"
            } else {
                "listening.start"
            })
        });
        assert_eq!(
            session
                .app
                .screen()
                .accessibility(Some("id:listen"))
                .unwrap()
                .unwrap()
                .label
                .as_deref(),
            Some(expected_label.as_str())
        );

        let test_btn = session
            .app
            .screen()
            .accessibility(Some("id:test-receiver"))
            .unwrap()
            .unwrap();
        assert!(test_btn.disabled);
        assert!(session.app.press("id:test-receiver").is_err());
        assert!(matches!(
            session
                .handle
                .read(|controller, _| controller.runtime.test.clone()),
            TestStatus::Idle
        ));
        session.settle();
        assert!(matches!(
            session
                .handle
                .read(|controller, _| controller.runtime.test.clone()),
            TestStatus::Idle
        ));
    }
}

#[test]
fn overview_scrolls_to_last_shortcut_and_opens_binding_settings() {
    let mut session = open();
    session.app.pause_clock().unwrap();
    session.handle.with(|ctx| ctx.set_auto_pump(false));
    session.handle.update(false, |_, ui| {
        ui.elevated = true;
        ui.input_permissions_ready = true;
        ui.bindings = (0..60)
            .map(|index| BindingRow {
                id: format!("custom-{index}"),
                keys: vec!["Ctrl".into(), "Shift".into(), format!("Shortcut {index}")],
                text: format!("Ctrl + Shift + Shortcut {index}"),
                function_name: format!("Action {index}"),
                enabled: true,
                ..Default::default()
            })
            .collect();
    });
    session.app.run_for(Duration::ZERO).unwrap();

    let first = "id:summary-Action 0-Ctrl + Shift + Shortcut 0";
    let last = "id:summary-Action 59-Ctrl + Shift + Shortcut 59";
    let region = "id:overview-shortcuts";
    let window_height = session.handle.read(|_, ui| ui.geometry.height);
    let shows = |app: &nsh_testing::Headless, selector: &str| {
        let viewport = app.screen().layout(region).unwrap().unwrap().bounds;
        let item = app.screen().layout(selector).unwrap().unwrap().bounds;
        let top = item.origin.y.0;
        let bottom = top + item.size.height.0;
        let view_top = viewport.origin.y.0.max(0.0);
        let view_bottom = (viewport.origin.y.0 + viewport.size.height.0).min(window_height);
        top >= view_top - 0.5 && bottom <= view_bottom + 0.5
    };
    assert!(shows(&session.app, first));
    assert!(!shows(&session.app, last));

    let viewport = session.app.screen().layout(region).unwrap().unwrap().bounds;
    let last_bounds = session.app.screen().layout(last).unwrap().unwrap().bounds;
    let view_bottom = (viewport.origin.y.0 + viewport.size.height.0).min(window_height);
    let distance = last_bounds.origin.y.0 + last_bounds.size.height.0 - view_bottom + 1.0;
    session.app.scroll(region, px(distance)).unwrap();
    let viewport_after = session.app.screen().layout(region).unwrap().unwrap();
    let last_after = session.app.screen().layout(last).unwrap().unwrap();
    assert!(
        shows(&session.app, last),
        "last shortcut must scroll into view: region {viewport_after:?}, last {last_after:?}"
    );
    assert!(!shows(&session.app, first));

    session.app.press("id:manage-bindings").unwrap();
    assert_eq!(session.handle.read(|_, ui| ui.page), 1);
}

#[test]
fn homepage_ripple_tracks_inputs_and_clears_when_page_is_hidden() {
    let mut session = open();
    session.app.pause_clock().unwrap();
    let ripple_starts = Arc::new(AtomicUsize::new(0));
    let ripple_clears = Arc::new(AtomicUsize::new(0));
    let starts_obs = ripple_starts.clone();
    let clears_obs = ripple_clears.clone();

    session.app.observe(move |_, batch| {
        for item in &batch.items {
            if let MountItem::Animation(op) = item {
                match op {
                    AnimationOp::Start {
                        driver:
                            Driver::Timing {
                                to, duration_ms, ..
                            },
                        ..
                    } if (*to - 1.0).abs() < f32::EPSILON
                        && (*duration_ms - 800.0).abs() < f32::EPSILON =>
                    {
                        starts_obs.fetch_add(1, Ordering::Relaxed);
                    }
                    AnimationOp::Set { value, .. } if (*value - 1.0).abs() < f32::EPSILON => {
                        clears_obs.fetch_add(1, Ordering::Relaxed);
                    }
                    _ => {}
                }
            }
        }
    });

    session.handle.update(false, |_, ui| {
        ui.page = 0;
    });
    session.app.run_for(Duration::ZERO).unwrap();

    ripple_starts.store(0, Ordering::Relaxed);
    session.handle.update(false, |_, ui| {
        ui.input_count += 1;
    });
    session.app.run_for(Duration::ZERO).unwrap();
    assert_eq!(ripple_starts.load(Ordering::Relaxed), 1);

    ripple_clears.store(0, Ordering::Relaxed);
    session.handle.update(false, |_, ui| {
        ui.page = 1;
    });
    session.app.run_for(Duration::ZERO).unwrap();
    assert!(ripple_clears.load(Ordering::Relaxed) >= taprelay_ui::MAX_RIPPLE_RINGS);

    ripple_starts.store(0, Ordering::Relaxed);
    session.handle.update(false, |_, ui| {
        ui.input_count += 10;
        ui.page = 0;
    });
    session.app.run_for(Duration::ZERO).unwrap();
    assert_eq!(ripple_starts.load(Ordering::Relaxed), 0);

    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();
    ripple_starts.store(0, Ordering::Relaxed);
    session.handle.update(false, |_, ui| {
        ui.input_count += 1;
    });
    session.app.run_for(Duration::ZERO).unwrap();
    assert_eq!(ripple_starts.load(Ordering::Relaxed), 0);
}

#[test]
fn overview_shortcut_rows_navigate_to_builtin_bindings_or_custom_mappings() {
    use taprelay_core::{
        function::{FunctionId, ModifierSet, PrimaryInput, Shortcut},
        mapping::{CustomMapping, MappingOutput},
    };

    let mut config = crate::config::Config::default();
    config.options.language = crate::config::Language::from_name("en").unwrap();
    config.wizard.dismissed = true;
    let play_pause = config
        .functions
        .get_mut(&FunctionId::MediaPlayPause)
        .unwrap();
    play_pause.enabled = true;
    play_pause.shortcuts = vec![Shortcut::keyboard(ModifierSet::empty(), 0x77)];
    config.custom_mappings.push(CustomMapping {
        id: 1,
        name: "Speed".to_owned(),
        enabled: true,
        shortcuts: vec![Shortcut::new(
            ModifierSet::empty(),
            PrimaryInput::Keyboard { key: 0x70 },
        )],
        output: MappingOutput::Keyboard {
            usage: 0x04,
            modifiers: 0,
        },
        groups: Default::default(),
    });

    let mut session = super::support::open_with_config(900., 500., config, None);
    session.settle();

    let (builtin_selector, custom_selector) = session.handle.read(|_, ui| {
        let builtin = ui
            .bindings
            .iter()
            .find(|r| !r.id.starts_with("mapping-"))
            .expect("built-in overview row must exist");
        let custom = ui
            .bindings
            .iter()
            .find(|r| r.id.starts_with("mapping-"))
            .expect("custom mapping overview row must exist");
        (
            format!("id:summary-{}-{}", builtin.function_name, builtin.text),
            format!("id:summary-{}-{}", custom.function_name, custom.text),
        )
    });

    session.app.press(&builtin_selector).unwrap();
    session.settle();
    assert_eq!(
        session.handle.read(|_, ui| (ui.page, ui.mapping.open)),
        (1, false)
    );

    session.app.press("id:0-0").unwrap();
    session.settle();
    session.app.press(&custom_selector).unwrap();
    session.settle();
    assert_eq!(
        session.handle.read(|_, ui| (ui.page, ui.mapping.open)),
        (1, true)
    );
}
