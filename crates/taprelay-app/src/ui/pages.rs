pub mod bindings;
pub mod devices;
pub mod environment;
pub mod groups;
pub mod mappings;
pub mod overview;
pub mod settings;
pub mod wizard;

use crate::presenter::action::Action;
use nsh_base::{MenuEvent, MenuPresentation, menu, menu_item};
use nsh_core::prelude::*;
use taprelay_ui::{
    ActionAlert, Button, IconName, Palette, RADIUS_LG_PT, RADIUS_SM_PT, ShimmerText, StatusTone,
    Tag, TooltipGroup, adaptive_color,
    typography::{CONTROL_LINE_HEIGHT, CONTROL_SMALL, DESCRIPTION, DESCRIPTION_COMPACT},
};

use super::context::{UiCommand, UiContext};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActiveRoute {
    Environment,
    Wizard,
    Overview,
    Bindings,
    Mappings,
    Devices,
    Settings,
    Groups,
}

pub fn render_active_page(ctx: &UiContext) -> AnyElement {
    let ctx = ctx.clone();
    let route = computed({
        let ui = ctx.ui;
        move || {
            ui.with(|u| match u.mode {
                0 | 3 => ActiveRoute::Environment,
                1 => ActiveRoute::Wizard,
                _ => match u.page {
                    0 => ActiveRoute::Overview,
                    1 if u.mapping.open => ActiveRoute::Mappings,
                    1 => ActiveRoute::Bindings,
                    2 => ActiveRoute::Devices,
                    3 => ActiveRoute::Settings,
                    _ => ActiveRoute::Groups,
                },
            })
        }
    });

    dynamic(move || {
        let current = route.get();
        let ctx = ctx.clone();
        untracked(move || match current {
            ActiveRoute::Environment => environment::render_environment(&ctx),
            ActiveRoute::Wizard => wizard::render_wizard(&ctx),
            ActiveRoute::Overview => overview::render_overview(&ctx),
            ActiveRoute::Bindings => bindings::render_bindings(&ctx),
            ActiveRoute::Mappings => mappings::render_mappings(&ctx),
            ActiveRoute::Devices => devices::render_devices(&ctx),
            ActiveRoute::Settings => settings::render_settings(&ctx),
            ActiveRoute::Groups => groups::render_groups(&ctx),
        })
    })
    .into_element()
}

pub(crate) fn status_tone(state_color: i32) -> StatusTone {
    match state_color {
        0 => StatusTone::Connected,
        1 => StatusTone::Disconnected,
        2 => StatusTone::Warning,
        _ => StatusTone::Error,
    }
}

pub(crate) fn needs_permission_alert(ctx: &UiContext) -> Memo<bool> {
    let ui = ctx.ui;
    computed(move || {
        ui.with(|u| {
            (cfg!(windows)
                && !u.elevated
                && !u.update_status.blocks_elevation(u.update_dialog_open))
                || (cfg!(target_os = "macos") && !u.input_permissions_ready)
        })
    })
}

pub(crate) fn render_admin_alert(ctx: &UiContext) -> AnyElement {
    let privacy = ctx
        .ui
        .with_untracked(|u| u.capabilities.privacy_permissions);
    let ctx_msg = ctx.clone();
    let ctx_btn_lbl = ctx.clone();
    let ctx_press = ctx.clone();

    if privacy {
        let ctx_a11y = ctx.clone();
        ActionAlert::error(move || SharedString::from(ctx_msg.tr("permissions.mac.hint")))
            .test_id("permissions-alert")
            .action(
                Button::ghost()
                    .test_id("input-permissions")
                    .label(move || SharedString::from(ctx_btn_lbl.tr("common.open_settings")))
                    .optional_accessibility_label(move || {
                        Some(SharedString::from(ctx_a11y.tr("common.open_settings")))
                    })
                    .on_press(move || {
                        ctx_press.dispatch(UiCommand::App(Action::Elevate, String::new()))
                    }),
            )
            .into_element()
    } else {
        let ctx_a11y = ctx.clone();
        view()
            .test_id("admin-alert")
            .flex_row()
            .items_center()
            .gap(rems(0.5))
            .flex_shrink_0()
            .child(
                taprelay_ui::icon(IconName::Info)
                    .size(rems(0.875))
                    .color(adaptive_color(|p| p.muted_foreground)),
            )
            .child(
                text(move || ctx_msg.tr("permissions.warning"))
                    .text_size(taprelay_ui::typography::DESCRIPTION_SMALL)
                    .text_color(adaptive_color(|p| p.muted_foreground))
                    .flex_1(),
            )
            .child(
                Button::link()
                    .small()
                    .test_id("elevate")
                    .label(move || SharedString::from(ctx_btn_lbl.tr("permissions.restart.short")))
                    .optional_accessibility_label(move || {
                        Some(SharedString::from(ctx_a11y.tr("permissions.restart.short")))
                    })
                    .on_press(move || {
                        ctx_press.dispatch(UiCommand::App(Action::Elevate, String::new()))
                    }),
            )
            .into_element()
    }
}

