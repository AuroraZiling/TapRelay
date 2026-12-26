pub mod updates;

use crate::{
    platform::desktop::{BluetoothPermission, NotificationPermission},
    presenter::action::Action,
};
use nsh_base::{
    MenuPresentation, SelectEntry, SelectItem, SelectValue, SwitchElement, TooltipElement, select,
    switch, tooltip,
};
use nsh_core::{LineHeight, prelude::*};
use taprelay_ui::{
    Button, Card, IconName, PageScroll, RADIUS_LG_PT, RADIUS_MD_PT, RADIUS_SM_PT, SegmentOption,
    SegmentedControl, Tag, TagTone, adaptive_color, app_icon, chevron_down, icon,
    typography::{
        BODY_SMALL, CONTROL_SMALL, DESCRIPTION, DESCRIPTION_COMPACT, DESCRIPTION_SMALL, TITLE_SMALL,
    },
};

use crate::ui::context::{UiCommand, UiContext};

pub fn render_settings(ctx: &UiContext) -> AnyElement {
    let inner = view()
        .w_full()
        .pr(rems(0.75))
        .gap(rems(1.75))
        .child(render_appearance_section(ctx))
        .child(render_passthrough_section(ctx))
        .child(render_startup_section(ctx))
        .child(render_permissions_section(ctx))
        .child(render_notifications_section(ctx))
        .child(render_about_section(ctx));

    PageScroll::new()
        .padding(px(0.0))
        .gap(px(0.0))
        .test_id("settings")
        .child(inner)
        .into_element()
}

fn render_appearance_section(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let language_options_memo = computed(move || ui.with(|u| u.language_options.clone()));
    let language_option_keys = computed(move || {
        language_options_memo.with(|opts| opts.iter().map(|o| o.value.clone()).collect::<Vec<_>>())
    });
    let theme_selected = computed(move || ui.with(|u| u.theme_choice));
    let language_selected = computed(move || ui.with(|u| u.language_choice));

    let themes_control = {
        let ctx_sys = ctx.clone();
        let ctx_light = ctx.clone();
        let ctx_dark = ctx.clone();
        let ctx_a11y = ctx.clone();
        let ctx_change = ctx.clone();
        let options = [
            SegmentOption::new(0, move || SharedString::from(ctx_sys.tr("theme.system")))
                .icon(IconName::Monitor)
                .test_id("theme-0"),
            SegmentOption::new(1, move || SharedString::from(ctx_light.tr("theme.light")))
                .icon(IconName::Sun)
                .test_id("theme-1"),
            SegmentOption::new(2, move || SharedString::from(ctx_dark.tr("theme.dark")))
                .icon(IconName::Moon)
                .test_id("theme-2"),
        ];
        SegmentedControl::new(theme_selected, options)
            .test_id("theme-options")
            .accessibility_label(move || SharedString::from(ctx_a11y.tr("settings.theme")))
            .on_change(move |choice: &i32| {
                let name = match *choice {
                    1 => "light",
                    2 => "dark",
                    _ => "system",
                };
                ctx_change.dispatch(UiCommand::App(Action::Theme, name.to_owned()));
            })
            .into_element()
    };

    let languages_control = {
        let ctx = ctx.clone();
        dynamic(move || {
            let keys = language_option_keys.get();
            let ctx = ctx.clone();
            untracked(move || {
                let options: Vec<SegmentOption<i32>> = if keys.is_empty() {
                    let ctx_sys = ctx.clone();
                    vec![
                        SegmentOption::new(0, move || {
                            SharedString::from(ctx_sys.tr("language.system"))
                        })
                        .icon(IconName::Globe)
                        .test_id("language-0"),
                        SegmentOption::new(1, "English")
                            .icon(IconName::Languages)
                            .test_id("language-1"),
                        SegmentOption::new(2, "简体中文")
                            .icon(IconName::Languages)
                            .test_id("language-2"),
                    ]
                } else {
                    keys.iter()
                        .enumerate()
                        .map(|(index, value)| {
                            let icon = if value == "system" {
                                IconName::Globe
                            } else {
                                IconName::Languages
                            };
                            SegmentOption::new(index as i32, move || {
                                language_options_memo.with(|opts| {
                                    SharedString::from(
                                        opts.get(index)
                                            .map(|o| o.label.clone())
                                            .unwrap_or_default(),
                                    )
                                })
                            })
                            .icon(icon)
                            .test_id(format!("language-{index}"))
                        })
                        .collect()
                };
                let ctx_a11y = ctx.clone();
                let ctx_change = ctx.clone();
                SegmentedControl::new(language_selected, options)
                    .test_id("language-options")
                    .accessibility_label(move || {
                        SharedString::from(ctx_a11y.tr("settings.language"))
                    })
                    .on_change(move |choice: &i32| {
                        let idx = (*choice).max(0) as usize;
                        let value = ui.with_untracked(|u| {
                            u.language_options
                                .get(idx)
                                .map(|o| o.value.clone())
                                .unwrap_or_else(|| match idx {
                                    1 => "en".to_owned(),
                                    2 => "zh-CN".to_owned(),
                                    _ => "system".to_owned(),
                                })
                        });
                        ctx_change.dispatch(UiCommand::App(Action::Language, value));
                    })
                    .into_element()
            })
        })
    };

    let ctx_title = ctx.clone();
    Card::new()
        .test_id("settings.appearance")
        .title(move || SharedString::from(ctx_title.tr("settings.appearance")))
        .child(setting_row(
            "theme",
            setting_text(ctx, "settings.theme", "settings.theme.hint"),
            view().flex_shrink_0().child(themes_control),
        ))
        .child(setting_row(
            "language",
            setting_text(ctx, "settings.language", "settings.language.hint"),
            view().flex_shrink_0().child(languages_control),
        ))
        .into_element()
}

