use crate::presenter::{action::Action, presentation::DeviceRow};
use nsh_core::prelude::*;
use taprelay_ui::{
    Button, Card, IconName, PageScroll, adaptive_color, icon, styled_tooltip,
    typography::{BODY_SMALL, DESCRIPTION},
};

use crate::ui::context::{UiCommand, UiContext};

pub fn render_devices(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let devices = computed(move || ui.with(|u| u.paired_devices.clone()));
    let show_empty = computed(move || ui.with(|u| u.paired_devices.is_empty() && !u.scanning));
    let locale = computed(move || ui.with(|u| u.locale.clone()));

    let ctx_rows = ctx.clone();
    let device_rows = each(
        move || devices.get(),
        |row: &DeviceRow| row.id.clone(),
        move |row, _| {
            let row_id = row.with_untracked(|r| r.id.clone());
            let outer_id = format!("receiver-row-{row_id}");
            let card_id = format!("receiver-{row_id}");
            let status_id = format!("receiver-status-{row_id}");
            let hint_id = format!("device-action-hint-{row_id}");
            let button_id = format!("device-{row_id}");

            let kind_memo = computed(move || row.with(|r| r.device_kind.clone()));
            let name_memo = computed(move || row.with(|r| r.name.clone()));
            let status_memo = computed(move || {
                row.with(|r| (r.status.clone(), r.name.clone(), r.detail.clone()))
            });

            let kind_icon = dynamic(move || {
                let kind = kind_memo.get();
                untracked(move || {
                    let ic = match kind.as_str() {
                        "tablet" => IconName::Tablet,
                        "phone" => IconName::Smartphone,
                        "computer" => IconName::Monitor,
                        _ => IconName::Bluetooth,
                    };
                    icon(ic)
                        .size(rems(1.25))
                        .color(adaptive_color(|p| p.foreground))
                        .into_element()
                })
            });

            let status_badge = dynamic(move || {
                let (status, name, detail) = status_memo.get();
                let id = status_id.clone();
                untracked(move || {
                    let (ic, color, spin) = match status.as_str() {
                        "ready" => (IconName::CircleCheck, adaptive_color(|p| p.success), false),
                        "busy" => (
                            IconName::Loader,
                            adaptive_color(|p| p.muted_foreground),
                            true,
                        ),
                        "failed" => (IconName::CircleAlert, adaptive_color(|p| p.danger), false),
                        "linked" => (
                            IconName::BluetoothConnected,
                            adaptive_color(|p| p.info),
                            false,
                        ),
                        "paired" => (
                            IconName::Link2,
                            adaptive_color(|p| p.muted_foreground),
                            false,
                        ),
                        _ => (
                            IconName::BluetoothOff,
                            adaptive_color(|p| p.muted_foreground),
                            false,
                        ),
                    };
                    let mut badge = view()
                        .test_id(&id)
                        .role(AccessibilityRole::Status)
                        .label(format!("{name}: {detail}"))
                        .w(rems(2.0))
                        .h(rems(2.0))
                        .flex_shrink(0.0)
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .child(icon(ic).size(rems(1.125)).color(color).spin(spin));
                    if !detail.is_empty() {
                        badge = badge.tooltip(styled_tooltip(detail));
                    }
                    badge.into_element()
                })
            });

            let ctx_btn = ctx_rows.clone();
            let action_box = dynamic(move || {
                let _loc = locale.get();
                let current = row.get();
                let ctx_b = ctx_btn.clone();
                let hint_test_id = hint_id.clone();
                let btn_test_id = button_id.clone();
                untracked(move || {
                    let action: Action = current.action.parse().unwrap_or(Action::Device);
                    let action_label = if current.action.is_empty() {
                        ctx_b.tr("receiver.connect")
                    } else {
                        current.action_label.clone()
                    };
                    let disabled = !current.enabled || current.action.is_empty();
                    let aria_label = format!("{action_label}: {}", current.name);
                    let target_id = current.id;

                    let mut wrapper = view().test_id(&hint_test_id).w(rems(8.25)).flex_shrink(0.0);
                    if !current.action_label.is_empty() {
                        wrapper = wrapper.tooltip(styled_tooltip(current.action_label));
                    }
                    wrapper
                        .child(
                            Button::secondary()
                                .test_id(btn_test_id)
                                .full_width()
                                .label(SharedString::from(action_label))
                                .accessibility_label(aria_label)
                                .disabled(disabled)
                                .on_press(move || {
                                    ctx_b.dispatch(UiCommand::App(action, target_id.clone()))
                                }),
                        )
                        .into_element()
                })
            });

            view().test_id(&outer_id).w_full().child(
                Card::new()
                    .test_id(card_id)
                    .with_style(|v| v.flex_row().items_center().gap(rems(0.75)))
                    .child(view().flex_shrink(0.0).child(kind_icon))
                    .child(
                        view().flex_1().min_w(px(0.0)).child(
                            text(move || name_memo.get())
                                .text_size(BODY_SMALL)
                                .text_color(adaptive_color(|p| p.foreground))
                                .truncate(),
                        ),
                    )
                    .child(status_badge)
                    .child(action_box),
            )
        },
    );

    let ctx_empty = ctx.clone();
    let empty_caption = when(show_empty, move || {
        let ctx_e = ctx_empty.clone();
        text(move || ctx_e.tr("receiver.empty"))
            .text_size(DESCRIPTION)
            .text_color(adaptive_color(|p| p.muted_foreground))
    });

    PageScroll::new()
        .test_id("devices")
        .padding(px(0.0))
        .gap(rems(0.75))
        .child(device_rows)
        .child(empty_caption)
        .into_element()
}
