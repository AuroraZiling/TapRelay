use crate::presenter::{action::Action, presentation::BindingRow};
use nsh_base::button;
use nsh_core::{FadingEdge, prelude::*};
use taprelay_core::function::FunctionId;
use taprelay_ui::{
    ActionAlert, Button, Card, IconName, PageScroll, Palette, RADIUS_LG_PT, RADIUS_SM_PT,
    StatusCard, adaptive_color, empty_state, icon, keycaps, output_keycaps,
    typography::{BODY_SMALL, CONTROL_LINE_HEIGHT, DESCRIPTION_COMPACT},
};

use crate::ui::context::{UiCommand, UiContext};

#[derive(Clone, PartialEq)]
struct ScopeGroup {
    scope: String,
    rows: Vec<BindingRow>,
}

fn receiver(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let busy = computed(move || ui.with(|u| u.busy));
    let listen_state =
        computed(move || ui.with(|u| (u.listening, u.ready && !u.bindings.is_empty())));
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
        .size(rems(2.75))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_LG_PT))
        .bg(move || {
            adaptive_color(|p| {
                if passthrough.get() {
                    p.primary
                } else if selected.get() {
                    p.selected_tint_bg()
                } else {
                    p.secondary
                }
            })
        })
        .transition_colors()
        .duration(180.0)
        .child(dynamic(move || {
            icon(device.get()).size(rems(1.375)).color(move || {
                adaptive_color(|p| {
                    if passthrough.get() {
                        p.primary_foreground
                    } else if selected.get() {
                        p.primary
                    } else {
                        p.muted_foreground
                    }
                })
            })
        }));

    let retry = ctx.clone();
    let can_retry = computed(move || {
        ui.with(|u| !u.ready && (u.device_selected || u.state_color == 3) && u.problem.is_empty())
    });
    let choose = ctx.clone();
    let listen = ctx.clone();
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
        .child(
            super::render_test_button(ctx)
                .icon(IconName::Play)
                .icon_scale(0.85),
        )
        .child(when(
            move || !selected.get(),
            move || {
                let press = choose.clone();
                let label = choose.tr("overview.choose");
                Button::primary()
                    .test_id("choose-device")
                    .label(label.clone())
                    .accessibility_label(label)
                    .trailing_icon(IconName::ChevronRight)
                    .on_press(move || press.dispatch(UiCommand::App(Action::Navigate, "2".into())))
            },
        ))
        .child(dynamic(move || {
            let (active, configured) = listen_state.get();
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

fn scope_icon(scope: &str, all_apps: &str, local: &str) -> IconName {
    if scope == all_apps {
        IconName::Globe
    } else if scope == local {
        IconName::Monitor
    } else {
        IconName::Folder
    }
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
        .join(", ");
    let is_mapping = row.id.starts_with("mapping-");
    let mut action = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .gap(rems(0.5));
    if row.output.is_empty() {
        action = action
            .child(
                text(row.function_name.clone())
                    .text_size(BODY_SMALL)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(adaptive_color(|p| p.foreground))
                    .truncate(),
            )
            .when(!hold.is_empty(), |v| {
                v.child(
                    view()
                        .flex_shrink_0()
                        .px(rems(0.375))
                        .py(rems(0.0625))
                        .rounded(px(RADIUS_SM_PT))
                        .bg(adaptive_color(Palette::scope_pill_bg))
                        .child(
                            text(hold)
                                .text_size(DESCRIPTION_COMPACT)
                                .text_color(adaptive_color(|p| p.muted_foreground)),
                        ),
                )
            });
    } else {
        if !row.function_name.is_empty() {
            action = action.child(
                text(row.function_name.clone())
                    .text_size(BODY_SMALL)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(adaptive_color(|p| p.foreground))
                    .truncate(),
            );
        }
        action = action.child(output_keycaps(row.output));
    }

    let press = ctx.clone();
    button()
        .test_id(&format!("summary-{}-{}", row.function_name, row.text))
        .accessibility_label(Some(SharedString::from(label)))
        .w_full()
        .min_h(rems(2.875))
        .flex_row()
        .items_center()
        .px(rems(1.0))
        .py(rems(0.5625))
        .gap(rems(0.75))
        .bg(AdaptiveColor::TRANSPARENT)
        .transition_colors()
        .duration(120.0)
        .hover(|s| s.bg(adaptive_color(Palette::row_hover_bg)))
        .active(|s| s.bg(adaptive_color(Palette::row_active_bg)))
        .focus_visible(|s| {
            s.bg(adaptive_color(Palette::row_hover_bg))
                .ring(px(2.0))
                .ring_color(adaptive_color(|p| p.ring))
        })
        .when(!first, |b| {
            b.border_t_1()
                .border_color(adaptive_color(Palette::divider))
        })
        .on_press(move || {
            if is_mapping {
                press.dispatch(UiCommand::OpenCustomMappings);
            } else {
                press.dispatch(UiCommand::App(Action::Navigate, "1".into()));
            }
        })
        .child(view().w(rems(9.5)).flex_shrink_0().child(keycaps(row.keys)))
        .child(
            icon(IconName::ArrowRight)
                .size(rems(0.875))
                .color(adaptive_color(|p| p.muted_foreground.opacity(0.65))),
        )
        .child(action)
        .child(
            icon(IconName::ChevronRight)
                .size(rems(0.875))
                .color(adaptive_color(|p| p.muted_foreground.opacity(0.45))),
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
    let ctx_groups = ctx.clone();
    let groups = computed(move || {
        let all_apps = ctx_groups.tr("common.all_apps");
        let local = ctx_groups.tr("overview.local");
        let mut grouped: Vec<ScopeGroup> = Vec::new();
        for row in rows.get() {
            if let Some(group) = grouped.iter_mut().find(|g| g.scope == row.scope) {
                group.rows.push(row);
            } else {
                grouped.push(ScopeGroup {
                    scope: row.scope.clone(),
                    rows: vec![row],
                });
            }
        }
        grouped.sort_by_key(|g| {
            if g.scope.is_empty() || g.scope == all_apps {
                0
            } else if g.scope == local {
                2
            } else {
                1
            }
        });
        grouped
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
        let is_empty = empty.get();
        let button = if is_empty {
            if primary {
                Button::primary()
            } else {
                Button::secondary()
            }
        } else {
            Button::ghost()
                .small()
                .text_color(adaptive_color(|p| p.muted_foreground))
        };
        let button = button
            .test_id("manage-bindings")
            .label(label.clone())
            .accessibility_label(label)
            .trailing_icon(IconName::ChevronRight)
            .on_press(move || press.dispatch(UiCommand::App(Action::Navigate, "1".into())));
        let title = ctx_header.clone();
        let key = if is_empty {
            "overview.empty"
        } else {
            "overview.bindings"
        };
        let heading = text(move || title.tr(key))
            .role(AccessibilityRole::Header)
            .accessibility_level(2u32)
            .text_size(BODY_SMALL)
            .line_height(CONTROL_LINE_HEIGHT)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(adaptive_color(|p| p.foreground));
        if is_empty {
            Card::new()
                .with_style(|v| v.py(rems(2.5)))
                .child(
                    empty_state()
                        .gap(rems(0.75))
                        .child(
                            view()
                                .size(rems(2.5))
                                .items_center()
                                .justify_center()
                                .rounded(px(RADIUS_LG_PT))
                                .bg(adaptive_color(Palette::scope_pill_bg))
                                .child(
                                    icon(IconName::Keyboard)
                                        .size(rems(1.25))
                                        .color(adaptive_color(|p| p.muted_foreground)),
                                ),
                        )
                        .child(heading)
                        .child(button),
                )
                .into_element()
        } else {
            view()
                .w_full()
                .min_h(rems(1.75))
                .flex_row()
                .items_center()
                .gap(rems(0.75))
                .child(
                    view()
                        .flex_1()
                        .flex_row()
                        .items_center()
                        .gap(rems(0.5))
                        .child(heading)
                        .child(
                            view()
                                .min_w(rems(1.25))
                                .h(rems(1.125))
                                .px(rems(0.375))
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(adaptive_color(Palette::scope_pill_bg))
                                .child(
                                    text(move || rows.with(|r| r.len().to_string()))
                                        .text_size(DESCRIPTION_COMPACT)
                                        .line_height(rems(0.875))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(adaptive_color(|p| p.muted_foreground)),
                                ),
                        ),
                )
                .child(button)
                .into_element()
        }
    });
    let list = ctx.clone();
    view()
        .test_id("shortcuts-card")
        .w_full()
        .flex_1()
        .min_h(px(0.0))
        .gap(rems(0.75))
        .child(view().w_full().px(rems(1.5)).child(header))
        .child(when(
            move || !empty.get(),
            move || {
                let ctx = list.clone();
                PageScroll::new()
                    .test_id("overview-shortcuts")
                    .padding(px(0.0))
                    .gap(px(0.0))
                    .fading_edge(FadingEdge {
                        start: px(0.0),
                        end: px(12.0),
                    })
                    .child(
                        view()
                            .test_id("overview-bindings")
                            .w_full()
                            .px(rems(1.5))
                            .pb(rems(1.5))
                            .gap(rems(0.75))
                            .child(each(
                                groups,
                                |group| group.scope.clone(),
                                move |group, _| {
                                    let ctx_hdr = ctx.clone();
                                    let ctx_rows = ctx.clone();
                                    let scope = computed(move || group.with(|g| g.scope.clone()));
                                    let group_rows =
                                        computed(move || group.with(|g| g.rows.clone()));
                                    Card::new()
                                        .padding(px(0.0))
                                        .gap(px(0.0))
                                        .overflow_hidden()
                                        .child(when(
                                            move || !scope.with(String::is_empty),
                                            move || {
                                                let ctx_lbl = ctx_hdr.clone();
                                                dynamic(move || {
                                                    let name = scope.get();
                                                    let ic = scope_icon(
                                                        &name,
                                                        &ctx_lbl.tr("common.all_apps"),
                                                        &ctx_lbl.tr("overview.local"),
                                                    );
                                                    view()
                                                        .w_full()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(rems(0.375))
                                                        .px(rems(1.0))
                                                        .pt(rems(0.5625))
                                                        .pb(rems(0.4375))
                                                        .border_b_1()
                                                        .border_color(adaptive_color(
                                                            Palette::divider,
                                                        ))
                                                        .child(icon(ic).size(rems(0.75)).color(
                                                            adaptive_color(|p| {
                                                                p.muted_foreground.opacity(0.85)
                                                            }),
                                                        ))
                                                        .child(
                                                            text(name)
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .text_size(DESCRIPTION_COMPACT)
                                                                .line_height(rems(1.0))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(adaptive_color(|p| {
                                                                    p.muted_foreground
                                                                }))
                                                                .truncate(),
                                                        )
                                                })
                                            },
                                        ))
                                        .child(each(
                                            group_rows,
                                            |row| row.id.clone(),
                                            move |row, index| {
                                                let ctx = ctx_rows.clone();
                                                dynamic(move || {
                                                    let row = row.get();
                                                    let first = index.get() == 0;
                                                    untracked(|| shortcut(&ctx, row, first))
                                                })
                                            },
                                        ))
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
        view().w_full().px(rems(1.5)).child(dynamic(move || {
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
        }))
    });

    let perm_needed = super::needs_permission_alert(ctx);
    let ctx_perm = ctx.clone();
    let perm_alert = || {
        let ctx_perm = ctx_perm.clone();
        when(perm_needed, move || {
            view()
                .w_full()
                .px(rems(1.5))
                .when(cfg!(windows), |v| v.pb(rems(1.0)))
                .child(super::render_admin_alert(&ctx_perm))
        })
    };

    view()
        .w_full()
        .flex_1()
        .min_h(px(0.0))
        .pt(rems(1.25))
        .gap(rems(1.25))
        .child(problem_alert)
        .when(cfg!(target_os = "macos"), |v| v.child(perm_alert()))
        .child(
            view()
                .test_id("status-card")
                .w_full()
                .px(rems(1.5))
                .flex_shrink_0()
                .child(receiver(ctx)),
        )
        .child(shortcuts(ctx))
        .when(cfg!(windows), |v| v.child(perm_alert()))
        .into_element()
}
