use crate::{
    presenter::{action::Action, presentation::DeviceRow},
    ui::context::{UiCommand, UiContext},
};
use nsh_core::{FadingEdge, prelude::*};
use taprelay_ui::{
    Button, Card, IconName, PageScroll, Palette, RADIUS_LG_PT, RADIUS_MD_PT, adaptive_color,
    empty_state, icon, reactive_tooltip,
    typography::{BODY, BODY_SMALL, DESCRIPTION_COMPACT, DESCRIPTION_SMALL},
};

pub(crate) const RECEIVER_MAX_WIDTH: Rems = rems(48.0);

pub fn render_devices(ctx: &UiContext) -> AnyElement {
    render_devices_layout(ctx, Some(RECEIVER_MAX_WIDTH))
}

pub fn render_devices_full_width(ctx: &UiContext) -> AnyElement {
    render_devices_layout(ctx, None)
}

fn is_available_row(row: &DeviceRow) -> bool {
    !row.selected && row.enabled && !row.action.is_empty()
}

fn device_kind_icon(kind: &str) -> IconName {
    match kind {
        "tablet" => IconName::Tablet,
        "phone" => IconName::Smartphone,
        "computer" => IconName::Monitor,
        _ => IconName::Bluetooth,
    }
}

fn render_devices_layout(ctx: &UiContext, max_width: Option<Rems>) -> AnyElement {
    let ui = ctx.ui;
    let devices = computed(move || ui.with(|u| u.paired_devices.clone()));
    let empty = computed(move || devices.with(Vec::is_empty));
    let active_devices = computed(move || {
        devices.with(|rows| {
            rows.iter()
                .filter(|r| r.selected)
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let available_devices = computed(move || {
        devices.with(|rows| {
            rows.iter()
                .filter(|r| is_available_row(r))
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let other_devices = computed(move || {
        devices.with(|rows| {
            rows.iter()
                .filter(|r| !r.selected && !is_available_row(r))
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let has_active = computed(move || active_devices.with(|rows| !rows.is_empty()));
    let has_available = computed(move || available_devices.with(|rows| !rows.is_empty()));
    let has_other = computed(move || other_devices.with(|rows| !rows.is_empty()));
    let has_waiting_hint =
        computed(move || other_devices.with(|rows| rows.iter().any(|r| r.status != "unavailable")));
    let has_discovery_status = computed(move || ui.with(|u| !u.discovery_status.is_empty()));

    let ctx_empty = ctx.clone();
    let ctx_status = ctx.clone();
    let ctx_active = ctx.clone();
    let ctx_available = ctx.clone();
    let ctx_other = ctx.clone();

    let list = when(empty, move || {
        empty_state()
            .test_id("receiver-empty")
            .child(
                view()
                    .size(rems(2.75))
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .rounded(px(RADIUS_LG_PT))
                    .bg(adaptive_color(Palette::device_tile_bg))
                    .child(
                        icon(IconName::Bluetooth)
                            .size(rems(1.25))
                            .color(adaptive_color(|p| p.muted_foreground)),
                    ),
            )
            .child(super::render_discovery_status(&ctx_empty))
    })
    .otherwise(move || {
        let ctx_active = ctx_active.clone();
        let ctx_available = ctx_available.clone();
        let ctx_other = ctx_other.clone();

        view()
            .w_full()
            .gap(rems(1.25))
            .when(max_width.is_some(), |v| {
                let ctx_status = ctx_status.clone();
                v.child(when(has_discovery_status, move || {
                    view()
                        .w_full()
                        .px(rems(0.25))
                        .child(super::render_discovery_status(&ctx_status))
                }))
            })
            .child(when(has_active, move || {
                let ctx = ctx_active.clone();
                view().w_full().gap(rems(0.75)).child(each(
                    active_devices,
                    |row: &DeviceRow| row.id.clone(),
                    move |row, _| render_active_device(&ctx, row),
                ))
            }))
            .child(when(has_available, move || {
                let ctx_hdr = ctx_available.clone();
                let ctx_rows = ctx_available.clone();
                let count = computed(move || available_devices.with(Vec::len));
                view()
                    .w_full()
                    .gap(rems(0.5))
                    .child(render_section_header(
                        ctx_hdr.tr("receiver.section.available"),
                        count,
                    ))
                    .child(
                        Card::new()
                            .padding(px(0.0))
                            .gap(px(0.0))
                            .overflow_hidden()
                            .child(each(
                                available_devices,
                                |row: &DeviceRow| row.id.clone(),
                                move |row, index| {
                                    let id = row.with_untracked(|r| r.id.clone());
                                    view()
                                        .w_full()
                                        .child(when(
                                            move || index.get() > 0,
                                            || render_inset_divider(rems(4.0)),
                                        ))
                                        .child(render_available_device(
                                            &ctx_rows, row, id, has_active,
                                        ))
                                },
                            )),
                    )
            }))
            .child(when(has_other, move || {
                let ctx_hdr = ctx_other.clone();
                let ctx_hint = ctx_other.clone();
                let ctx_rows = ctx_other.clone();
                let count = computed(move || other_devices.with(Vec::len));
                view()
                    .w_full()
                    .gap(rems(0.5))
                    .child(
                        view()
                            .w_full()
                            .gap(rems(0.25))
                            .px(rems(0.25))
                            .child(render_section_title_row(
                                ctx_hdr.tr("receiver.section.other"),
                                count,
                            ))
                            .child(when(has_waiting_hint, move || {
                                text(ctx_hint.tr("receiver.host.hint"))
                                    .test_id("receiver-waiting-hint")
                                    .text_size(DESCRIPTION_SMALL)
                                    .text_color(adaptive_color(|p| p.muted_foreground))
                            })),
                    )
                    .child(
                        Card::new()
                            .padding(px(0.0))
                            .gap(px(0.0))
                            .overflow_hidden()
                            .border_color(adaptive_color(Palette::divider))
                            .child(each(
                                other_devices,
                                |row: &DeviceRow| row.id.clone(),
                                move |row, index| {
                                    let id = row.with_untracked(|r| r.id.clone());
                                    view()
                                        .w_full()
                                        .child(when(
                                            move || index.get() > 0,
                                            || render_inset_divider(rems(3.75)),
                                        ))
                                        .child(render_other_device(&ctx_rows, row, id))
                                },
                            )),
                    )
            }))
    });

    let body = if let Some(mw) = max_width {
        view()
            .w_full()
            .flex_grow(1.0)
            .items_center()
            .px(rems(1.5))
            .py(rems(1.25))
            .child(view().w_full().max_w(mw).flex_grow(1.0).child(list))
            .into_element()
    } else {
        list.into_element()
    };

    PageScroll::new()
        .test_id("devices")
        .padding(px(0.0))
        .fading_edge(FadingEdge {
            start: px(0.0),
            end: px(12.0),
        })
        .child(body)
        .into_element()
}

fn render_section_header(title: String, count: Memo<usize>) -> View {
    view()
        .w_full()
        .px(rems(0.25))
        .child(render_section_title_row(title, count))
}

fn render_section_title_row(title: String, count: Memo<usize>) -> View {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(0.5))
        .child(
            text(title)
                .role(AccessibilityRole::Header)
                .accessibility_level(2u32)
                .text_size(DESCRIPTION_SMALL)
                .font_weight(FontWeight::MEDIUM)
                .text_color(adaptive_color(|p| p.muted_foreground)),
        )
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
                    text(move || count.get().to_string())
                        .text_size(DESCRIPTION_COMPACT)
                        .line_height(rems(0.875))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(adaptive_color(|p| p.muted_foreground)),
                ),
        )
}

fn render_inset_divider(inset: Rems) -> View {
    view().w_full().pl(inset).child(
        view()
            .w_full()
            .h(px(1.0))
            .bg(adaptive_color(Palette::divider)),
    )
}

fn render_active_device(ctx: &UiContext, row: ReadSignal<DeviceRow>) -> View {
    let id = row.with_untracked(|r| r.id.clone());
    let state = computed(move || row.with(|r| (r.device_kind.clone(), r.status.clone())));
    let status = computed(move || row.with(|r| r.status.clone()));
    let name = computed(move || SharedString::from(row.with(|r| r.name.clone())));
    let status_id = format!("receiver-status-{id}");
    let card_id = format!("receiver-{id}");
    let row_id = format!("receiver-row-{id}");

    let tile = view()
        .size(rems(2.625))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_LG_PT))
        .transition_colors()
        .duration(180.0)
        .bg(move || {
            let st = status.get();
            adaptive_color(|p| match st.as_str() {
                "ready" => p.success_tint_bg(),
                "busy" => p.selected_tint_bg(),
                "failed" => p.danger_tint_bg(),
                _ => p.device_tile_bg(),
            })
        })
        .child(dynamic(move || {
            let (kind, st) = state.get();
            let color = match st.as_str() {
                "ready" => adaptive_color(|p| p.success),
                "busy" => adaptive_color(|p| p.primary),
                "failed" => adaptive_color(|p| p.danger),
                _ => adaptive_color(|p| p.muted_foreground),
            };
            icon(device_kind_icon(&kind)).size(rems(1.25)).color(color)
        }));

    let status_glyph = dynamic(move || match status.get().as_str() {
        "ready" => view()
            .size(rems(0.4375))
            .rounded_full()
            .flex_shrink_0()
            .bg(adaptive_color(|p| p.success))
            .into_element(),
        "busy" => icon(IconName::Loader)
            .size(rems(0.75))
            .color(adaptive_color(|p| p.primary))
            .spin(!reduce_motion())
            .into_element(),
        "failed" => icon(IconName::CircleAlert)
            .size(rems(0.75))
            .color(adaptive_color(|p| p.danger))
            .into_element(),
        _ => view()
            .size(rems(0.4375))
            .rounded_full()
            .flex_shrink_0()
            .bg(adaptive_color(|p| p.muted_foreground))
            .into_element(),
    });

    let ctx_press = ctx.clone();
    let action_id = id.clone();
    let action = Button::secondary()
        .test_id(format!("device-{id}"))
        .label(move || SharedString::from(row.with(|r| r.action_label.clone())))
        .optional_accessibility_label(move || {
            Some(SharedString::from(
                row.with(|r| format!("{}: {}", r.action_label, r.name)),
            ))
        })
        .disabled(move || row.with(|r| !r.enabled || r.action.is_empty()))
        .with_style(|b| b.px(rems(0.875)))
        .on_press(move || {
            if let Ok(action) = row.with_untracked(|r| r.action.parse::<Action>()) {
                ctx_press.dispatch(UiCommand::App(action, action_id.clone()));
            }
        });

    let card = Card::new()
        .padding(px(0.0))
        .gap(px(0.0))
        .overflow_hidden()
        .bg(move || {
            if status.get() == "ready" {
                adaptive_color(Palette::active_receiver_bg)
            } else {
                adaptive_color(|p| p.group_box)
            }
        })
        .border_color(move || {
            let st = status.get();
            adaptive_color(|p| match st.as_str() {
                "ready" => p.active_receiver_border(),
                "failed" => p.failed_receiver_border(),
                "busy" => p.busy_receiver_border(),
                _ => p.card_border(),
            })
        })
        .with_style(|v| v.transition_colors().duration(180.0))
        .child(
            view()
                .test_id(&card_id)
                .w_full()
                .flex_row()
                .items_center()
                .px(rems(1.125))
                .py(rems(1.0))
                .gap(rems(0.875))
                .child(tile)
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(rems(0.25))
                        .child(
                            text(name)
                                .tooltip(reactive_tooltip(name))
                                .text_size(BODY)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(adaptive_color(|p| p.foreground))
                                .truncate(),
                        )
                        .child(
                            view()
                                .test_id(&status_id)
                                .flex_row()
                                .items_center()
                                .gap(rems(0.375))
                                .role(AccessibilityRole::Status)
                                .label(move || {
                                    SharedString::from(
                                        row.with(|r| format!("{}: {}", r.name, r.detail)),
                                    )
                                })
                                .child(status_glyph)
                                .child(
                                    text(move || row.with(|r| r.detail.clone()))
                                        .text_size(DESCRIPTION_SMALL)
                                        .text_color(move || {
                                            if status.get() == "failed" {
                                                adaptive_color(|p| p.danger)
                                            } else {
                                                adaptive_color(|p| p.muted_foreground)
                                            }
                                        }),
                                ),
                        ),
                )
                .child(view().flex_shrink_0().child(action)),
        );

    view().test_id(&row_id).w_full().child(card)
}

fn render_available_device(
    ctx: &UiContext,
    row: ReadSignal<DeviceRow>,
    id: String,
    has_active: Memo<bool>,
) -> View {
    let kind = computed(move || row.with(|r| r.device_kind.clone()));
    let is_connect = computed(move || row.with(|r| r.action == "device"));
    let name = computed(move || SharedString::from(row.with(|r| r.name.clone())));
    let row_id = format!("receiver-row-{id}");
    let card_id = format!("receiver-{id}");
    let status_id = format!("receiver-status-{id}");

    let tile = view()
        .size(rems(2.25))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_LG_PT))
        .bg(adaptive_color(Palette::device_tile_bg))
        .child(dynamic(move || {
            icon(device_kind_icon(&kind.get()))
                .size(rems(1.125))
                .color(adaptive_color(|p| p.foreground))
        }));

    let ctx_press = ctx.clone();
    let button_id = id.clone();
    let action = dynamic(move || {
        let connect = is_connect.get();
        let active = has_active.get();
        let ctx_press = ctx_press.clone();
        let button_id = button_id.clone();
        untracked(move || {
            let btn = if !active && connect {
                Button::primary()
            } else if connect {
                Button::soft_primary()
            } else {
                Button::secondary()
            };
            btn.test_id(format!("device-{button_id}"))
                .label(move || SharedString::from(row.with(|r| r.action_label.clone())))
                .optional_accessibility_label(move || {
                    Some(SharedString::from(
                        row.with(|r| format!("{}: {}", r.action_label, r.name)),
                    ))
                })
                .disabled(move || row.with(|r| !r.enabled || r.action.is_empty()))
                .with_style(|b| b.px(rems(0.875)))
                .on_press(move || {
                    if let Ok(action) = row.with_untracked(|r| r.action.parse::<Action>()) {
                        ctx_press.dispatch(UiCommand::App(action, button_id.clone()));
                    }
                })
        })
    });

    view()
        .test_id(&row_id)
        .w_full()
        .px(rems(1.0))
        .py(rems(0.75))
        .transition_colors()
        .duration(120.0)
        .hover(|s| s.bg(adaptive_color(Palette::row_hover_bg)))
        .child(
            view()
                .test_id(&card_id)
                .w_full()
                .flex_row()
                .items_center()
                .gap(rems(0.75))
                .child(tile)
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(rems(0.1875))
                        .child(
                            text(name)
                                .tooltip(reactive_tooltip(name))
                                .text_size(BODY_SMALL)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(adaptive_color(|p| p.foreground))
                                .truncate(),
                        )
                        .child(
                            view()
                                .test_id(&status_id)
                                .flex_row()
                                .items_center()
                                .gap(rems(0.375))
                                .role(AccessibilityRole::Status)
                                .label(move || {
                                    SharedString::from(
                                        row.with(|r| format!("{}: {}", r.name, r.detail)),
                                    )
                                })
                                .child(when(is_connect, || {
                                    view()
                                        .size(rems(0.375))
                                        .rounded_full()
                                        .flex_shrink_0()
                                        .bg(adaptive_color(|p| p.success))
                                }))
                                .child(
                                    text(move || row.with(|r| r.detail.clone()))
                                        .text_size(DESCRIPTION_SMALL)
                                        .text_color(adaptive_color(|p| p.muted_foreground)),
                                ),
                        ),
                )
                .child(view().flex_shrink_0().child(action)),
        )
}

fn render_other_device(_ctx: &UiContext, row: ReadSignal<DeviceRow>, id: String) -> View {
    let kind = computed(move || row.with(|r| r.device_kind.clone()));
    let status = computed(move || row.with(|r| r.status.clone()));
    let name = computed(move || SharedString::from(row.with(|r| r.name.clone())));
    let row_id = format!("receiver-row-{id}");
    let status_id = format!("receiver-status-{id}");

    let status_text = computed(move || {
        SharedString::from(row.with(|r| {
            if matches!(r.status.as_str(), "unavailable" | "failed") {
                r.detail.clone()
            } else {
                r.action_label.clone()
            }
        }))
    });

    let tile = view()
        .size(rems(2.0))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_MD_PT))
        .bg(adaptive_color(Palette::device_tile_muted_bg))
        .child(dynamic(move || {
            icon(device_kind_icon(&kind.get()))
                .size(rems(0.9375))
                .color(adaptive_color(|p| p.muted_foreground))
        }));

    view()
        .test_id(&row_id)
        .w_full()
        .flex_row()
        .items_center()
        .px(rems(1.0))
        .py(rems(0.625))
        .gap(rems(0.75))
        .child(tile)
        .child(
            text(name)
                .flex_1()
                .min_w(px(0.0))
                .tooltip(reactive_tooltip(name))
                .text_size(BODY_SMALL)
                .font_weight(FontWeight::MEDIUM)
                .text_color(adaptive_color(|p| p.foreground))
                .truncate(),
        )
        .child(
            view()
                .test_id(&status_id)
                .flex_shrink_0()
                .role(AccessibilityRole::Status)
                .label(move || {
                    SharedString::from(row.with(|r| format!("{}: {}", r.name, r.detail)))
                })
                .child(
                    text(status_text)
                        .text_size(DESCRIPTION_SMALL)
                        .text_color(move || {
                            if status.get() == "failed" {
                                adaptive_color(|p| p.danger)
                            } else {
                                adaptive_color(|p| p.muted_foreground)
                            }
                        }),
                ),
        )
}
