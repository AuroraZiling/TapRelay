pub mod updates;

use crate::{
    platform::desktop::{BluetoothPermission, NotificationPermission},
    presenter::action::Action,
};
use nsh_base::{SelectItem, SwitchElement};
use nsh_core::{LineHeight, prelude::*};
use taprelay_ui::{
    Button, IconName, PageScroll, RADIUS_XL_PT, SegmentOption, SegmentedControl, Tag, TagTone,
    adaptive_color, app_icon, icon, preference_card, preference_group, preference_select,
    preference_switch, reactive_tooltip,
    typography::{BODY_SMALL, DESCRIPTION, DESCRIPTION_COMPACT, DESCRIPTION_SMALL, TITLE_SMALL},
};

use crate::ui::context::{UiCommand, UiContext};

fn settings_target(ctx: &UiContext, id: &str) -> ElementRef {
    let target = element_ref();
    ctx.register_element(id, target);
    target
}

pub(crate) fn render_settings_actions(ctx: &UiContext) -> AnyElement {
    let permissions = ctx.clone();
    let about = ctx.clone();
    let wizard = ctx.clone();
    let shortcut = |id: &'static str, key: &'static str| {
        let ctx = ctx.clone();
        let label = computed(move || SharedString::from(ctx.tr(key)));
        Button::ghost()
            .test_id(id)
            .label(label)
            .optional_accessibility_label(move || Some(label.get()))
    };
    view()
        .flex_row()
        .items_center()
        .gap(rems(0.25))
        .child(
            shortcut("jump-permissions", "settings.app.permissions").on_press(move || {
                let target = permissions.ui.with_untracked(|u| {
                    match (u.capabilities.elevation, u.elevated) {
                        (false, _) => "permission-open-accessibility",
                        (true, false) => "settings-elevate",
                        (true, true) => "always-admin",
                    }
                });
                permissions.focus_element(target);
                permissions.reveal_element("settings.app.permissions");
            }),
        )
        .child(shortcut("jump-about", "settings.about").on_press(move || {
            about.focus_element("homepage");
            about.reveal_element("settings.about");
        }))
        .child(
            shortcut("wizard", "settings.wizard")
                .icon(IconName::WandSparkles)
                .text_color(adaptive_color(|p| p.primary))
                .on_press(move || wizard.dispatch(UiCommand::App(Action::Wizard, String::new()))),
        )
        .into_element()
}

pub fn render_settings(ctx: &UiContext) -> AnyElement {
    let permissions = settings_target(ctx, "settings.app.permissions");
    let about = settings_target(ctx, "settings.about");
    // Include the gap in each jump target so its heading lands below the scroll fade.
    let section = || view().w_full().pt(rems(1.25));
    let inner = view()
        .w_full()
        .pr(rems(0.75))
        .child(render_appearance_section(ctx))
        .child(section().child(render_startup_section(ctx)))
        .child(section().child(render_passthrough_section(ctx)))
        .child(
            section()
                .element_ref(&permissions)
                .child(render_permissions_section(ctx)),
        )
        .child(section().child(render_notifications_section(ctx)))
        .child(
            section()
                .element_ref(&about)
                .child(render_about_section(ctx)),
        );

    PageScroll::new()
        .padding(px(0.0))
        .gap(px(0.0))
        .test_id("settings")
        .child(inner)
        .into_element()
}

fn render_appearance_section(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let theme_selected = computed(move || ui.with(|u| u.theme_choice));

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
            .icons_only()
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

    let languages = computed(move || {
        ui.with(|u| {
            u.language_options
                .iter()
                .map(|o| SelectItem::new(o.value.clone(), o.label.clone()))
                .collect::<Vec<_>>()
        })
    });
    let language = computed(move || {
        ui.with(|u| {
            SharedString::from(u.language_options[u.language_choice as usize].value.clone())
        })
    });
    let languages_control = setting_select(
        ctx,
        "language",
        "settings.language",
        languages,
        language,
        Action::Language,
    )
    .test_id("language-options");

    settings_group(
        ctx,
        "settings.appearance",
        [
            setting_row(
                "theme",
                setting_label(ctx, "settings.theme"),
                view().flex_shrink_0().child(themes_control),
            ),
            setting_row(
                "language",
                setting_label(ctx, "settings.language"),
                languages_control,
            ),
        ],
    )
}

