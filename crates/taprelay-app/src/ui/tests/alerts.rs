use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

use nsh_core::{
    element::{Component, NoEvent, Scope},
    geometry::{Size, px},
    prelude::*,
};
use nsh_engine::{Clock, EngineConfig, Idiom, Os};
use nsh_testing::Headless;
use taprelay_ui::{ActionAlert, AlertTone, Button, IconName};

use super::support::{FocusObserver, open};

#[test]
fn alert_retry_respects_disabled_state_and_accepts_pointer_and_keyboard() {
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
            ui.mode = 2;
            ui.page = 0;
            ui.problem = "Connection failed".into();
            ui.problem_busy = busy;
            ui.problem_retry_allowed = true;
        });
        session.app.run_for(Duration::ZERO).unwrap();

        let retry_node = session
            .app
            .screen()
            .accessibility(Some("id:overview-retry"))
            .unwrap()
            .unwrap();
        assert_eq!(retry_node.disabled, busy);

        if busy {
            assert!(session.app.press("id:overview-retry").is_err());
        } else if keyboard {
            focus.tab_to(&mut session.app, "overview-retry", 16);
            session.app.press_key("enter").unwrap();
        } else {
            session.app.press("id:overview-retry").unwrap();
        }

        assert_eq!(
            session.handle.read(|controller, _| controller.started) == started,
            busy
        );
    }
}

#[derive(Clone, Default)]
struct AlertHarnessProps {
    actions: Option<Arc<AtomicUsize>>,
    closes: Option<Arc<AtomicUsize>>,
}

impl PartialEq for AlertHarnessProps {
    fn eq(&self, other: &Self) -> bool {
        match (&self.actions, &other.actions) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl nsh_core::element::Props for AlertHarnessProps {
    fn spec(_: &mut nsh_core::element::TsTypes) -> Vec<nsh_core::element::PropSpec> {
        Vec::new()
    }

    fn initial() -> Self {
        Self::default()
    }

    fn set(
        &mut self,
        _: &str,
        _: Option<nsh_core::element::AnyValue>,
    ) -> Result<bool, nsh_core::element::PropError> {
        Ok(false)
    }

    fn set_slot(&mut self, _: &str, _: Option<nsh_core::element::Slot>) -> bool {
        false
    }

    fn set_children(&mut self, _: nsh_core::element::Children) -> bool {
        false
    }
}

struct InteractiveAlertHarness;

impl Component for InteractiveAlertHarness {
    type Props = AlertHarnessProps;
    type Event = NoEvent;

    fn view(props: Self::Props, _cx: Scope<NoEvent>) -> impl IntoElement {
        taprelay_ui::install_theme();
        let actions = props.actions.unwrap_or_default();
        let closes = props.closes.unwrap_or_default();

        let tone = signal(AlertTone::Warning);
        let disabled = signal(true);
        let hidden = signal(false);

        let actions_reset = actions.clone();
        let closes_reset = closes.clone();

        view()
            .w_full()
            .h_full()
            .p(rems(1.0))
            .gap(rems(0.75))
            .child(
                view()
                    .flex_row()
                    .gap(rems(0.5))
                    .child(
                        view()
                            .test_id("reset-warning")
                            .w(px(24.0))
                            .h(px(24.0))
                            .focusable(false)
                            .on_press({
                                let actions_reset = actions_reset.clone();
                                let closes_reset = closes_reset.clone();
                                move || {
                                    actions_reset.store(0, Ordering::Relaxed);
                                    closes_reset.store(0, Ordering::Relaxed);
                                    tone.set(AlertTone::Warning);
                                    disabled.set(true);
                                    hidden.set(false);
                                }
                            }),
                    )
                    .child(
                        view()
                            .test_id("reset-default")
                            .w(px(24.0))
                            .h(px(24.0))
                            .focusable(false)
                            .on_press(move || {
                                actions_reset.store(0, Ordering::Relaxed);
                                closes_reset.store(0, Ordering::Relaxed);
                                tone.set(AlertTone::Default);
                                disabled.set(true);
                                hidden.set(false);
                            }),
                    )
                    .child(
                        view()
                            .test_id("enable-action")
                            .w(px(24.0))
                            .h(px(24.0))
                            .focusable(false)
                            .on_press(move || disabled.set(false)),
                    ),
            )
            .child(when(
                move || !hidden.get(),
                move || {
                    let current_tone = tone.get();
                    let actions_press = actions.clone();
                    let closes_press = closes.clone();
                    ActionAlert::new("Connection failed. Please retry. 请重试。")
                        .tone(current_tone)
                        .title("Connection")
                        .icon(IconName::Bluetooth)
                        .test_id("alert")
                        .close_accessibility_label("Close alert")
                        .action(
                            Button::ghost()
                                .test_id("action")
                                .label("Retry")
                                .accessibility_label("Retry")
                                .disabled(disabled)
                                .on_press(move || {
                                    actions_press.fetch_add(1, Ordering::Relaxed);
                                }),
                        )
                        .on_close(move || {
                            closes_press.fetch_add(1, Ordering::Relaxed);
                            hidden.set(true);
                        })
                },
            ))
    }
}

#[test]
fn action_and_close_remain_independent_in_normal_and_banner_modes() {
    let actions = Arc::new(AtomicUsize::new(0));
    let closes = Arc::new(AtomicUsize::new(0));
    let actions_prop = actions.clone();
    let closes_prop = closes.clone();

    let root =
        nsh_testing::windowed_root_with::<InteractiveAlertHarness>(move || AlertHarnessProps {
            actions: Some(actions_prop.clone()),
            closes: Some(closes_prop.clone()),
        })
        .tokens(taprelay_ui::theme_tokens());

    let mut config = EngineConfig::new(root);
    config.viewport = Size::new(px(640.0), px(800.0));
    config.clock = Clock::manual(SystemTime::UNIX_EPOCH);
    config.environment.os = if cfg!(target_os = "macos") {
        Os::MacOs
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    };
    config.environment.idiom = Idiom::Desktop;
    config.environment.keyboard_cues = Some(true);

    let mut app = Headless::start(config).unwrap();
    app.first_render().unwrap();
    app.pause_clock().unwrap();
    let focus = FocusObserver::install(&mut app);

    for reset_btn in ["id:reset-warning", "id:reset-default"] {
        app.press(reset_btn).unwrap();
        assert!(app.press("id:action").is_err());
        assert_eq!(actions.load(Ordering::Relaxed), 0);

        app.press("id:enable-action").unwrap();
        app.press("id:action").unwrap();
        assert_eq!(actions.load(Ordering::Relaxed), 1);

        focus.tab_to(&mut app, "action", 4);
        app.press_key("enter").unwrap();
        assert_eq!(actions.load(Ordering::Relaxed), 2);
        assert_eq!(closes.load(Ordering::Relaxed), 0);

        app.press_key("tab").unwrap();
        let close_node = app
            .screen()
            .accessibility(Some("role:button[Close alert]"))
            .unwrap()
            .unwrap();
        assert_eq!(close_node.label.as_deref(), Some("Close alert"));

        app.press_key("enter").unwrap();
        assert_eq!(closes.load(Ordering::Relaxed), 1);
        assert_eq!(app.screen().matches("id:alert"), Ok(false));
        assert_eq!(app.screen().matches("id:action"), Ok(false));
    }
}
