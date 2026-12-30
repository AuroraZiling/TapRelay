use crate::{
    config::WizardStep,
    presenter::{action::Action, presentation::FunctionBindingRow},
    runtime::commands::BindingCommand,
    ui::context::{UiCommand, UiContext},
};
use nsh_core::prelude::*;
use taprelay_core::function::FunctionId;
use taprelay_ui::{
    Button, CaptureButton, Card, PageScroll, StatusIndicator, StatusTone, adaptive_color,
    empty_state,
    typography::{BODY, DESCRIPTION, TITLE},
};

const PLAY_PAUSE: FunctionId = FunctionId::MediaPlayPause;

pub fn render_wizard(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let step = computed(move || ui.with(|u| WizardStep::from_page(u.wizard_page)));
    let locale = computed(move || ui.with(|u| u.locale.clone()));
    let ctx = ctx.clone();
    dynamic(move || {
        let current = step.get();
        let _locale = locale.get();
        untracked(|| render_step(&ctx, current))
    })
    .into_element()
}

fn render_step(ctx: &UiContext, step: WizardStep) -> View {
    let ui = ctx.ui;
    let (number, title) = match step {
        WizardStep::Receiver => (1, "wizard.receiver"),
        WizardStep::Shortcut => (2, "wizard.bindings"),
        WizardStep::Test => (3, "wizard.test"),
    };
    let progress = view()
        .w_full()
        .h(rems(0.25))
        .flex_shrink_0()
        .rounded_full()
        .bg(adaptive_color(|p| p.muted))
        .child(
            view()
                .h_full()
                .w(relative(number as f32 / 3.0))
                .rounded_full()
                .bg(adaptive_color(|p| p.primary)),
        );
    let mut heading = view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(0.75))
        .flex_shrink_0()
        .child(
            text(ctx.tr(title))
                .role(AccessibilityRole::Header)
                .accessibility_level(1u32)
                .text_size(TITLE)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(adaptive_color(|p| p.foreground)),
        );
    if step == WizardStep::Receiver {
        heading = heading
            .child(super::render_bluetooth_status(ctx))
            .child(view().flex_1())
            .children(super::render_receiver_actions(ctx));
    }

    let mut page = view()
        .w_full()
        .flex_1()
        .min_h(px(0.0))
        .px(rems(1.5))
        .py(rems(1.25))
        .gap(rems(1.0))
        .child(progress);
    let mut content = view().w_full().flex_1().min_h(px(0.0));
    if step == WizardStep::Receiver {
        content = content.gap(rems(1.0)).child(
            view()
                .w_full()
                .gap(rems(0.5))
                .flex_shrink_0()
                .child(heading)
                .child(super::render_receiver_description(ctx)),
        );
    } else {
        content = content.gap(rems(0.375)).child(heading);
        if cfg!(target_os = "macos") {
            let ctx_perm = ctx.clone();
            content = content.child(when(super::needs_permission_alert(ctx), move || {
                super::render_admin_alert(&ctx_perm)
            }));
        }
    }
    let row = computed(move || {
        ui.with(|u| {
            u.binding
                .rows
                .iter()
                .find(|r| r.id == PLAY_PAUSE.stable_id())
                .cloned()
                .unwrap_or_default()
        })
    });
    let body = match step {
        WizardStep::Receiver => super::devices::render_devices_full_width(ctx),
        WizardStep::Shortcut => render_shortcut(ctx, row),
        WizardStep::Test => render_test(ctx, row),
    };
    page = page.child(content.child(body));
    if cfg!(windows) && step == WizardStep::Test {
        let ctx_perm = ctx.clone();
        let show = super::needs_permission_alert(ctx);
        page = page.child(when(
            move || show.get() && row.with(|r| r.enabled && !r.shortcuts.is_empty()),
            move || super::render_admin_alert(&ctx_perm),
        ));
    }
    page.child(render_footer(ctx, step, row))
}

fn playback_row(ctx: &UiContext, row: Memo<FunctionBindingRow>) -> View {
    let ctx = ctx.clone();
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(1.5))
        .child(
            view()
                .w(relative(1.0 / 3.0))
                .flex_shrink_0()
                .gap(rems(0.25))
                .child(
                    text(move || row.with(|r| r.label.clone()))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(BODY)
                        .text_color(adaptive_color(|p| p.foreground)),
                )
                .child(
                    text(move || row.with(|r| ctx.tr_object("wizard.scope", &r.scope_label)))
                        .text_size(DESCRIPTION)
                        .text_color(adaptive_color(|p| p.muted_foreground))
                        .truncate(),
                ),
        )
}