fn render_passthrough_section(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    settings_group(
        ctx,
        "settings.passthrough",
        [
            setting_toggle_row(
                ctx,
                "overlay",
                "settings.passthrough_overlay",
                "settings.passthrough_overlay_hint",
                move || ui.with(|u| u.passthrough_overlay),
                false,
                Action::SetPassthroughOverlay,
            ),
            setting_row(
                "rate-options",
                setting_text(
                    ctx,
                    "settings.passthrough.mouse.report.rate",
                    "settings.passthrough.mouse.report.rate.hint",
                ),
                render_report_rate_select(ctx),
            ),
            setting_toggle_row(
                ctx,
                "reverse-scroll",
                "settings.passthrough.reverse.scroll",
                "settings.passthrough.reverse.scroll.hint",
                move || ui.with(|u| u.passthrough_reverse_scroll),
                false,
                Action::SetPassthroughReverseScroll,
            ),
        ],
    )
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

    setting_select(
        ctx,
        "report-rate",
        "settings.passthrough.mouse.report.rate",
        items,
        selected_value,
        Action::SetPassthroughMouseReportRate,
    )
    .test_id("report-rate-group")
    .into_element()
}

fn setting_select(
    ctx: &UiContext,
    id: &'static str,
    label_key: &'static str,
    items: Memo<Vec<SelectItem>>,
    value: Memo<SharedString>,
    action: Action,
) -> View {
    let ctx_label = ctx.clone();
    let label = computed(move || SharedString::from(ctx_label.tr(label_key)));
    let ctx_change = ctx.clone();
    let control = preference_select(id, items, value)
        .accessibility_label(move || Some(label.get()))
        .on_change(move |next: &Option<SharedString>| {
            if let Some(chosen) = next {
                ctx_change.dispatch(UiCommand::App(action, chosen.to_string()));
            }
        });

    view()
        .role(AccessibilityRole::Group)
        .label(label)
        .flex_shrink_0()
        .child(control)
}

fn settings_group(
    ctx: &UiContext,
    key: &'static str,
    rows: impl IntoIterator<Item = AnyElement>,
) -> AnyElement {
    let ctx_title = ctx.clone();
    preference_group(rows)
        .test_id(key)
        .title(move || SharedString::from(ctx_title.tr(key)))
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

    let ctx_status = ctx.clone();
    let status = computed(move || {
        SharedString::from(
            autostart_status_key
                .get()
                .map(|key| ctx_status.tr(key))
                .unwrap_or_default(),
        )
    });
    let autostart_text =
        setting_label(ctx, "settings.autostart").child(when(has_autostart_status, move || {
            text(status)
                .test_id("autostart-status")
                .role(AccessibilityRole::Status)
                .label(status)
                .text_size(DESCRIPTION_SMALL)
                .text_color(adaptive_color(|p| p.muted_foreground))
        }));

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

    settings_group(
        ctx,
        "settings.startup",
        [
            setting_row("autostart", autostart_text, autostart_controls),
            setting_toggle_row(
                ctx,
                "start-hidden",
                "settings.hidden",
                "settings.hidden.hint",
                move || ui.with(|u| u.start_hidden),
                false,
                Action::SetStartHidden,
            ),
            setting_toggle_row(
                ctx,
                "auto-listen",
                "settings.auto.listen",
                "settings.auto.listen.hint",
                move || ui.with(|u| u.auto_listen),
                false,
                Action::SetAutoListen,
            ),
            setting_toggle_row(
                ctx,
                "close-to-tray",
                "settings.close.tray",
                "settings.close.hint",
                move || ui.with(|u| u.close_to_tray),
                false,
                Action::SetCloseToTray,
            ),
        ],
    )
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
                .element_ref(&settings_target(ctx, "settings-elevate"))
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

    settings_group(
        ctx,
        "settings.app.permissions",
        [
            current_row.into_element(),
            setting_toggle_row(
                ctx,
                "always-admin",
                "settings.always.admin",
                "settings.always.admin.hint",
                move || ui.with(|u| u.always_admin),
                false,
                Action::SetAlwaysAdmin,
            ),
        ],
    )
}

