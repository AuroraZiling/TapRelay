use crate::presenter::{action::Action, presentation::BindingRow};
use nsh_core::prelude::*;
use taprelay_core::function::FunctionId;
use taprelay_ui::{
    ActionAlert, Button, Card, IconName, PageScroll, RADIUS_XL_PT, StatusCard, adaptive_color,
    empty_state, icon, keycaps, styled_tooltip,
    typography::{BODY_SMALL, DESCRIPTION_SMALL},
};

use crate::ui::context::{UiCommand, UiContext};

pub(crate) fn render_controls(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let busy = computed(move || ui.with(|u| u.busy));
    let state = computed(move || ui.with(|u| (u.listening, u.ready && !u.bindings.is_empty())));
    let listen = ctx.clone();
    view()
        .flex_row()
        .gap(rems(0.5))
        .items_center()
        .child(super::render_test_button(ctx).variant(taprelay_ui::ButtonVariant::Ghost))
        .child(dynamic(move || {
            let (active, configured) = state.get();
            let label = untracked(|| {
                listen.tr(if active {
                    "listening.stop"
                } else {
                    "listening.start"
                })
            });
            let press = listen.clone();
            let button = if !active && configured {
                Button::primary()
            } else {
                Button::secondary()
            };
            button
                .test_id("listen")
                .icon(if active {
                    IconName::Square
                } else {
                    IconName::Play
                })
                .icon_scale(0.875)
                .label(label.clone())
                .accessibility_label(label)
                .disabled(busy)
                .on_press(move || press.dispatch(UiCommand::App(Action::Listen, String::new())))
        }))
        .into_element()
}

fn receiver(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let selected = computed(move || ui.with(|u| u.device_selected));
    let passthrough = computed(move || ui.with(|u| u.passthrough));
    let device = computed(move || {
        ui.with(|u| {
            if u.passthrough {
                return IconName::Keyboard;
            }
            match u
                .paired_devices
                .iter()
                .find(|d| d.selected)
                .map(|d| d.device_kind.as_str())
            {
                Some("tablet") => IconName::Tablet,
                Some("phone") => IconName::Smartphone,
                Some("computer") => IconName::Monitor,
                _ if u.ready => IconName::BluetoothConnected,
                _ => IconName::Bluetooth,
            }
        })
    });
    let leading = view()
        .size(rems(3.25))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_XL_PT))
        .bg(move || {
            adaptive_color(|p| {
                if passthrough.get() {
                    p.primary
                } else {
                    p.selected_tint_bg()
                }
            })
        })
        .transition_colors()
        .duration(120.0)
        .child(dynamic(move || {
            icon(device.get()).size(rems(1.625)).color(move || {
                adaptive_color(|p| {
                    if passthrough.get() {
                        p.primary_foreground
                    } else {
                        p.primary
                    }
                })
            })
        }));

    let choose = ctx.clone();
    let choose_label = computed(move || {
        choose.tr(if selected.get() {
            "overview.switch"
        } else {
            "overview.choose"
        })
    });
    let press = ctx.clone();
    let retry = ctx.clone();
    let can_retry = computed(move || {
        ui.with(|u| !u.ready && (u.device_selected || u.state_color == 3) && u.problem.is_empty())
    });
    let actions = view()
        .flex_row()
        .items_center()
        .gap(rems(0.5))
        .child(when(can_retry, move || {
            let press = retry.clone();
            let label = retry.tr("common.retry");
            Button::secondary()
                .test_id("retry-receiver")
                .icon(IconName::RotateCw)
                .label(label.clone())
                .accessibility_label(label)
                .disabled(move || ui.with(|u| u.problem_busy))
                .on_press(move || press.dispatch(UiCommand::App(Action::Retry, String::new())))
        }))
        .child(dynamic(move || {
            let selected = selected.get();
            let label = choose_label.get();
            let press = press.clone();
            let button = if selected {
                Button::ghost()
            } else {
                Button::primary()
            };
            button
                .test_id("choose-device")
                .label(label.clone())
                .accessibility_label(label)
                .trailing_icon(IconName::ChevronRight)
                .on_press(move || press.dispatch(UiCommand::App(Action::Navigate, "2".into())))
        }));

    let title = ctx.clone();
    let status = ctx.clone();
    let exit = ctx.clone();
    StatusCard::new(
        move || {
            SharedString::from(if selected.get() {
                ui.with(|u| u.device_name.clone())
            } else {
                title.tr("overview.connect")
            })
        },
        move || super::status_tone(ui.with(|u| u.state_color)),
        move || {
            SharedString::from(if passthrough.get() {
                status.tr("overview.passthrough")
            } else {
                ui.with(|u| u.stage.clone())
            })
        },
    )
    .test_id("receiver-status")
    .leading(leading)
    .ripples(ctx.ripples)
    .actions(actions)
    .extra(when(passthrough, move || {
        let exit = exit.clone();
        let keys = computed(move || {
            ui.with(|u| {
                u.binding
                    .rows
                    .iter()
                    .find(|row| {
                        row.enabled && row.id == FunctionId::AppTogglePassthrough.stable_id()
                    })
                    .and_then(|row| row.shortcuts.first())
                    .map(|shortcut| shortcut.keys.clone())
            })
        });
        dynamic(move || {
            let Some(shortcut) = keys.get() else {
                return view().hidden().into_element();
            };
            view()
                .test_id("exit-passthrough")
                .flex_row()
                .items_center()
                .gap(rems(0.5))
                .child(keycaps(shortcut))
                .child(text(exit.tr("overview.exit")).text_size(BODY_SMALL))
                .into_element()
        })
    }))
    .into_element()
}