fn render_passthrough_section(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let ctx_title = ctx.clone();

    Card::new()
        .test_id("settings.passthrough")
        .title(move || SharedString::from(ctx_title.tr("settings.passthrough")))
        .child(setting_toggle_row(
            ctx,
            "overlay",
            "settings.passthrough_overlay",
            "settings.passthrough_overlay_hint",
            move || ui.with(|u| u.passthrough_overlay),
            false,
            Action::SetPassthroughOverlay,
        ))
        .child(setting_row(
            "rate-options",
            setting_text(
                ctx,
                "settings.passthrough.mouse.report.rate",
                "settings.passthrough.mouse.report.rate.hint",
            ),
            render_report_rate_select(ctx),
        ))
        .child(setting_toggle_row(
            ctx,
            "reverse-scroll",
            "settings.passthrough.reverse.scroll",
            "settings.passthrough.reverse.scroll.hint",
            move || ui.with(|u| u.passthrough_reverse_scroll),
            false,
            Action::SetPassthroughReverseScroll,
        ))
        .into_element()
}

fn render_report_rate_select(ctx: &UiContext) -> AnyElement {
    const RATES: [i32; 6] = [0, 60, 125, 250, 500, 1000];
    let ui = ctx.ui;

    let items = computed({
        let ctx = ctx.clone();
        move || {
            let auto_label = ctx.tr("common.auto");
            RATES
                .into_iter()
                .map(|rate| {
                    let title = if rate == 0 {
                        auto_label.clone()
                    } else {
                        format!("{rate} Hz")
                    };
                    SelectItem::new(rate.to_string(), title)
                })
                .collect::<Vec<_>>()
        }
    });

    let selected_value = computed(move || {
        SharedString::from(ui.with(|u| u.passthrough_mouse_report_rate.to_string()))
    });

    let selected_label = computed({
        let ctx = ctx.clone();
        move || {
            let rate = ui.with(|u| u.passthrough_mouse_report_rate);
            if rate == 0 {
                SharedString::from(ctx.tr("common.auto"))
            } else {
                SharedString::from(format!("{rate} Hz"))
            }
        }
    });

    let trigger = view()
        .test_id("report-rate")
        .w_full()
        .h(rems(1.875))
        .px(rems(0.625))
        .gap(rems(0.375))
        .flex_row()
        .items_center()
        .justify_between()
        .rounded(px(RADIUS_MD_PT))
        .bg(adaptive_color(|p| p.group_box))
        .border_1()
        .border_color(adaptive_color(|p| p.border))
        .cursor_pointer()
        .select_none()
        .transition_colors()
        .duration(120.0)
        .hover(|s| s.bg(adaptive_color(|p| p.secondary_hover)))
        .focus_visible(|s| s.ring(px(2.0)).ring_color(adaptive_color(|p| p.ring)))
        .child(
            text(move || selected_label.get())
                .flex_1()
                .min_w(px(0.0))
                .text_size(CONTROL_SMALL)
                .text_color(adaptive_color(|p| p.foreground))
                .truncate(),
        )
        .child(
            chevron_down()
                .xsmall()
                .color(adaptive_color(|p| p.muted_foreground)),
        );

    let ctx_a11y = ctx.clone();
    let ctx_group = ctx.clone();
    let ctx_change = ctx.clone();

    let sel = select()
        .presentation(MenuPresentation::Popover)
        .cover(Some(false))
        .offset(px(4.0))
        .items(move || items.get())
        .value(move || SelectValue::Controlled(Some(selected_value.get())))
        .accessibility_label(move || {
            Some(SharedString::from(
                ctx_a11y.tr("settings.passthrough.mouse.report.rate"),
            ))
        })
        .popup_style(|s| {
            s.min_w(rems(8.0))
                .p(rems(0.25))
                .gap(px(2.0))
                .rounded(px(RADIUS_LG_PT))
                .bg(adaptive_color(|p| p.popover))
                .border_1()
                .border_color(adaptive_color(|p| p.border))
                .shadow_lg()
        })
        .list_style(|s| s.gap(px(2.0)))
        .item_class("px-2 py-1.5 rounded-sm focus:opacity-95")
        .trigger(trigger)
        .render_item(move |entry: &SelectEntry| {
            let val = entry.value.clone();
            let is_chosen = computed(move || selected_value.get() == val);
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(rems(0.5))
                .px(rems(0.5))
                .py(rems(0.375))
                .rounded(px(RADIUS_SM_PT))
                .hover(|s| s.bg(adaptive_color(|p| p.accent)))
                .child(
                    text(entry.title.clone())
                        .flex_1()
                        .text_size(CONTROL_SMALL)
                        .text_color(adaptive_color(|p| p.popover_foreground))
                        .truncate(),
                )
                .child(
                    view()
                        .size(rems(0.875))
                        .items_center()
                        .justify_center()
                        .child(when(is_chosen, || {
                            icon(IconName::Check)
                                .small()
                                .color(adaptive_color(|p| p.primary))
                        })),
                )
        })
        .on_change(move |next: &Option<SharedString>| {
            if let Some(chosen) = next {
                ctx_change.dispatch(UiCommand::App(
                    Action::SetPassthroughMouseReportRate,
                    chosen.to_string(),
                ));
            }
        });

    view()
        .test_id("report-rate-group")
        .role(AccessibilityRole::Group)
        .label(move || SharedString::from(ctx_group.tr("settings.passthrough.mouse.report.rate")))
        .w(rems(8.0))
        .flex_shrink_0()
        .child(sel)
        .into_element()
}

