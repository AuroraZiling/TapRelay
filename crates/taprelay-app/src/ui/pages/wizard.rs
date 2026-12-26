use crate::presenter::action::Action;
use nsh_core::prelude::*;
use taprelay_ui::{
    Button, PageScroll, adaptive_color,
    typography::{DESCRIPTION, TITLE},
};

use crate::ui::context::{UiCommand, UiContext};

pub fn render_wizard(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let recording = ctx.recording;
    let step = computed(move || {
        ui.with(|u| {
            if u.wizard_page <= 1 {
                0
            } else {
                (u.wizard_page - 1).clamp(0, 2)
            }
        })
    });
    let locale = computed(move || ui.with(|u| u.locale.clone()));
    let perm_needed = super::needs_permission_alert(ctx);
    let show_perm_alert = computed(move || step.get() == 2 && perm_needed.get());
    let receiver_next_allowed = computed(move || ui.with(|u| u.receiver_next_allowed));

    let progress_bar = view()
        .w_full()
        .h(rems(0.25))
        .flex_shrink(0.0)
        .rounded_full()
        .bg(adaptive_color(|p| p.muted))
        .child(
            view()
                .h_full()
                .w(move || relative(step.get() as f32 / 2.0))
                .rounded_full()
                .bg(adaptive_color(|p| p.primary)),
        );

    let ctx_header = ctx.clone();
    let header_block = dynamic(move || {
        let current_step = step.get();
        let _loc = locale.get();
        let ctx = ctx_header.clone();
        untracked(move || {
            let title_key =
                ["wizard.bindings", "wizard.receiver", "wizard.test"][current_step as usize];
            let mut top_row = view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(rems(0.75))
                .flex_shrink(0.0)
                .child(
                    text(ctx.tr(title_key))
                        .role(AccessibilityRole::Header)
                        .accessibility_level(1u32)
                        .text_size(TITLE)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(adaptive_color(|p| p.foreground)),
                );

            if current_step == 1 {
                top_row = top_row
                    .child(super::render_bluetooth_status(&ctx))
                    .child(view().flex_1());
                for action_el in super::render_receiver_actions(&ctx) {
                    top_row = top_row.child(action_el);
                }
            }

            let mut block = view()
                .w_full()
                .gap(rems(0.25))
                .flex_shrink(0.0)
                .child(top_row);
            if current_step == 0 {
                block = block.child(
                    text(ctx.tr("bindings.help"))
                        .text_size(DESCRIPTION)
                        .text_color(adaptive_color(|p| p.muted_foreground)),
                );
            } else if current_step == 1 {
                block = block.child(super::render_receiver_description(&ctx, None));
            }
            block.into_element()
        })
    });

    let ctx_perm = ctx.clone();
    let perm_alert = when(show_perm_alert, move || {
        super::render_admin_alert(&ctx_perm)
    });

    let ctx_step_body = ctx.clone();
    let step_body = dynamic(move || {
        let current_step = step.get();
        let ctx = ctx_step_body.clone();
        untracked(move || match current_step {
            0 => super::bindings::render_bindings(&ctx),
            1 => super::devices::render_devices(&ctx),
            _ => {
                let ctx_count = ctx.clone();
                let ui = ctx.ui;
                PageScroll::new()
                    .test_id("wizard-test")
                    .padding(px(0.0))
                    .gap(rems(1.0))
                    .child(
                        text(move || {
                            format!(
                                "{}{}",
                                ctx_count.tr("wizard.input.count"),
                                ui.with(|u| u.input_count)
                            )
                        })
                        .text_size(DESCRIPTION)
                        .text_color(adaptive_color(|p| p.muted_foreground)),
                    )
                    .child(super::render_receiver_status_card(&ctx))
                    .into_element()
            }
        })
    });

    let ctx_skip_lbl = ctx.clone();
    let ctx_skip_a11y = ctx.clone();
    let ctx_skip_press = ctx.clone();

    let ctx_back_lbl = ctx.clone();
    let ctx_back_a11y = ctx.clone();
    let ctx_back_press = ctx.clone();

    let ctx_next_lbl = ctx.clone();
    let ctx_next_a11y = ctx.clone();
    let ctx_next_press = ctx.clone();

    let footer = view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_end()
        .gap(rems(0.75))
        .flex_shrink(0.0)
        .child(
            Button::secondary()
                .test_id("wizard-skip")
                .label(move || SharedString::from(ctx_skip_lbl.tr("common.skip")))
                .optional_accessibility_label(move || {
                    Some(SharedString::from(ctx_skip_a11y.tr("common.skip")))
                })
                .on_press(move || {
                    ctx_skip_press.dispatch(UiCommand::App(Action::WizardFinish, String::new()))
                }),
        )
        .child(
            Button::secondary()
                .test_id("wizard-back")
                .label(move || SharedString::from(ctx_back_lbl.tr("common.previous_step")))
                .optional_accessibility_label(move || {
                    Some(SharedString::from(ctx_back_a11y.tr("common.previous_step")))
                })
                .disabled(move || step.get() == 0 || recording.get())
                .on_press(move || {
                    ctx_back_press.dispatch(UiCommand::App(Action::WizardBack, String::new()))
                }),
        )
        .child(
            Button::secondary()
                .test_id("wizard-next")
                .label(move || {
                    SharedString::from(ctx_next_lbl.tr(if step.get() == 2 {
                        "common.finish"
                    } else {
                        "common.next_step"
                    }))
                })
                .optional_accessibility_label(move || {
                    Some(SharedString::from(ctx_next_a11y.tr(if step.get() == 2 {
                        "common.finish"
                    } else {
                        "common.next_step"
                    })))
                })
                .disabled(move || {
                    recording.get() || (step.get() == 1 && !receiver_next_allowed.get())
                })
                .on_press(move || {
                    let action = if step.get_untracked() == 2 {
                        Action::WizardFinish
                    } else {
                        Action::WizardNext
                    };
                    ctx_next_press.dispatch(UiCommand::App(action, String::new()))
                }),
        );

    view()
        .w_full()
        .flex_1()
        .min_h(px(0.0))
        .gap(rems(1.0))
        .child(progress_bar)
        .child(header_block)
        .child(perm_alert)
        .child(step_body)
        .child(footer)
        .into_element()
}