pub(crate) fn render_bluetooth_status(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let available = computed(move || ui.with(|u| u.bluetooth_available));
    let label = computed(move || SharedString::from(ui.with(|u| u.adapter_label.clone())));

    dynamic(move || {
        let is_available = available.get();
        untracked(move || {
            if is_available {
                view()
                    .role(AccessibilityRole::Status)
                    .label(label)
                    .flex_row()
                    .items_center()
                    .flex_shrink_0()
                    .px(rems(0.5))
                    .py(rems(0.1875))
                    .gap(rems(0.3125))
                    .rounded_full()
                    .bg(adaptive_color(Palette::scope_pill_bg))
                    .child(
                        taprelay_ui::icon(IconName::Bluetooth)
                            .size(rems(0.75))
                            .color(adaptive_color(|p| p.success)),
                    )
                    .child(
                        text(label)
                            .text_size(DESCRIPTION_COMPACT)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(adaptive_color(|p| p.muted_foreground))
                            .truncate(),
                    )
                    .into_element()
            } else {
                Tag::danger()
                    .icon(IconName::BluetoothOff)
                    .label(label)
                    .into_element()
            }
        })
    })
    .into_element()
}

pub(crate) fn render_receiver_description(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let has_devices = computed(move || {
        ui.with(|u| !u.paired_devices.is_empty() && !u.discovery_status.is_empty())
    });
    let ctx = ctx.clone();
    when(has_devices, move || render_discovery_status(&ctx)).into_element()
}

fn render_discovery_status(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let scanning = computed(move || ui.with(|u| u.scanning));
    let status = computed(move || SharedString::from(ui.with(|u| u.discovery_status.clone())));

    view()
        .test_id("receiver-discovery-status")
        .role(AccessibilityRole::Status)
        .label(status)
        .child(
            when(scanning, move || {
                ShimmerText::new(status)
                    .active(scanning)
                    .text_size(DESCRIPTION)
                    .test_id("receiver-discovery-shimmer")
            })
            .otherwise(move || {
                text(status)
                    .text_size(DESCRIPTION)
                    .text_color(adaptive_color(|p| p.muted_foreground))
            }),
        )
        .into_element()
}

pub(crate) fn render_copy_diagnostics_button(ctx: &UiContext) -> Button {
    let ctx_lbl = ctx.clone();
    let ctx_a11y = ctx.clone();
    let ctx_press = ctx.clone();
    Button::ghost()
        .test_id("copy-connection-diagnostics")
        .label(move || SharedString::from(ctx_lbl.tr("diagnostics.copy")))
        .optional_accessibility_label(move || {
            Some(SharedString::from(ctx_a11y.tr("diagnostics.copy")))
        })
        .on_press(move || ctx_press.dispatch(UiCommand::CopyDiagnostics))
}