fn render_startup_section(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let autostart_status_key = computed(move || {
        ui.with(|u| {
            u.capabilities
                .login_approval
                .then_some(u.auto_start_status)
                .flatten()
                .filter(|status| {
                    matches!(
                        *status,
                        "settings.autostart.mac.approval"
                            | "settings.autostart.mac.not_found"
                            | "common.status_unavailable"
                    )
                })
        })
    });
    let has_autostart_status = computed(move || autostart_status_key.get().is_some());
    let has_login_approval = computed(move || ui.with(|u| u.capabilities.login_approval));

    let ctx_lbl = ctx.clone();
    let ctx_status_txt = ctx.clone();
    let ctx_status_lbl = ctx.clone();
    let ctx_hint = ctx.clone();

    let autostart_text = view()
        .gap(rems(0.25))
        .child(
            text(move || SharedString::from(ctx_lbl.tr("settings.autostart")))
                .text_size(BODY_SMALL)
                .text_color(adaptive_color(|p| p.foreground)),
        )
        .child(
            when(has_autostart_status, move || {
                let ctx_t = ctx_status_txt.clone();
                let ctx_l = ctx_status_lbl.clone();
                text(move || {
                    let key = autostart_status_key
                        .get()
                        .unwrap_or("settings.autostart.hint");
                    SharedString::from(ctx_t.tr(key))
                })
                .test_id("autostart-status")
                .role(AccessibilityRole::Status)
                .label(move || {
                    let key = autostart_status_key
                        .get()
                        .unwrap_or("settings.autostart.hint");
                    SharedString::from(ctx_l.tr(key))
                })
                .text_size(DESCRIPTION_SMALL)
                .text_color(adaptive_color(|p| p.muted_foreground))
            })
            .otherwise(move || {
                let ctx_h = ctx_hint.clone();
                text(move || SharedString::from(ctx_h.tr("settings.autostart.hint")))
                    .text_size(DESCRIPTION_SMALL)
                    .text_color(adaptive_color(|p| p.muted_foreground))
            }),
        );

    let ctx_login_btn = ctx.clone();
    let autostart_controls = view()
        .flex_row()
        .items_center()
        .gap(rems(0.5))
        .flex_shrink_0()
        .child(setting_switch(
            ctx,
            "autostart",
            "settings.autostart",
            move || ui.with(|u| u.auto_start),
            false,
            Action::SetAutostart,
        ))
        .child(when(has_login_approval, move || {
            action_icon_button(
                &ctx_login_btn,
                "login-settings",
                IconName::Settings,
                "settings.autostart.mac.settings",
                Action::LoginSettings,
            )
        }));

    let ctx_title = ctx.clone();
    Card::new()
        .test_id("settings.startup")
        .title(move || SharedString::from(ctx_title.tr("settings.startup")))
        .child(setting_row("autostart", autostart_text, autostart_controls))
        .child(setting_toggle_row(
            ctx,
            "start-hidden",
            "settings.hidden",
            "settings.hidden.hint",
            move || ui.with(|u| u.start_hidden),
            false,
            Action::SetStartHidden,
        ))
        .child(setting_toggle_row(
            ctx,
            "auto-listen",
            "settings.auto.listen",
            "settings.auto.listen.hint",
            move || ui.with(|u| u.auto_listen),
            false,
            Action::SetAutoListen,
        ))
        .child(setting_toggle_row(
            ctx,
            "close-to-tray",
            "settings.close.tray",
            "settings.close.hint",
            move || ui.with(|u| u.close_to_tray),
            false,
            Action::SetCloseToTray,
        ))
        .into_element()
}