fn render_shortcut(ctx: &UiContext, row: Memo<FunctionBindingRow>) -> AnyElement {
    let recording = ctx.recording;
    let ui = ctx.ui;
    let has_shortcut = computed(move || row.with(|r| !r.shortcuts.is_empty()));
    let enabled = computed(move || row.with(|r| r.enabled));
    let busy =
        computed(move || recording.get() || row.with(|r| r.pending) || ui.with(|u| u.groups.busy));
    let ctx_toggle = ctx.clone();
    let toggle = when(has_shortcut, move || {
        let press = ctx_toggle.clone();
        super::bindings::styled_switch(
            format!("binding-enabled-{}", PLAY_PAUSE.stable_id()),
            enabled,
            busy,
            move || Some(SharedString::from(row.with(|r| r.label.clone()))),
            move |enabled| {
                press.dispatch(UiCommand::Binding(BindingCommand::SetFunctionEnabled {
                    id: PLAY_PAUSE,
                    enabled,
                }));
            },
        )
    });
    let ctx_help = ctx.clone();
    let ctx_lost = ctx.clone();
    let lost = computed(move || ui.with(|u| !u.receiver_next_allowed));
    view()
        .flex_1()
        .min_h(px(0.0))
        .gap(rems(0.75))
        .child(
            text(move || {
                ctx_help.tr(if !has_shortcut.get() {
                    "wizard.record"
                } else if enabled.get() {
                    "wizard.recorded"
                } else {
                    "wizard.disabled"
                })
            })
            .text_size(DESCRIPTION)
            .text_color(adaptive_color(|p| p.muted_foreground)),
        )
        .child(
            Card::new().test_id("wizard-shortcut").child(
                playback_row(ctx, row)
                    .child(super::bindings::render_shortcuts(ctx, PLAY_PAUSE))
                    .child(toggle),
            ),
        )
        .child(when(lost, move || {
            text(ctx_lost.tr("wizard.lost"))
                .test_id("wizard-lost")
                .text_size(DESCRIPTION)
                .text_color(adaptive_color(|p| p.foreground))
        }))
        .into_element()
}

