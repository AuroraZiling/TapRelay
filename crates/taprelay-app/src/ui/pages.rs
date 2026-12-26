pub mod bindings;
pub mod devices;
pub mod environment;
pub mod groups;
pub mod mappings;
pub mod overview;
pub mod settings;
pub mod wizard;

use crate::presenter::action::Action;
use nsh_core::prelude::*;
use taprelay_ui::{
    ActionAlert, Button, IconName, ShimmerText, StatusCard, StatusTone, Tag, adaptive_color,
    typography::DESCRIPTION,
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
            (cfg!(windows) && !u.elevated)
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
            let tag = if is_available {
                Tag::primary().icon(IconName::Bluetooth)
            } else {
                Tag::danger().icon(IconName::BluetoothOff)
            };
            tag.label(label).into_element()
        })
    })
    .into_element()
}

pub(crate) fn render_receiver_description(
    ctx: &UiContext,
    outer_test_id: Option<&'static str>,
) -> AnyElement {
    let ui = ctx.ui;
    let has_devices = computed(move || {
        ui.with(|u| !u.paired_devices.is_empty() && !u.discovery_status.is_empty())
    });
    let ctx = ctx.clone();
    when(has_devices, move || {
        let status = render_discovery_status(&ctx);
        if let Some(id) = outer_test_id {
            view().test_id(id).child(status).into_element()
        } else {
            status
        }
    })
    .into_element()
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
    let ctx_copy = ctx.clone();
    let diagnostics = ctx.tr("diagnostics.copy");
    let ctx_refresh = ctx.clone();
    let refresh = ctx.tr("receiver.refresh");
    let ctx_settings = ctx.clone();
    let settings = SharedString::from(ctx.tr("receiver.open.settings"));

    vec![
        Button::ghost()
            .test_id("copy-connection-diagnostics")
            .icon(IconName::ScrollText)
            .tooltip(diagnostics.clone())
            .accessibility_label(diagnostics)
            .on_press(move || ctx_copy.dispatch(UiCommand::CopyDiagnostics))
            .into_element(),
        Button::ghost()
            .test_id("receiver-refresh")
            .icon(IconName::RefreshCw)
            .tooltip(refresh.clone())
            .accessibility_label(refresh)
            .disabled(scanning)
            .on_press(move || ctx_refresh.dispatch(UiCommand::App(Action::Refresh, String::new())))
            .into_element(),
        Button::secondary()
            .test_id("receiver-settings")
            .label(settings.clone())
            .accessibility_label(settings)
            .on_press(move || {
                ctx_settings.dispatch(UiCommand::App(Action::BluetoothSettings, String::new()))
            })
            .into_element(),
    ]
}

pub(crate) fn render_receiver_status_card(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let device_name = computed(move || SharedString::from(ui.with(|u| u.device_name.clone())));
    let stage = computed(move || SharedString::from(ui.with(|u| u.stage.clone())));
    let tone = computed(move || status_tone(ui.with(|u| u.state_color)));
    let listening = computed(move || ui.with(|u| u.listening));
    let busy = computed(move || ui.with(|u| u.busy));
    let not_ready = computed(move || ui.with(|u| !u.ready));
    let show_retry = computed(move || ui.with(|u| u.state_color != 0));
    let problem_busy = computed(move || ui.with(|u| u.problem_busy));

    let ctx_caption = ctx.clone();
    let ctx_listen = ctx.clone();
    let ctx_test_lbl = ctx.clone();
    let ctx_test_press = ctx.clone();
    let ctx_retry = ctx.clone();

    let listen_button = dynamic(move || {
        let is_listening = listening.get();
        let ctx_lbl = ctx_listen.clone();
        let ctx_a11y = ctx_listen.clone();
        let ctx_press = ctx_listen.clone();
        untracked(move || {
            let key = if is_listening {
                "listening.stop"
            } else {
                "listening.start"
            };
            Button::primary()
                .test_id("listen")
                .icon(if is_listening {
                    IconName::Square
                } else {
                    IconName::Play
                })
                .icon_scale(0.875)
                .label(move || SharedString::from(ctx_lbl.tr(key)))
                .optional_accessibility_label(move || Some(SharedString::from(ctx_a11y.tr(key))))
                .disabled(busy)
                .on_press(move || ctx_press.dispatch(UiCommand::App(Action::Listen, String::new())))
        })
    });

    let ctx_test_a11y = ctx_test_lbl.clone();
    let test_button = Button::secondary()
        .test_id("test-receiver")
        .label(move || SharedString::from(ctx_test_lbl.tr("receiver.test")))
        .optional_accessibility_label(move || {
            Some(SharedString::from(ctx_test_a11y.tr("receiver.test")))
        })
        .disabled(not_ready)
        .on_press(move || ctx_test_press.dispatch(UiCommand::App(Action::Test, String::new())));

    let locale = computed(move || ui.with(|u| u.locale.clone()));
    let retry_button = when(show_retry, move || {
        let ctx_r = ctx_retry.clone();
        dynamic(move || {
            let _loc = locale.get();
            let ctx_press = ctx_r.clone();
            let label = untracked(|| ctx_press.tr("common.retry"));
            untracked(move || {
                Button::ghost()
                    .test_id("retry-receiver")
                    .icon(IconName::RotateCw)
                    .tooltip(label.clone())
                    .accessibility_label(label)
                    .disabled(problem_busy)
                    .on_press(move || {
                        ctx_press.dispatch(UiCommand::App(Action::Retry, String::new()))
                    })
                    .into_element()
            })
        })
    });

    let controls_row = view()
        .flex_row()
        .items_center()
        .flex_wrap()
        .flex_shrink(0.0)
        .gap(rems(0.75))
        .pt(rems(0.25))
        .child(listen_button)
        .child(test_button)
        .child(retry_button);

    StatusCard::new(device_name, tone, stage)
        .caption(move || SharedString::from(ctx_caption.tr("receiver.current")))
        .ripples(ctx.ripples)
        .extra(controls_row)
        .test_id("receiver-status")
        .into_element()
}