fn render_permissions_section(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let has_elevation = computed(move || ui.with(|u| u.capabilities.elevation));
    let ctx_win = ctx.clone();
    let ctx_mac = ctx.clone();

    when(has_elevation, move || {
        untracked(|| render_windows_permissions(&ctx_win))
    })
    .otherwise(move || untracked(|| render_macos_permissions(&ctx_mac)))
    .into_element()
}

fn render_windows_permissions(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let is_elevated = computed(move || ui.with(|u| u.elevated));

    let ctx_title = ctx.clone();
    let ctx_curr = ctx.clone();
    let ctx_admin_badge = ctx.clone();
    let ctx_user_badge = ctx.clone();
    let ctx_restart_lbl = ctx.clone();
    let ctx_restart_a11y = ctx.clone();
    let ctx_restart_cmd = ctx.clone();

    let badge = when(is_elevated, move || {
        let ctx_b = ctx_admin_badge.clone();
        Tag::success()
            .icon(IconName::ShieldCheck)
            .label(move || SharedString::from(ctx_b.tr("permissions.badge.administrator")))
    })
    .otherwise(move || {
        let ctx_b = ctx_user_badge.clone();
        Tag::info()
            .icon(IconName::UserRound)
            .label(move || SharedString::from(ctx_b.tr("permissions.badge.user")))
    });

    let current_row = view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(rems(0.75))
        .flex_wrap()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(rems(0.5))
                .child(
                    text(move || SharedString::from(ctx_curr.tr("permissions.current")))
                        .text_size(BODY_SMALL)
                        .text_color(adaptive_color(|p| p.foreground)),
                )
                .child(badge),
        )
        .child(
            Button::secondary()
                .test_id("settings-elevate")
                .label(move || SharedString::from(ctx_restart_lbl.tr("permissions.restart")))
                .optional_accessibility_label(move || {
                    Some(SharedString::from(
                        ctx_restart_a11y.tr("permissions.restart"),
                    ))
                })
                .disabled(is_elevated)
                .on_press(move || {
                    ctx_restart_cmd.dispatch(UiCommand::App(Action::Elevate, String::new()));
                }),
        );

    Card::new()
        .test_id("settings.app.permissions")
        .title(move || SharedString::from(ctx_title.tr("settings.app.permissions")))
        .child(current_row)
        .child(setting_toggle_row(
            ctx,
            "always-admin",
            "settings.always.admin",
            "settings.always.admin.hint",
            move || ui.with(|u| u.always_admin),
            false,
            Action::SetAlwaysAdmin,
        ))
        .into_element()
}

fn render_macos_permissions(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let ctx_title = ctx.clone();
    let ctx_hint = ctx.clone();

    let allowed_pair = |ok: bool| {
        if ok {
            ("permissions.mac.allowed", TagTone::Success)
        } else {
            ("permissions.mac.required", TagTone::Warning)
        }
    };

    let accessibility_row = mac_permission_row(
        ctx,
        "accessibility",
        "permissions.mac.accessibility",
        Action::Elevate,
        move || ui.with(|u| allowed_pair(u.input_permissions.accessibility)),
    );
    let monitoring_row = mac_permission_row(
        ctx,
        "monitoring",
        "permissions.mac.monitoring",
        Action::InputMonitoringSettings,
        move || ui.with(|u| allowed_pair(u.input_permissions.monitoring)),
    );
    let posting_row = mac_permission_row(
        ctx,
        "posting",
        "permissions.mac.posting",
        Action::Elevate,
        move || ui.with(|u| allowed_pair(u.input_permissions.posting)),
    );
    let bluetooth_row = mac_permission_row(
        ctx,
        "bluetooth",
        "permissions.mac.bluetooth",
        Action::BluetoothPermissions,
        move || {
            ui.with(|u| match u.bluetooth_permission {
                BluetoothPermission::Allowed => ("permissions.mac.allowed", TagTone::Success),
                BluetoothPermission::NotDetermined => {
                    ("permissions.mac.not_determined", TagTone::Warning)
                }
                BluetoothPermission::Restricted => ("permissions.mac.restricted", TagTone::Danger),
                BluetoothPermission::Denied => ("permissions.mac.denied", TagTone::Danger),
                BluetoothPermission::Unknown => ("common.status_unavailable", TagTone::Secondary),
            })
        },
    );

    Card::new()
        .test_id("settings.app.permissions")
        .title(move || SharedString::from(ctx_title.tr("settings.app.permissions")))
        .child(accessibility_row)
        .child(monitoring_row)
        .child(posting_row)
        .child(bluetooth_row)
        .child(
            text(move || SharedString::from(ctx_hint.tr("permissions.mac.hint")))
                .text_size(DESCRIPTION)
                .text_color(adaptive_color(|p| p.muted_foreground)),
        )
        .into_element()
}