fn render_macos_permissions(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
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

    settings_group(
        ctx,
        "settings.app.permissions",
        [
            accessibility_row,
            monitoring_row,
            posting_row,
            bluetooth_row,
            text(move || SharedString::from(ctx_hint.tr("permissions.mac.hint")))
                .text_size(DESCRIPTION)
                .text_color(adaptive_color(|p| p.muted_foreground))
                .into_element(),
        ],
    )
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

    settings_group(
        ctx,
        "settings.notifications",
        [
            setting_row(
                "notifications",
                setting_text(
                    ctx,
                    "settings.notifications.toggle",
                    "settings.notifications.hint",
                ),
                controls,
            ),
            setting_toggle_row(
                ctx,
                "wait-warning",
                "settings.connection.wait.warning",
                "settings.connection.wait.warning.hint",
                move || ui.with(|u| u.connection_wait_warning),
                false,
                Action::SetConnectionWaitWarning,
            ),
        ],
    )
}

fn render_about_section(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;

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
                    .element_ref(&settings_target(ctx, id))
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
        .px(rems(0.875))
        .py(rems(1.0))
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
                            text("TapRelay")
                                .text_size(TITLE_SMALL)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(adaptive_color(|p| p.foreground)),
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
        .px(rems(0.875))
        .py(rems(1.0))
        .gap(rems(0.75))
        .border_t_1()
        .border_color(adaptive_color(|p| p.preference_border()))
        .child(updates::render_update_settings(ctx));

    let ctx_app_lbl = ctx.clone();
    let ctx_app_a11y = ctx.clone();
    let ctx_app_cmd = ctx.clone();
    let ctx_logs_lbl = ctx.clone();
    let ctx_logs_a11y = ctx.clone();
    let ctx_logs_cmd = ctx.clone();

    let storage_band = view()
        .w_full()
        .px(rems(0.875))
        .py(rems(1.0))
        .border_t_1()
        .border_color(adaptive_color(|p| p.preference_border()))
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
        .px(rems(0.875))
        .py(rems(0.75))
        .border_t_1()
        .border_color(adaptive_color(|p| p.star_banner_border))
        .bg(adaptive_color(|p| p.star_banner_bg))
        .rounded_b(px(RADIUS_XL_PT - 1.0))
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
    preference_card()
        .test_id("settings.about")
        .title(move || SharedString::from(ctx_title.tr("settings.about")))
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

fn setting_label(ctx: &UiContext, label_key: &'static str) -> View {
    let ctx_label = ctx.clone();
    view().gap(rems(0.125)).child(
        text(move || SharedString::from(ctx_label.tr(label_key)))
            .text_size(BODY_SMALL)
            .line_height(LineHeight::Multiple(1.35))
            .text_color(adaptive_color(|p| p.foreground)),
    )
}

pub(super) fn setting_text(
    ctx: &UiContext,
    label_key: &'static str,
    hint_key: &'static str,
) -> View {
    let ctx_hint = ctx.clone();
    setting_label(ctx, label_key).child(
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
    preference_switch()
        .test_id(id)
        .element_ref(&settings_target(ctx, id))
        .checked(checked)
        .disabled(disabled)
        .accessibility_label(move || Some(SharedString::from(ctx_label.tr(label_key))))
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
        .element_ref(&settings_target(ctx, id))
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