fn render_test(ctx: &UiContext, row: Memo<FunctionBindingRow>) -> AnyElement {
    let ui = ctx.ui;
    let ready = computed(move || ui.with(|u| u.receiver_next_allowed && u.ready));
    let active = computed(move || row.with(|r| r.enabled && !r.shortcuts.is_empty()));
    let paused = computed(move || ui.with(|u| !u.listening));
    let initial = ui.with_untracked(|u| u.play_pause_count);
    let hits = computed(move || ui.with(|u| u.play_pause_count.saturating_sub(initial)));
    let assignments = ctx.scope_assignments;
    let ctx_count = ctx.clone();
    let status = computed(move || {
        SharedString::from(if paused.get() {
            ctx_count.tr("receiver.listening_paused")
        } else if hits.get() > 0 {
            ctx_count.tr_count("wizard.input.count", hits.get() as usize)
        } else if assignments.with(|scopes| scopes.contains_key(&PLAY_PAUSE)) {
            ctx_count.tr("wizard.input.scoped")
        } else {
            ctx_count.tr("wizard.input.waiting")
        })
    });
    let ctx_help = ctx.clone();
    let ctx_keys = ctx.clone();
    let ctx_resume = ctx.clone();
    let ctx_lost = ctx.clone();
    let ctx_test = ctx.clone();
    let prompt = computed(move || {
        if !ready.get() {
            ctx_help.tr("wizard.lost")
        } else {
            let key = if !active.get() {
                "wizard.play_manual"
            } else if paused.get() {
                "wizard.play_paused"
            } else {
                "wizard.play"
            };
            ctx_help.tr_device(key, &ui.with(|u| u.device_name.clone()))
        }
    });
    let shortcuts = when(active, move || {
        let ctx_resume = ctx_resume.clone();
        let keys = playback_row(&ctx_keys, row)
            .test_id("wizard-keys")
            .child(dynamic(move || {
                row.with(|r| {
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .items_center()
                        .flex_wrap()
                        .gap(rems(0.5))
                        .children(
                            r.shortcuts
                                .iter()
                                .map(|s| CaptureButton::read_only(&s.keys)),
                        )
                })
            }))
            .child(when(ready, move || {
                let ctx_resume = ctx_resume.clone();
                let tone = move || {
                    if !paused.get() && hits.get() > 0 {
                        StatusTone::Connected
                    } else {
                        StatusTone::Neutral
                    }
                };
                view()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.75))
                    .child(StatusIndicator::new(tone, status).test_id("wizard-input-count"))
                    .child(when(paused, move || {
                        wizard_button(
                            &ctx_resume,
                            Button::secondary(),
                            "listen",
                            "listening.start",
                            Action::Listen,
                        )
                        .disabled(move || ui.with(|u| u.problem_busy))
                    }))
            }));
        Card::new().child(keys)
    })
    .otherwise(move || {
        empty_state()
            .gap(rems(0.75))
            .child(
                text(ctx_test.tr("wizard.no_shortcut"))
                    .test_id("wizard-no-shortcut")
                    .text_size(DESCRIPTION)
                    .text_color(adaptive_color(|p| p.foreground)),
            )
            .child(
                wizard_button(
                    &ctx_test,
                    Button::secondary(),
                    "test-receiver",
                    "wizard.manual",
                    Action::Test,
                )
                .disabled(move || !ready.get()),
            )
    });

    PageScroll::new()
        .test_id("wizard-test")
        .padding(px(0.0))
        .gap(rems(0.75))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(rems(0.75))
                .child(
                    text(move || prompt.get())
                        .flex_1()
                        .text_size(DESCRIPTION)
                        .text_color(adaptive_color(|p| p.muted_foreground)),
                )
                .child(when(
                    move || !ready.get(),
                    move || {
                        wizard_button(
                            &ctx_lost,
                            Button::secondary(),
                            "wizard-reconnect",
                            "wizard.receiver",
                            Action::Wizard,
                        )
                    },
                )),
        )
        .child(shortcuts)
        .into_element()
}

fn wizard_button(
    ctx: &UiContext,
    button: Button,
    id: &'static str,
    key: &'static str,
    action: Action,
) -> Button {
    let title = SharedString::from(ctx.tr(key));
    let ctx = ctx.clone();
    button
        .test_id(id)
        .label(title.clone())
        .accessibility_label(title)
        .on_press(move || ctx.dispatch(UiCommand::App(action, String::new())))
}

fn render_footer(ctx: &UiContext, step: WizardStep, row: Memo<FunctionBindingRow>) -> View {
    let ui = ctx.ui;
    let recording = ctx.recording;
    let busy = computed(move || {
        recording.get() || (step == WizardStep::Shortcut && ui.with(|u| u.problem_busy))
    });
    let back = match step {
        WizardStep::Receiver => wizard_button(
            ctx,
            Button::ghost(),
            "wizard-skip",
            "common.skip",
            Action::WizardFinish,
        ),
        _ => wizard_button(
            ctx,
            Button::secondary(),
            "wizard-back",
            "common.previous_step",
            Action::WizardBack,
        )
        .disabled(busy),
    };
    let next = if step == WizardStep::Test {
        wizard_button(
            ctx,
            Button::primary(),
            "wizard-next",
            "common.finish",
            Action::WizardFinish,
        )
        .into_element()
    } else {
        let ctx_next = ctx.clone();
        let later = computed(move || {
            step == WizardStep::Shortcut && row.with(|r| !r.enabled || r.shortcuts.is_empty())
        });
        dynamic(move || {
            let (button, label) = if later.get() {
                (Button::secondary(), "wizard.later")
            } else {
                (Button::primary(), "common.next_step")
            };
            untracked(|| {
                wizard_button(&ctx_next, button, "wizard-next", label, Action::WizardNext)
                    .disabled(move || busy.get() || ui.with(|u| !u.receiver_next_allowed))
            })
        })
        .into_element()
    };
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(0.75))
        .flex_shrink_0()
        .child(back)
        .child(view().flex_1())
        .child(next)
}