fn mac_permission_row(
    ctx: &UiContext,
    id: &'static str,
    title_key: &'static str,
    action: Action,
    resolve: impl Fn() -> (&'static str, TagTone) + 'static,
) -> AnyElement {
    let state_memo = computed(resolve);
    let tone_memo = computed(move || state_memo.get().1);
    let status_id = format!("permission-status-{id}");
    let open_id = format!("permission-open-{id}");

    let ctx_title = ctx.clone();
    let ctx_tag = ctx.clone();

    let badge = dynamic(move || {
        let tone = tone_memo.get();
        let ctx_txt = ctx_tag.clone();
        let ctx_lbl = ctx_tag.clone();
        let status_id = status_id.clone();
        untracked(move || {
            Tag::new()
                .tone(tone)
                .outline()
                .max_w(relative(1.0))
                .child(
                    text(move || SharedString::from(ctx_txt.tr(state_memo.get().0)))
                        .test_id(&status_id)
                        .role(AccessibilityRole::Status)
                        .label(move || SharedString::from(ctx_lbl.tr(state_memo.get().0)))
                        .text_size(DESCRIPTION_COMPACT)
                        .font_weight(FontWeight::MEDIUM)
                        .truncate(),
                )
                .into_element()
        })
    });

    view()
        .test_id(&format!("permission-{id}"))
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(1.0))
        .child(
            text(move || SharedString::from(ctx_title.tr(title_key)))
                .flex_1()
                .min_w(px(0.0))
                .text_size(BODY_SMALL)
                .text_color(adaptive_color(|p| p.foreground)),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .min_w(px(0.0))
                .gap(rems(0.5))
                .child(badge)
                .child(action_icon_button(
                    ctx,
                    &open_id,
                    IconName::Settings,
                    "common.open_settings",
                    action,
                )),
        )
        .into_element()
}

fn render_notifications_section(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let has_notif_permission =
        computed(move || ui.with(|u| u.capabilities.notification_permission));
    let notif_state = computed(move || {
        ui.with(|u| match u.notification_permission {
            NotificationPermission::Unknown => ("common.status_unavailable", TagTone::Secondary),
            NotificationPermission::NotDetermined => (
                "settings.notifications.mac.not_determined",
                TagTone::Warning,
            ),
            NotificationPermission::Denied => ("permissions.mac.denied", TagTone::Danger),
            NotificationPermission::Allowed => ("permissions.mac.allowed", TagTone::Success),
            NotificationPermission::Quiet => ("settings.notifications.mac.quiet", TagTone::Info),
            NotificationPermission::Unavailable => {
                ("settings.notifications.mac.unavailable", TagTone::Secondary)
            }
        })
    });
    let notif_tone = computed(move || notif_state.get().1);

    let ctx_badge = ctx.clone();
    let ctx_settings_btn = ctx.clone();

    let controls = view()
        .flex_row()
        .items_center()
        .gap(rems(0.5))
        .flex_shrink_0()
        .child(when(has_notif_permission, move || {
            let ctx_tag = ctx_badge.clone();
            dynamic(move || {
                let tone = notif_tone.get();
                let ctx_txt = ctx_tag.clone();
                let ctx_lbl = ctx_tag.clone();
                untracked(move || {
                    Tag::new()
                        .tone(tone)
                        .outline()
                        .child(
                            text(move || SharedString::from(ctx_txt.tr(notif_state.get().0)))
                                .test_id("notification-permission")
                                .role(AccessibilityRole::Status)
                                .label(move || SharedString::from(ctx_lbl.tr(notif_state.get().0)))
                                .text_size(DESCRIPTION_COMPACT)
                                .font_weight(FontWeight::MEDIUM),
                        )
                        .into_element()
                })
            })
        }))
        .child(setting_switch(
            ctx,
            "notifications",
            "settings.notifications.toggle",
            move || ui.with(|u| u.notifications),
            false,
            Action::SetNotifications,
        ))
        .child(when(has_notif_permission, move || {
            action_icon_button(
                &ctx_settings_btn,
                "notification-settings",
                IconName::Settings,
                "settings.notifications.mac.settings",
                Action::NotificationSettings,
            )
        }));

    let ctx_title = ctx.clone();
    Card::new()
        .test_id("settings.notifications")
        .title(move || SharedString::from(ctx_title.tr("settings.notifications")))
        .child(setting_row(
            "notifications",
            setting_text(
                ctx,
                "settings.notifications.toggle",
                "settings.notifications.hint",
            ),
            controls,
        ))
        .child(setting_toggle_row(
            ctx,
            "wait-warning",
            "settings.connection.wait.warning",
            "settings.connection.wait.warning.hint",
            move || ui.with(|u| u.connection_wait_warning),
            false,
            Action::SetConnectionWaitWarning,
        ))
        .into_element()
}

