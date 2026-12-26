use crate::presenter::{action::Action, presentation::CheckRow};
use nsh_core::prelude::*;
use taprelay_ui::{
    ActionAlert, Button, Card, IconName, PageScroll, adaptive_color, icon,
    typography::{BODY, DESCRIPTION, TITLE},
};

use crate::ui::context::{UiCommand, UiContext};

pub fn render_environment(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let is_fatal = computed(move || ui.with(|u| u.mode == 3));
    let not_fatal = computed(move || ui.with(|u| u.mode != 3));
    let checks = computed(move || {
        ui.with(|u| {
            u.checks
                .iter()
                .cloned()
                .enumerate()
                .collect::<Vec<(usize, CheckRow)>>()
        })
    });
    let problem = computed(move || ui.with(|u| u.problem.clone()));
    let has_problem = computed(move || ui.with(|u| !u.problem.is_empty()));
    let retry_disabled =
        computed(move || ui.with(|u| u.busy || u.problem_busy || !u.problem_retry_allowed));

    let ctx_heading = ctx.clone();
    let ctx_desc = ctx.clone();
    let header_block = view()
        .w_full()
        .gap(rems(0.25))
        .child(
            text(move || {
                ctx_heading.tr(if is_fatal.get() {
                    "startup.error"
                } else {
                    "startup.preparing"
                })
            })
            .role(AccessibilityRole::Header)
            .accessibility_level(1u32)
            .text_size(TITLE)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(adaptive_color(|p| p.foreground)),
        )
        .child(
            text(move || ctx_desc.tr("startup.description"))
                .text_size(DESCRIPTION)
                .text_color(adaptive_color(|p| p.muted_foreground)),
        );

    let ctx_rows = ctx.clone();
    let checks_panel = Card::new()
        .test_id("environment-checks")
        .gap(rems(0.75))
        .child(each(
            move || checks.get(),
            |(index, _)| *index,
            move |entry, _| {
                let index = entry.with_untracked(|(idx, _)| *idx);
                let row_id = format!("environment-check-{index}");
                let state_code = computed(move || entry.with(|(_, r)| r.state));
                let title_text = computed(move || entry.with(|(_, r)| r.title.clone()));
                let ctx_state = ctx_rows.clone();

                let status_icon = dynamic(move || {
                    let code = state_code.get();
                    untracked(move || {
                        let (ic, color, spin) = match code {
                            1 => (
                                IconName::Loader,
                                adaptive_color(|p| p.muted_foreground),
                                true,
                            ),
                            2 => (IconName::Check, adaptive_color(|p| p.success), false),
                            3 => (IconName::CircleAlert, adaptive_color(|p| p.danger), false),
                            _ => (
                                IconName::Minus,
                                adaptive_color(|p| p.muted_foreground),
                                false,
                            ),
                        };
                        icon(ic)
                            .size(rems(1.0))
                            .color(color)
                            .spin(spin)
                            .into_element()
                    })
                });

                view()
                    .test_id(&row_id)
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.75))
                    .child(status_icon)
                    .child(
                        text(move || title_text.get())
                            .flex_1()
                            .text_size(BODY)
                            .text_color(adaptive_color(|p| p.foreground)),
                    )
                    .child(
                        text(move || {
                            let key = match state_code.get() {
                                1 => "check.running",
                                2 => "check.passed",
                                3 => "check.failed",
                                _ => "check.waiting",
                            };
                            ctx_state.tr(key)
                        })
                        .text_size(DESCRIPTION)
                        .text_color(adaptive_color(|p| p.muted_foreground)),
                    )
            },
        ));

    let ctx_trouble = ctx.clone();
    let problem_block = when(has_problem, move || {
        let ctx_t = ctx_trouble.clone();
        view()
            .w_full()
            .gap(rems(1.375))
            .child(
                ActionAlert::error(move || SharedString::from(problem.get()))
                    .test_id("startup-problem"),
            )
            .child(when(not_fatal, move || {
                let ctx_t = ctx_t.clone();
                text(move || ctx_t.tr("startup.troubleshooting"))
                    .text_size(DESCRIPTION)
                    .text_color(adaptive_color(|p| p.muted_foreground))
            }))
    });

    let scroll_body = PageScroll::new()
        .test_id("environment")
        .padding(px(0.0))
        .gap(rems(1.375))
        .child(
            view()
                .w_full()
                .pr(rems(0.75))
                .gap(rems(1.375))
                .child(header_block)
                .child(checks_panel)
                .child(problem_block),
        );

    let ctx_retry_lbl = ctx.clone();
    let ctx_retry_a11y = ctx.clone();
    let ctx_retry_press = ctx.clone();

    let ctx_bt = ctx.clone();
    let ctx_diag = ctx.clone();

    let ctx_quit_lbl = ctx.clone();
    let ctx_quit_a11y = ctx.clone();
    let ctx_quit_press = ctx.clone();

    let footer = view()
        .w_full()
        .flex_row()
        .items_center()
        .flex_wrap()
        .gap(rems(0.75))
        .flex_shrink(0.0)
        .child(
            Button::secondary()
                .test_id("retry-checks")
                .label(move || SharedString::from(ctx_retry_lbl.tr("startup.retry")))
                .optional_accessibility_label(move || {
                    Some(SharedString::from(ctx_retry_a11y.tr("startup.retry")))
                })
                .disabled(retry_disabled)
                .on_press(move || {
                    ctx_retry_press.dispatch(UiCommand::App(Action::Retry, String::new()))
                }),
        )
        .child(when(not_fatal, move || {
            let ctx_lbl = ctx_bt.clone();
            let ctx_a11y = ctx_bt.clone();
            let ctx_press = ctx_bt.clone();
            Button::secondary()
                .test_id("startup-bluetooth")
                .label(move || SharedString::from(ctx_lbl.tr("startup.bluetooth.settings")))
                .optional_accessibility_label(move || {
                    Some(SharedString::from(
                        ctx_a11y.tr("startup.bluetooth.settings"),
                    ))
                })
                .on_press(move || {
                    ctx_press.dispatch(UiCommand::App(Action::BluetoothSettings, String::new()))
                })
        }))
        .child(when(has_problem, move || {
            super::render_copy_diagnostics_button(&ctx_diag)
        }))
        .child(
            Button::secondary()
                .test_id("startup-quit")
                .label(move || SharedString::from(ctx_quit_lbl.tr("common.quit")))
                .optional_accessibility_label(move || {
                    Some(SharedString::from(ctx_quit_a11y.tr("common.quit")))
                })
                .on_press(move || {
                    ctx_quit_press.dispatch(UiCommand::App(Action::Quit, String::new()))
                }),
        );

    view()
        .w_full()
        .flex_1()
        .min_h(px(0.0))
        .gap(rems(1.375))
        .child(scroll_body)
        .child(footer)
        .into_element()
}
