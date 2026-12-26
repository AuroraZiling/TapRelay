use crate::presenter::{action::Action, presentation::BindingRow};
use nsh_core::prelude::*;
use taprelay_ui::{
    ActionAlert, Button, Card, IconName, PageScroll, Tag, adaptive_color, styled_tooltip,
    typography::DESCRIPTION,
};

use crate::ui::context::{UiCommand, UiContext};

pub fn render_overview(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let has_problem = computed(move || ui.with(|u| !u.problem.is_empty()));
    let problem_text = computed(move || SharedString::from(ui.with(|u| u.problem.clone())));
    let retry_allowed = computed(move || ui.with(|u| u.problem_retry_allowed));
    let problem_busy = computed(move || ui.with(|u| u.problem_busy));
    let locale = computed(move || ui.with(|u| u.locale.clone()));
    let enabled_bindings = computed(move || {
        ui.with(|u| {
            u.bindings
                .iter()
                .filter(|row| row.enabled)
                .cloned()
                .collect::<Vec<BindingRow>>()
        })
    });

    let ctx_problem = ctx.clone();
    let problem_alert = when(has_problem, move || {
        let ctx_p = ctx_problem.clone();
        dynamic(move || {
            let can_retry = retry_allowed.get();
            let ctx_lbl = ctx_p.clone();
            let ctx_a11y = ctx_p.clone();
            let ctx_press = ctx_p.clone();
            untracked(move || {
                let mut alert = ActionAlert::error(problem_text).test_id("overview-alert");
                if can_retry {
                    alert = alert.action(
                        Button::ghost()
                            .test_id("overview-retry")
                            .label(move || SharedString::from(ctx_lbl.tr("common.retry")))
                            .optional_accessibility_label(move || {
                                Some(SharedString::from(ctx_a11y.tr("common.retry")))
                            })
                            .disabled(problem_busy)
                            .on_press(move || {
                                ctx_press.dispatch(UiCommand::App(Action::Retry, String::new()))
                            }),
                    );
                }
                alert.into_element()
            })
        })
    });

    let perm_needed = super::needs_permission_alert(ctx);
    let ctx_perm = ctx.clone();
    let perm_alert = when(perm_needed, move || super::render_admin_alert(&ctx_perm));

    let status_card = view()
        .test_id("status-card")
        .w_full()
        .flex_shrink(0.0)
        .child(super::render_receiver_status_card(ctx));

    let ctx_manage = ctx.clone();
    let manage_button = dynamic(move || {
        let _loc = locale.get();
        let ctx_m = ctx_manage.clone();
        let label = untracked(|| ctx_m.tr("overview.manage"));
        untracked(move || {
            Button::ghost()
                .test_id("manage-bindings")
                .icon(IconName::Settings)
                .tooltip(label.clone())
                .accessibility_label(label)
                .on_press(move || ctx_m.dispatch(UiCommand::App(Action::Navigate, "1".to_owned())))
                .into_element()
        })
    });

    let shortcuts_grid = view()
        .w_full()
        .flex_row()
        .items_center()
        .flex_wrap()
        .gap(rems(0.5))
        .child(each(
            move || enabled_bindings.get(),
            |binding| format!("summary-{}-{}", binding.function_name, binding.text),
            |binding, _| {
                let b = binding.get_untracked();
                let summary_id = format!("summary-{}-{}", b.function_name, b.text);
                let aria = format!("{}: {}", b.function_name, b.text);
                let tip = b.function_name;
                let pill_text = SharedString::from(b.text);

                view()
                    .test_id(&summary_id)
                    .role(AccessibilityRole::Text)
                    .label(aria)
                    .tooltip(styled_tooltip(tip))
                    .child(Tag::secondary().outline().large().label(pill_text))
            },
        ));

    let ctx_bindings_title = ctx.clone();
    let shortcuts_card = view()
        .test_id("shortcuts-card")
        .w_full()
        .flex_1()
        .min_h(px(0.0))
        .child(
            Card::new()
                .test_id("overview-bindings")
                .with_style(|v| v.flex_1().min_h(px(0.0)))
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(rems(1.0))
                        .flex_shrink(0.0)
                        .child(
                            text(move || ctx_bindings_title.tr("overview.bindings"))
                                .text_size(DESCRIPTION)
                                .text_color(adaptive_color(|p| p.muted_foreground)),
                        )
                        .child(manage_button),
                )
                .child(
                    PageScroll::new()
                        .test_id("overview-shortcuts")
                        .padding(px(0.0))
                        .gap(px(0.0))
                        .child(shortcuts_grid),
                ),
        );

    view()
        .w_full()
        .flex_1()
        .min_h(px(0.0))
        .gap(rems(1.0))
        .child(problem_alert)
        .child(perm_alert)
        .child(status_card)
        .child(shortcuts_card)
        .into_element()
}