fn render_about_section(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;

    let ctx_wizard_a11y = ctx.clone();
    let ctx_wizard_tip = ctx.clone();
    let ctx_wizard_cmd = ctx.clone();
    let wizard_button = Button::ghost()
        .test_id("wizard")
        .icon(IconName::WandSparkles)
        .text_color(adaptive_color(|p| p.primary))
        .optional_accessibility_label(move || {
            Some(SharedString::from(ctx_wizard_a11y.tr("settings.wizard")))
        })
        .with_style(move |b| {
            let ctx_t = ctx_wizard_tip.clone();
            b.tooltip(reactive_tooltip(move || {
                SharedString::from(ctx_t.tr("settings.wizard"))
            }))
        })
        .on_press(move || {
            ctx_wizard_cmd.dispatch(UiCommand::App(Action::Wizard, String::new()));
        });

    let about_links = view()
        .flex_row()
        .items_center()
        .gap(rems(0.5))
        .flex_shrink_0()
        .children(
            [
                (
                    "homepage",
                    IconName::Globe,
                    "settings.homepage",
                    Action::Homepage,
                    0usize,
                ),
                (
                    "repository",
                    IconName::Github,
                    "settings.repository",
                    Action::Repository,
                    1,
                ),
                (
                    "license",
                    IconName::Scale,
                    "settings.license",
                    Action::License,
                    2,
                ),
                (
                    "notices",
                    IconName::ScrollText,
                    "settings.third.party.notices",
                    Action::ThirdPartyNotices,
                    3,
                ),
            ]
            .into_iter()
            .map(|(id, icon_name, label_key, action, color_idx)| {
                let ctx_a11y = ctx.clone();
                let ctx_tip = ctx.clone();
                let ctx_cmd = ctx.clone();
                Button::ghost()
                    .test_id(id)
                    .role(AccessibilityRole::Link)
                    .icon(icon_name)
                    .text_color(adaptive_color(move |p| p.about_link_colors[color_idx]))
                    .optional_accessibility_label(move || {
                        Some(SharedString::from(ctx_a11y.tr(label_key)))
                    })
                    .with_style(move |b| {
                        let ctx_t = ctx_tip.clone();
                        b.tooltip(reactive_tooltip(move || {
                            SharedString::from(ctx_t.tr(label_key))
                        }))
                    })
                    .on_press(move || {
                        ctx_cmd.dispatch(UiCommand::App(action, String::new()));
                    })
            }),
        );

    let about_header = view()
        .w_full()
        .p(rems(1.0))
        .flex_row()
        .items_center()
        .justify_between()
        .gap(rems(1.0))
        .flex_wrap()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(rems(0.75))
                .min_w(px(0.0))
                .child(app_icon(rems(2.5)))
                .child(
                    view()
                        .items_start()
                        .gap(rems(0.125))
                        .min_w(px(0.0))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap(rems(0.25))
                                .child(
                                    text("TapRelay")
                                        .text_size(TITLE_SMALL)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(adaptive_color(|p| p.foreground)),
                                )
                                .child(wizard_button),
                        )
                        .child(
                            Tag::secondary()
                                .border_0()
                                .with_style(|v| v.px(rems(0.5)).py(rems(0.125)))
                                .child(
                                    text(move || {
                                        SharedString::from(ui.with(|u| u.app_version.clone()))
                                    })
                                    .test_id("app-version")
                                    .label(move || {
                                        SharedString::from(ui.with(|u| u.app_version.clone()))
                                    })
                                    .text_size(DESCRIPTION_SMALL)
                                    .text_color(adaptive_color(|p| p.secondary_foreground)),
                                ),
                        ),
                ),
        )
        .child(about_links);

    let updates_band = view()
        .w_full()
        .p(rems(1.0))
        .gap(rems(0.75))
        .border_t_1()
        .border_color(adaptive_color(|p| p.border))
        .child(updates::render_update_settings(ctx));

    let ctx_app_lbl = ctx.clone();
    let ctx_app_a11y = ctx.clone();
    let ctx_app_cmd = ctx.clone();
    let ctx_logs_lbl = ctx.clone();
    let ctx_logs_a11y = ctx.clone();
    let ctx_logs_cmd = ctx.clone();

    let storage_band = view()
        .w_full()
        .p(rems(1.0))
        .border_t_1()
        .border_color(adaptive_color(|p| p.border))
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(rems(0.75))
                .flex_wrap()
                .child(
                    view()
                        .flex_1()
                        .flex_row()
                        .items_center()
                        .gap(rems(0.5))
                        .min_w(px(0.0))
                        .child(
                            icon(IconName::FolderOpen)
                                .size(rems(1.0))
                                .color(adaptive_color(|p| p.muted_foreground)),
                        )
                        .child(
                            text(move || SharedString::from(ui.with(|u| u.app_directory.clone())))
                                .flex_1()
                                .min_w(px(0.0))
                                .text_size(DESCRIPTION)
                                .text_color(adaptive_color(|p| p.muted_foreground))
                                .truncate(),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(rems(0.5))
                        .flex_shrink_0()
                        .child(
                            Button::ghost()
                                .test_id("app-folder")
                                .icon(IconName::FolderOpen)
                                .label(move || {
                                    SharedString::from(ctx_app_lbl.tr("settings.app.folder"))
                                })
                                .optional_accessibility_label(move || {
                                    Some(SharedString::from(ctx_app_a11y.tr("settings.app.folder")))
                                })
                                .on_press(move || {
                                    ctx_app_cmd
                                        .dispatch(UiCommand::App(Action::AppFolder, String::new()));
                                }),
                        )
                        .child(
                            Button::ghost()
                                .test_id("logs-folder")
                                .icon(IconName::FileText)
                                .label(move || SharedString::from(ctx_logs_lbl.tr("logs.folder")))
                                .optional_accessibility_label(move || {
                                    Some(SharedString::from(ctx_logs_a11y.tr("logs.folder")))
                                })
                                .on_press(move || {
                                    ctx_logs_cmd.dispatch(UiCommand::App(
                                        Action::LogsFolder,
                                        String::new(),
                                    ));
                                }),
                        ),
                ),
        );

    let star_parts = computed({
        let ctx = ctx.clone();
        move || {
            let hint = ctx.tr("settings.star.hint");
            match hint.split_once("{star}") {
                Some((prefix, suffix)) => (
                    SharedString::from(prefix.to_owned()),
                    SharedString::from(suffix.to_owned()),
                ),
                None => (SharedString::from(hint), SharedString::default()),
            }
        }
    });

    let ctx_star_lbl = ctx.clone();
    let ctx_star_a11y = ctx.clone();
    let ctx_star_cmd = ctx.clone();

    let star_banner = view()
        .w_full()
        .px(rems(1.0))
        .py(rems(0.75))
        .border_t_1()
        .border_color(adaptive_color(|p| p.star_banner_border))
        .bg(adaptive_color(|p| p.star_banner_bg))
        .rounded_b(move || {
            if dark() {
                px(RADIUS_LG_PT)
            } else {
                px((RADIUS_LG_PT - 1.0).max(0.0))
            }
        })
        .flex_row()
        .items_center()
        .gap(rems(0.625))
        .child(
            icon(IconName::StarFill)
                .size(rems(1.0))
                .color(adaptive_color(|p| p.star_icon)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .flex_wrap()
                .child(
                    text(move || star_parts.with(|(prefix, _)| prefix.clone()))
                        .text_size(BODY_SMALL)
                        .line_height(LineHeight::Multiple(1.25))
                        .text_color(adaptive_color(|p| p.foreground)),
                )
                .child(
                    Button::link()
                        .medium()
                        .test_id("star-repository")
                        .role(AccessibilityRole::Link)
                        .text_color(adaptive_color(|p| p.star_link_foreground))
                        .label(move || SharedString::from(ctx_star_lbl.tr("settings.star")))
                        .optional_accessibility_label(move || {
                            Some(SharedString::from(ctx_star_a11y.tr("settings.star")))
                        })
                        .with_style(|b| b.h(Length::Auto).py(px(0.0)))
                        .on_press(move || {
                            ctx_star_cmd
                                .dispatch(UiCommand::App(Action::Repository, String::new()));
                        }),
                )
                .child(
                    text(move || star_parts.with(|(_, suffix)| suffix.clone()))
                        .text_size(BODY_SMALL)
                        .line_height(LineHeight::Multiple(1.25))
                        .text_color(adaptive_color(|p| p.foreground)),
                ),
        );

    let ctx_title = ctx.clone();
    Card::new()
        .test_id("settings.about")
        .title(move || SharedString::from(ctx_title.tr("settings.about")))
        .padding(px(0.0))
        .gap(px(0.0))
        .overflow_hidden()
        .child(about_header)
        .child(updates_band)
        .child(storage_band)
        .child(star_banner)
        .into_element()
}