pub(crate) fn render_receiver_actions(ctx: &UiContext) -> Vec<AnyElement> {
    let ui = ctx.ui;
    let scanning = computed(move || ui.with(|u| u.scanning));
    let tips = TooltipGroup::row();
    let ctx_copy = ctx.clone();
    let diagnostics = SharedString::from(ctx.tr("diagnostics.copy"));
    let ctx_refresh = ctx.clone();
    let refresh = SharedString::from(ctx.tr("receiver.refresh"));
    let ctx_settings = ctx.clone();
    let settings = SharedString::from(ctx.tr("receiver.open.settings"));
    let more = SharedString::from(ctx.tr("common.more_actions"));
    let menu_open = signal(false);

    let refresh_btn = Button::ghost()
        .small()
        .test_id("receiver-refresh")
        .grouped_tooltip(tips, refresh.clone())
        .accessibility_label(refresh)
        .disabled(scanning)
        .with_style(|b| b.size(rems(1.75)).px(px(0.0)).py(px(0.0)))
        .child(dynamic(move || {
            taprelay_ui::icon(IconName::RefreshCw)
                .size(rems(1.0))
                .color(adaptive_color(|p| p.foreground))
                .spin(scanning.get() && !reduce_motion())
        }))
        .on_press(move || ctx_refresh.dispatch(UiCommand::App(Action::Refresh, String::new())));

    let settings_btn = Button::secondary()
        .small()
        .test_id("receiver-settings")
        .label(settings.clone())
        .accessibility_label(settings)
        .on_press(move || {
            ctx_settings.dispatch(UiCommand::App(Action::BluetoothSettings, String::new()))
        });

    let more_trigger = Button::ghost()
        .small()
        .test_id("receiver-more")
        .icon(IconName::Ellipsis)
        .selected(menu_open)
        .expanded(move || Some(menu_open.get()))
        .has_popup(true)
        .grouped_tooltip(tips, more.clone())
        .accessibility_label(more);

    let more_menu = menu()
        .presentation(MenuPresentation::Popover)
        .placement(Placement::Bottom)
        .align(Align::End)
        .offset(px(4.0))
        .on_open_change(move |ev: &MenuEvent| {
            if let MenuEvent::OpenChange(open, _) = ev {
                menu_open.set(*open);
            }
        })
        .popup_style(|s| {
            let s = s
                .min_w(rems(11.5))
                .p(rems(0.25))
                .rounded(px(RADIUS_LG_PT))
                .bg(adaptive_color(|p| p.popover))
                .border_1()
                .border_color(adaptive_color(|p| p.border))
                .shadow_lg();
            if reduce_motion() {
                s
            } else {
                s.transition_all().duration(150.0).ease_out()
            }
        })
        .popup_starting_style(|s| {
            if reduce_motion() {
                s
            } else {
                s.opacity(0.0).scale(0.96).translate_y(px(-4.0))
            }
        })
        .popup_ending_style(|s| {
            if reduce_motion() {
                s
            } else {
                s.opacity(0.0).scale(0.96).translate_y(px(-4.0))
            }
        })
        .trigger(more_trigger)
        .child(
            menu_item()
                .test_id("copy-connection-diagnostics")
                .accessibility_label(diagnostics.clone())
                .on_select(move || ctx_copy.dispatch(UiCommand::CopyDiagnostics))
                .w_full()
                .flex_row()
                .items_center()
                .gap(rems(0.5))
                .px(rems(0.5))
                .py(rems(0.375))
                .rounded(px(RADIUS_SM_PT))
                .select_none()
                .hover(|s| s.bg(adaptive_color(|p| p.accent)))
                .focus(|s| s.bg(adaptive_color(|p| p.accent)))
                .active(|s| s.bg(adaptive_color(|p| p.secondary_active)))
                .child(
                    taprelay_ui::icon(IconName::ScrollText)
                        .small()
                        .color(adaptive_color(|p| p.muted_foreground)),
                )
                .child(
                    text(diagnostics)
                        .flex_1()
                        .text_size(CONTROL_SMALL)
                        .line_height(CONTROL_LINE_HEIGHT)
                        .text_color(adaptive_color(|p| p.popover_foreground))
                        .truncate(),
                ),
        );

    vec![
        view()
            .flex_row()
            .items_center()
            .gap(rems(0.5))
            .flex_shrink_0()
            .child(settings_btn)
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.25))
                    .flex_shrink_0()
                    .child(refresh_btn)
                    .child(more_menu),
            )
            .into_element(),
    ]
}

pub(crate) fn render_test_button(ctx: &UiContext) -> Button {
    let ui = ctx.ui;
    let label = ctx.clone();
    let press = ctx.clone();
    let title = computed(move || SharedString::from(label.tr("receiver.test")));
    Button::secondary()
        .test_id("test-receiver")
        .label(title)
        .optional_accessibility_label(move || Some(title.get()))
        .disabled(move || ui.with(|u| !u.ready))
        .on_press(move || press.dispatch(UiCommand::App(Action::Test, String::new())))
}
