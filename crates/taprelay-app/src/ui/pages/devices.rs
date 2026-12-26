use crate::{
    presenter::{action::Action, presentation::DeviceRow},
    ui::context::{UiCommand, UiContext},
};
use nsh_core::prelude::*;
use taprelay_ui::{
    Button, Card, IconName, PageScroll, adaptive_color, empty_state, icon, reactive_tooltip,
    typography::{BODY_SMALL, DESCRIPTION_SMALL},
};

pub fn render_devices(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let devices = computed(move || ui.with(|u| u.paired_devices.clone()));
    let empty = computed(move || devices.with(Vec::is_empty));
    let ctx_empty = ctx.clone();
    let ctx_rows = ctx.clone();
    let list = when(empty, move || {
        empty_state()
            .test_id("receiver-empty")
            .child(
                icon(IconName::Bluetooth)
                    .size(rems(1.25))
                    .color(adaptive_color(|p| p.muted_foreground)),
            )
            .child(super::render_discovery_status(&ctx_empty))
    })
    .otherwise(move || {
        let ctx = ctx_rows.clone();
        Card::new()
            .padding(px(0.0))
            .gap(px(0.0))
            .with_style(|v| v.px(rems(1.0)))
            .child(each(
                move || devices.get(),
                |row: &DeviceRow| row.id.clone(),
                move |row, index| {
                    let id = row.with_untracked(|r| r.id.clone());
                    view()
                        .test_id(&format!("receiver-row-{id}"))
                        .w_full()
                        .py(rems(0.75))
                        .border_t(move || px(if index.get() == 0 { 0.0 } else { 1.0 }))
                        .border_color(adaptive_color(|p| p.border))
                        .child(render_device(&ctx, row, id))
                },
            ))
    });

    PageScroll::new()
        .test_id("devices")
        .padding(px(0.0))
        .child(list)
        .into_element()
}

fn render_device(ctx: &UiContext, row: ReadSignal<DeviceRow>, id: String) -> View {
    let state = computed(move || row.with(|r| (r.device_kind.clone(), r.status.clone())));
    let glyph = dynamic(move || {
        let (kind, status) = state.get();
        let (ic, color) = match status.as_str() {
            "ready" => (IconName::CircleCheck, adaptive_color(|p| p.success)),
            "failed" => (IconName::CircleAlert, adaptive_color(|p| p.danger)),
            "busy" => (IconName::Loader, adaptive_color(|p| p.muted_foreground)),
            _ => {
                let kind_icon = match kind.as_str() {
                    "tablet" => IconName::Tablet,
                    "phone" => IconName::Smartphone,
                    "computer" => IconName::Monitor,
                    _ => IconName::Bluetooth,
                };
                (kind_icon, adaptive_color(|p| p.muted_foreground))
            }
        };
        icon(ic)
            .size(rems(1.25))
            .color(color)
            .spin(status == "busy")
    });

    let name = computed(move || SharedString::from(row.with(|r| r.name.clone())));
    let ctx_press = ctx.clone();
    let card_id = format!("receiver-{id}");
    let status_id = format!("receiver-status-{id}");
    let action = Button::secondary()
        .test_id(format!("device-{id}"))
        .full_width()
        .label(move || SharedString::from(row.with(|r| r.action_label.clone())))
        .optional_accessibility_label(move || {
            Some(SharedString::from(
                row.with(|r| format!("{}: {}", r.action_label, r.name)),
            ))
        })
        .disabled(move || row.with(|r| !r.enabled || r.action.is_empty()))
        .on_press(move || {
            if let Ok(action) = row.with_untracked(|r| r.action.parse::<Action>()) {
                ctx_press.dispatch(UiCommand::App(action, id.clone()));
            }
        });

    view()
        .test_id(&card_id)
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(0.75))
        .child(view().flex_shrink_0().child(glyph))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(rems(0.25))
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
                        .role(AccessibilityRole::Status)
                        .label(move || {
                            SharedString::from(row.with(|r| format!("{}: {}", r.name, r.detail)))
                        })
                        .child(
                            text(move || row.with(|r| r.detail.clone()))
                                .text_size(DESCRIPTION_SMALL)
                                .text_color(adaptive_color(|p| p.muted_foreground)),
                        ),
                ),
        )
        .child(view().w(rems(8.0)).flex_shrink_0().child(action))
}