pub(super) fn setting_row(
    id: &'static str,
    text_block: View,
    controls: impl IntoElement,
) -> AnyElement {
    view()
        .test_id(&format!("{id}-row"))
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(1.0))
        .child(text_block.flex_1().min_w(px(0.0)))
        .child(controls)
        .into_element()
}

pub(super) fn setting_text(
    ctx: &UiContext,
    label_key: &'static str,
    hint_key: &'static str,
) -> View {
    let ctx_label = ctx.clone();
    let ctx_hint = ctx.clone();
    view()
        .gap(rems(0.25))
        .child(
            text(move || SharedString::from(ctx_label.tr(label_key)))
                .text_size(BODY_SMALL)
                .line_height(LineHeight::Multiple(1.35))
                .text_color(adaptive_color(|p| p.foreground)),
        )
        .child(
            text(move || SharedString::from(ctx_hint.tr(hint_key)))
                .text_size(DESCRIPTION_SMALL)
                .line_height(LineHeight::Multiple(1.35))
                .text_color(adaptive_color(|p| p.muted_foreground)),
        )
}

pub(super) fn setting_switch<M1, M2>(
    ctx: &UiContext,
    id: &'static str,
    label_key: &'static str,
    checked: impl nsh_core::element::IntoProp<bool, M1>,
    disabled: impl nsh_core::element::IntoProp<bool, M2>,
    action: Action,
) -> SwitchElement {
    let ctx_label = ctx.clone();
    let ctx_change = ctx.clone();
    switch()
        .test_id(id)
        .checked(checked)
        .disabled(disabled)
        .accessibility_label(move || Some(SharedString::from(ctx_label.tr(label_key))))
        .cursor_pointer()
        .rounded_full()
        .focus_visible(|s| {
            s.ring(px(2.0))
                .ring_color(adaptive_color(|p| p.ring))
                .ring_offset(px(2.0))
                .ring_offset_color(adaptive_color(|p| p.group_box))
        })
        .disabled_style(|s| s.opacity(0.5))
        .track_style(|s| {
            s.w(px(36.0))
                .h(px(20.0))
                .p(px(2.0))
                .flex_row()
                .items_center()
                .rounded_full()
                .bg(adaptive_color(|p| p.switch))
                .checked(|c| c.bg(adaptive_color(|p| p.primary)))
                .transition_colors()
                .duration(150.0)
        })
        .thumb_style(|s| {
            s.size(px(16.0))
                .rounded_full()
                .bg(adaptive_color(|p| p.primary_foreground))
                .shadow_xs()
                .checked(|c| c.translate_x(px(16.0)))
                .transition_transform()
                .duration(150.0)
        })
        .on_change(move |next: &bool| {
            ctx_change.dispatch(UiCommand::App(
                action,
                if *next { "1" } else { "0" }.to_owned(),
            ));
        })
}