fn shortcut(ctx: &UiContext, row: BindingRow, first: bool) -> AnyElement {
    let hold = if row.hold.is_empty() {
        String::new()
    } else {
        ctx.tr_args("overview.hold", &[("action", &row.hold)])
    };
    let output = row.output.join("+");
    let label = [&row.text, &row.function_name, &output, &hold, &row.scope]
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" · ");
    let mut action = view().flex_1().min_w(px(0.0)).gap(rems(0.125));
    if row.output.is_empty() {
        action = action.child(
            view()
                .flex_row()
                .items_center()
                .gap(rems(0.625))
                .flex_wrap()
                .child(
                    text(row.function_name.clone())
                        .text_size(DESCRIPTION_SMALL)
                        .font_weight(FontWeight::MEDIUM),
                )
                .when(!hold.is_empty(), |v| {
                    v.child(
                        text(hold)
                            .text_size(DESCRIPTION_SMALL)
                            .text_color(adaptive_color(|p| p.muted_foreground)),
                    )
                }),
        );
    } else {
        action = action.child(keycaps(row.output)).child(
            text(row.function_name.clone())
                .text_size(DESCRIPTION_SMALL)
                .text_color(adaptive_color(|p| p.muted_foreground))
                .truncate(),
        );
    }
    view()
        .test_id(&format!("summary-{}-{}", row.function_name, row.text))
        .role(AccessibilityRole::Text)
        .label(label.clone())
        .tooltip(styled_tooltip(label))
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(0.875))
        .py(rems(0.625))
        .when(!first, |v| {
            v.border_t_1().border_color(adaptive_color(|p| p.border))
        })
        .child(view().w(rems(12.0)).child(keycaps(row.keys)))
        .child(
            icon(IconName::ArrowRight)
                .size(rems(0.875))
                .color(adaptive_color(|p| p.muted_foreground)),
        )
        .child(action)
        .child(
            text(row.scope)
                .max_w(rems(9.0))
                .truncate()
                .text_size(DESCRIPTION_SMALL)
                .text_color(adaptive_color(|p| p.muted_foreground)),
        )
        .into_element()
}

fn shortcuts(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let rows = computed(move || {
        ui.with(|u| {
            u.bindings
                .iter()
                .filter(|row| row.enabled)
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let empty = computed(move || rows.with(Vec::is_empty));
    let manage = ctx.clone();
    let action = computed(move || {
        let label = manage.tr(if empty.get() {
            "overview.add"
        } else {
            "overview.manage"
        });
        (label, empty.get() && ui.with(|u| u.ready))
    });
    let ctx_header = ctx.clone();
    let header = dynamic(move || {
        let press = ctx_header.clone();
        let (label, primary) = action.get();
        let button = if primary {
            Button::primary()
        } else {
            Button::ghost()
        };
        let button = button
            .test_id("manage-bindings")
            .label(label.clone())
            .accessibility_label(label)
            .trailing_icon(IconName::ChevronRight)
            .on_press(move || press.dispatch(UiCommand::App(Action::Navigate, "1".into())));
        let title = ctx_header.clone();
        let is_empty = empty.get();
        let key = if is_empty {
            "overview.empty"
        } else {
            "overview.bindings"
        };
        let heading = text(move || title.tr(key))
            .role(AccessibilityRole::Header)
            .accessibility_level(2u32)
            .text_size(taprelay_ui::typography::BODY)
            .font_weight(FontWeight::SEMIBOLD);
        if is_empty {
            let hint = ctx_header.clone();
            empty_state()
                .child(heading)
                .child(
                    text(move || hint.tr("overview.empty_hint"))
                        .text_size(DESCRIPTION_SMALL)
                        .text_color(adaptive_color(|p| p.muted_foreground)),
                )
                .child(button)
        } else {
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(rems(0.75))
                .child(heading.flex_1())
                .child(button)
        }
    });
    let list = ctx.clone();
    view()
        .test_id("shortcuts-card")
        .w_full()
        .flex_1()
        .min_h(px(0.0))
        .gap(rems(0.5))
        .child(header)
        .child(when(
            move || !empty.get(),
            move || {
                let ctx = list.clone();
                PageScroll::new()
                    .test_id("overview-shortcuts")
                    .padding(px(0.0))
                    .gap(px(0.0))
                    .child(
                        Card::new()
                            .test_id("overview-bindings")
                            .padding(px(0.0))
                            .gap(px(0.0))
                            .with_style(|v| v.px(rems(1.0)))
                            .child(each(
                                rows,
                                |row| row.id.clone(),
                                move |row, index| {
                                    let ctx = ctx.clone();
                                    dynamic(move || {
                                        let row = row.get();
                                        let first = index.get() == 0;
                                        untracked(|| shortcut(&ctx, row, first))
                                    })
                                },
                            )),
                    )
            },
        ))
        .into_element()
}

pub fn render_overview(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let has_problem = computed(move || ui.with(|u| !u.problem.is_empty()));
    let problem_text = computed(move || SharedString::from(ui.with(|u| u.problem.clone())));
    let retry_allowed = computed(move || ui.with(|u| u.problem_retry_allowed));
    let problem_busy = computed(move || ui.with(|u| u.problem_busy));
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
    let perm_alert = || {
        let ctx_perm = ctx_perm.clone();
        when(perm_needed, move || super::render_admin_alert(&ctx_perm))
    };

    view()
        .w_full()
        .flex_1()
        .min_h(px(0.0))
        .gap(rems(0.875))
        .child(problem_alert)
        .when(cfg!(target_os = "macos"), |v| v.child(perm_alert()))
        .child(
            view()
                .test_id("status-card")
                .w_full()
                .flex_shrink_0()
                .child(receiver(ctx)),
        )
        .child(shortcuts(ctx))
        .when(cfg!(windows), |v| v.child(perm_alert()))
        .into_element()
}