fn setting_toggle_row<M1, M2>(
    ctx: &UiContext,
    id: &'static str,
    label_key: &'static str,
    hint_key: &'static str,
    checked: impl nsh_core::element::IntoProp<bool, M1>,
    disabled: impl nsh_core::element::IntoProp<bool, M2>,
    action: Action,
) -> AnyElement {
    setting_row(
        id,
        setting_text(ctx, label_key, hint_key),
        view().flex_shrink_0().child(setting_switch(
            ctx, id, label_key, checked, disabled, action,
        )),
    )
}

fn action_icon_button(
    ctx: &UiContext,
    id: &str,
    icon_name: IconName,
    label_key: &'static str,
    action: Action,
) -> Button {
    let ctx_a11y = ctx.clone();
    let ctx_tip = ctx.clone();
    let ctx_cmd = ctx.clone();
    Button::ghost()
        .test_id(id.to_owned())
        .icon(icon_name)
        .optional_accessibility_label(move || Some(SharedString::from(ctx_a11y.tr(label_key))))
        .with_style(move |b| {
            let ctx_t = ctx_tip.clone();
            b.tooltip(reactive_tooltip(move || {
                SharedString::from(ctx_t.tr(label_key))
            }))
        })
        .on_press(move || {
            ctx_cmd.dispatch(UiCommand::App(action, String::new()));
        })
}

fn reactive_tooltip(content: impl IntoReactive<SharedString>) -> TooltipElement {
    tooltip()
        .px(rems(0.5))
        .py(rems(0.25))
        .rounded(px(RADIUS_SM_PT))
        .bg(adaptive_color(|p| p.popover))
        .border_1()
        .border_color(adaptive_color(|p| p.border))
        .shadow_md()
        .child(
            text(content)
                .text_size(DESCRIPTION_COMPACT)
                .text_color(adaptive_color(|p| p.popover_foreground)),
        )
}
