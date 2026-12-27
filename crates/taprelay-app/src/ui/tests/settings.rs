use std::time::{Duration, Instant};

use crate::{
    config::{Config, Language, Options, Theme},
    platform::desktop::Capabilities,
};
use nsh_core::{AccessibilityRole, Checked, prelude::px};

use super::support::{FocusObserver, open, open_sized};

#[derive(Debug, Clone, PartialEq, Eq)]
struct OptionsSnapshot {
    sidebar_collapsed: bool,
    passthrough_overlay: bool,
    passthrough_mouse_percent: u16,
    passthrough_mouse_report_rate: u16,
    passthrough_reverse_scroll: bool,
    always_admin: bool,
    auto_listen: bool,
    auto_check_updates: bool,
    skipped_update_version: Option<String>,
    autostart: bool,
    start_hidden: bool,
    close_to_tray: bool,
    close_hint_seen: bool,
    notifications: bool,
    connection_wait_warning: bool,
    theme: Theme,
    language: Language,
}

impl From<&Options> for OptionsSnapshot {
    fn from(options: &Options) -> Self {
        Self {
            sidebar_collapsed: options.sidebar_collapsed,
            passthrough_overlay: options.passthrough_overlay,
            passthrough_mouse_percent: options.passthrough_mouse_percent,
            passthrough_mouse_report_rate: options.passthrough_mouse_report_rate,
            passthrough_reverse_scroll: options.passthrough_reverse_scroll,
            always_admin: options.always_admin,
            auto_listen: options.auto_listen,
            auto_check_updates: options.auto_check_updates,
            skipped_update_version: options.skipped_update_version.clone(),
            autostart: options.autostart,
            start_hidden: options.start_hidden,
            close_to_tray: options.close_to_tray,
            close_hint_seen: options.close_hint_seen,
            notifications: options.notifications,
            connection_wait_warning: options.connection_wait_warning,
            theme: options.theme,
            language: options.language.clone(),
        }
    }
}

impl OptionsSnapshot {
    fn field_mut(&mut self, name: &str) -> &mut bool {
        match name {
            "passthrough_overlay" => &mut self.passthrough_overlay,
            "passthrough_reverse_scroll" => &mut self.passthrough_reverse_scroll,
            "autostart" => &mut self.autostart,
            "start_hidden" => &mut self.start_hidden,
            "auto_listen" => &mut self.auto_listen,
            "close_to_tray" => &mut self.close_to_tray,
            "always_admin" => &mut self.always_admin,
            "connection_wait_warning" => &mut self.connection_wait_warning,
            "notifications" => &mut self.notifications,
            other => panic!("unexpected boolean preference field `{other}`"),
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn notification_authorization_is_separate_from_the_preference_and_can_recover() {
    use crate::{platform::desktop::NotificationPermission, presenter::controller::Shell};

    let mut session = open_sized(900., 2500.);
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();
    session.app.press("id:nav-3").unwrap();
    session.app.press("id:notifications").unwrap();

    for (permission, key) in [
        (
            NotificationPermission::NotDetermined,
            "settings.notifications.mac.not_determined",
        ),
        (NotificationPermission::Denied, "permissions.mac.denied"),
        (NotificationPermission::Allowed, "permissions.mac.allowed"),
        (
            NotificationPermission::Quiet,
            "settings.notifications.mac.quiet",
        ),
        (NotificationPermission::Unknown, "common.status_unavailable"),
        (
            NotificationPermission::Unavailable,
            "settings.notifications.mac.unavailable",
        ),
    ] {
        session.handle.update(true, move |controller, ui| {
            if let Shell::Headless {
                notification_permission,
                ..
            } = &mut controller.desktop
            {
                *notification_permission = permission;
            }
            controller.sync(ui);
            controller.tick(ui);
        });
        session.app.run_for(Duration::ZERO).unwrap();

        let status_node = session
            .app
            .screen()
            .accessibility(Some("id:notification-permission"))
            .unwrap()
            .unwrap();
        assert_eq!(status_node.role, Some(AccessibilityRole::Status));
        let expected = session.handle.with(|ctx| ctx.tr(key));
        assert_eq!(status_node.label.as_deref(), Some(expected.as_str()));

        let switch_node = session
            .app
            .screen()
            .accessibility(Some("id:notifications"))
            .unwrap()
            .unwrap();
        assert_eq!(switch_node.checked, Some(Checked::True));

        let saved = Config::load(&session.path().join("config.json")).unwrap();
        assert!(saved.options.notifications);
    }

    session.app.press("id:notification-settings").unwrap();
    assert!(session.handle.read(|controller, _| {
        matches!(
            controller.desktop,
            Shell::Headless {
                notification_settings_opened: true,
                ..
            }
        )
    }));

    session.app.press("id:notifications").unwrap();
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:notifications"))
            .unwrap()
            .unwrap()
            .checked,
        Some(Checked::False)
    );

    session.app.press("id:language").unwrap();
    session.app.press("id:language-2").unwrap();
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:notification-permission"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some("不可用")
    );
}

#[cfg(target_os = "macos")]
#[test]
fn login_approval_refreshes_from_the_os_and_pending_registration_can_be_cancelled() {
    use crate::{platform::desktop::LoginStatus, presenter::controller::Shell};

    let mut session = open_sized(900., 2200.);
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();
    session.app.press("id:nav-3").unwrap();

    for (status, checked, saved_enabled, key) in [
        (
            LoginStatus::RequiresApproval,
            true,
            false,
            "settings.autostart.mac.approval",
        ),
        (
            LoginStatus::Enabled,
            true,
            true,
            "settings.autostart.mac.enabled",
        ),
        (
            LoginStatus::Unknown,
            true,
            true,
            "common.status_unavailable",
        ),
        (
            LoginStatus::Disabled,
            false,
            false,
            "settings.autostart.mac.disabled",
        ),
        (
            LoginStatus::NotFound,
            false,
            false,
            "settings.autostart.mac.not_found",
        ),
        (
            LoginStatus::RequiresApproval,
            true,
            false,
            "settings.autostart.mac.approval",
        ),
    ] {
        session.handle.update(true, move |controller, ui| {
            if let Shell::Headless { login_status, .. } = &mut controller.desktop {
                *login_status = Some(status);
            }
            controller.last_system_poll = Instant::now() - Duration::from_secs(2);
            controller.sync(ui);
            controller.tick(ui);
        });
        session.app.run_for(Duration::ZERO).unwrap();

        let expected_checked = if checked {
            Checked::True
        } else {
            Checked::False
        };
        assert_eq!(
            session
                .app
                .screen()
                .accessibility(Some("id:autostart"))
                .unwrap()
                .unwrap()
                .checked,
            Some(expected_checked)
        );

        if matches!(status, LoginStatus::Disabled | LoginStatus::Enabled) {
            assert_eq!(
                session.app.screen().matches("id:autostart-status"),
                Ok(false)
            );
        } else {
            let status_node = session
                .app
                .screen()
                .accessibility(Some("id:autostart-status"))
                .unwrap()
                .unwrap();
            assert_eq!(status_node.role, Some(AccessibilityRole::Status));
            let expected = session.handle.with(|ctx| ctx.tr(key));
            assert_eq!(status_node.label.as_deref(), Some(expected.as_str()));
        }

        let saved = Config::load(&session.path().join("config.json")).unwrap();
        assert_eq!(saved.options.autostart, saved_enabled);
    }

    session.app.press("id:login-settings").unwrap();
    assert!(session.handle.read(|controller, _| {
        matches!(
            controller.desktop,
            Shell::Headless {
                login_settings_opened: true,
                ..
            }
        )
    }));

    session.app.press("id:autostart").unwrap();
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:autostart"))
            .unwrap()
            .unwrap()
            .checked,
        Some(Checked::False)
    );
    assert_eq!(
        session.handle.read(|_, ui| ui.auto_start_status),
        Some("settings.autostart.mac.disabled")
    );
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert!(!saved.options.autostart);

    session.app.press("id:language").unwrap();
    session.app.press("id:language-2").unwrap();
    assert_eq!(
        session.app.screen().matches("id:autostart-status"),
        Ok(false)
    );
}

#[test]
fn about_links_handoff_one_tooltip_and_dismiss_on_exit() {
    let mut session = open_sized(900., 500.);
    session.app.press("id:nav-3").unwrap();
    session.settle();
    session.app.scroll("id:settings", px(f32::MAX)).unwrap();
    session.settle();

    session.app.hover("id:homepage").unwrap();
    session.app.wait_for("text:Homepage").unwrap();
    session.app.hover("id:repository").unwrap();
    assert!(session.app.screen().shows("Repository"));
    assert!(!session.app.screen().shows("Homepage"));

    session.app.hover("id:about-links").unwrap();
    assert!(session.app.screen().shows("Repository"));
    session.app.hover("id:license").unwrap();
    assert!(session.app.screen().shows("GPL-3.0-Only"));
    assert!(!session.app.screen().shows("Repository"));
    session.app.hover("id:repository").unwrap();
    session.settle();
    assert!(session.app.screen().shows("Repository"));
    assert!(!session.app.screen().shows("GPL-3.0-Only"));

    session.app.hover("id:wizard").unwrap();
    assert!(!session.app.screen().shows("Repository"));
    session.app.wait_for("text:Run setup again").unwrap();

    session.app.hover("id:license").unwrap();
    session.app.wait_for("text:GPL-3.0-Only").unwrap();
    session.app.hover("id:about-links").unwrap();
    session
        .app
        .wait_for_gone("text:GPL-3.0-Only", Duration::from_secs(1))
        .unwrap();
}

#[test]
fn tab_reaches_permissions_and_setup_without_changing_settings() {
    let mut session = open_sized(900., 500.);
    let focus = FocusObserver::install(&mut session.app);
    session.settle();
    session.app.press("id:nav-3").unwrap();
    session.settle();
    let before = session
        .handle
        .read(|controller, _| OptionsSnapshot::from(&controller.runtime.config.options));
    let permission = session
        .handle
        .read(|_, ui| match (ui.capabilities.elevation, ui.elevated) {
            (false, _) => "permission-open-accessibility",
            (true, true) => "always-admin",
            (true, false) => "settings-elevate",
        });
    for target in [permission, "wizard", "homepage"] {
        focus.tab_to(&mut session.app, target, 32);
        session.settle();
        assert!(focus.is_focused(&session.app, target));
        let layout = session
            .app
            .screen()
            .layout(&format!("id:{target}"))
            .unwrap()
            .unwrap();
        assert!(!layout.hidden && !layout.clipped, "{target} is not visible");
    }
    assert_eq!(
        before,
        session
            .handle
            .read(|controller, _| OptionsSnapshot::from(&controller.runtime.config.options))
    );
}

#[test]
fn appearance_choices_remain_single_selected_and_keyboard_operable() {
    let mut session = open();
    session.settle();
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();
    let focus = FocusObserver::install(&mut session.app);

    session.app.press("id:nav-3").unwrap();
    focus.tab_to(&mut session.app, "theme-1", 12);
    for (choice, move_key, activate_key) in [
        (0, "left", "enter"),
        (1, "right", "space"),
        (2, "right", "enter"),
    ] {
        session.app.press_key(move_key).unwrap();
        let target_id = format!("theme-{choice}");
        assert!(
            focus.is_focused(&session.app, &target_id),
            "Arrow navigation must focus {target_id}"
        );

        for _ in 0..2 {
            session.app.press_key(activate_key).unwrap();
            for index in 0..3 {
                let selector = format!("id:theme-{index}");
                let pressed = session
                    .app
                    .screen()
                    .accessibility(Some(&selector))
                    .unwrap()
                    .unwrap()
                    .pressed;
                let expected = if index == choice {
                    Checked::True
                } else {
                    Checked::False
                };
                assert_eq!(
                    pressed,
                    Some(expected),
                    "theme must keep exactly one selected option"
                );
            }
            assert_eq!(session.handle.read(|_, ui| ui.theme_choice), choice);
        }
    }

    session.app.press_key("tab").unwrap();
    let language = |app: &nsh_testing::Headless| {
        app.screen()
            .accessibility(Some("id:language-options >> role:combobox"))
            .unwrap()
            .unwrap()
    };
    for (move_key, close_key, choice, name) in [
        ("down", "escape", 1, "en"),
        ("up", "enter", 0, "system"),
        ("down", "enter", 1, "en"),
        ("down", "enter", 2, "zh-CN"),
    ] {
        session.app.press_key("enter").unwrap();
        assert_eq!(language(&session.app).expanded, Some(true));
        session.app.press_key(move_key).unwrap();
        session.app.press_key(close_key).unwrap();
        session.settle();

        let combo = language(&session.app);
        let label = session.handle.with(|ctx| ctx.tr("settings.language"));
        assert_eq!(session.handle.read(|_, ui| ui.language_choice), choice);
        let value = session
            .handle
            .read(move |_, ui| ui.language_options[choice as usize].label.clone());
        assert_eq!(combo.expanded, Some(false));
        assert_eq!(combo.label.as_deref(), Some(label.as_str()));
        assert_eq!(combo.value.as_deref(), Some(value.as_str()));
        let saved = Config::load(&session.path().join("config.json")).unwrap();
        assert_eq!(saved.options.theme, Theme::Dark);
        assert_eq!(saved.options.language, Language::from_name(name).unwrap());
    }

    for (index, key) in ["theme.system", "theme.light", "theme.dark"]
        .into_iter()
        .enumerate()
    {
        let label = session.handle.with(move |ctx| ctx.tr(key));
        let option = session
            .app
            .screen()
            .accessibility(Some(&format!("id:theme-{index}")))
            .unwrap()
            .unwrap();
        assert_eq!(option.label.as_deref(), Some(label.as_str()));
    }
}

#[test]
fn settings_switch_between_light_dark_and_system_themes_and_persist() {
    let mut session = open();
    session.app.press("id:nav-3").unwrap();

    for (choice, system_dark, dark, preference) in [
        (2, false, true, Theme::Dark),
        (1, true, false, Theme::Light),
        (0, true, true, Theme::System),
        (0, false, false, Theme::System),
    ] {
        // `update(true)` resyncs the presentation as the desktop's system-appearance poll does,
        // because pressing an already selected segment dispatches nothing.
        session.handle.update(true, move |controller, _| {
            controller.system_theme = system_dark;
            controller.last_system_poll = Instant::now();
        });
        session.app.press(&format!("id:theme-{choice}")).unwrap();

        let (app_version, theme_choice, ui_dark, overlay_bg) = session.handle.read(|_, ui| {
            (
                ui.app_version.clone(),
                ui.theme_choice,
                ui.dark,
                ui.overlay_background,
            )
        });
        assert_eq!(
            session
                .app
                .screen()
                .accessibility(Some("id:app-version"))
                .unwrap()
                .unwrap()
                .label
                .as_deref(),
            Some(app_version.as_str())
        );
        assert_eq!(theme_choice, choice);
        assert_eq!(ui_dark, dark);
        assert_eq!(session.handle.with(|_| nsh_core::prelude::dark()), dark);

        let saved = Config::load(&session.path().join("config.json")).unwrap();
        assert_eq!(saved.options.theme, preference);
        assert_eq!(overlay_bg, taprelay_ui::overlay_background_rgb(dark));
    }
}

#[test]
fn settings_controls_update_their_own_preferences_and_persist() {
    let mut session = open_sized(900., 2200.);
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();
    let focus = FocusObserver::install(&mut session.app);

    session.app.press("id:nav-3").unwrap();
    session.settle();

    let mut expected = session
        .handle
        .read(|controller, _| OptionsSnapshot::from(&controller.runtime.config.options));

    for (id, field) in [
        ("overlay", "passthrough_overlay"),
        ("reverse-scroll", "passthrough_reverse_scroll"),
        ("autostart", "autostart"),
        ("start-hidden", "start_hidden"),
        ("auto-listen", "auto_listen"),
        ("close-to-tray", "close_to_tray"),
        #[cfg(windows)]
        ("always-admin", "always_admin"),
        ("wait-warning", "connection_wait_warning"),
        ("notifications", "notifications"),
    ] {
        let before = *expected.field_mut(field);
        let selector = format!("id:{id}");
        let node = session
            .app
            .screen()
            .accessibility(Some(&selector))
            .unwrap()
            .unwrap();
        assert_eq!(
            node.checked,
            Some(if before {
                Checked::True
            } else {
                Checked::False
            })
        );
        assert!(
            !session
                .app
                .screen()
                .layout(&selector)
                .unwrap()
                .unwrap()
                .clipped,
            "{id} is outside the settings page"
        );

        session.app.press(&selector).unwrap();
        session.settle();
        *expected.field_mut(field) = !before;

        let after_node = session
            .app
            .screen()
            .accessibility(Some(&selector))
            .unwrap()
            .unwrap();
        assert_eq!(
            after_node.checked,
            Some(if !before {
                Checked::True
            } else {
                Checked::False
            })
        );
        let actual = session
            .handle
            .read(|controller, _| OptionsSnapshot::from(&controller.runtime.config.options));
        assert_eq!(actual, expected, "{id} changed another preference");

        let saved = Config::load(&session.path().join("config.json")).unwrap();
        assert_eq!(OptionsSnapshot::from(&saved.options), expected);
    }

    let combobox_selector = "id:report-rate-group >> role:combobox";
    let combobox_node = session
        .app
        .screen()
        .accessibility(Some(combobox_selector))
        .unwrap()
        .unwrap();
    assert_eq!(combobox_node.role, Some(AccessibilityRole::Combobox));
    let expected_rate_label = session
        .handle
        .with(|ctx| ctx.tr("settings.passthrough.mouse.report.rate"));
    assert_eq!(
        combobox_node.label.as_deref(),
        Some(expected_rate_label.as_str())
    );

    focus.tab_to(&mut session.app, "overlay", 20);
    session.app.press_key("tab").unwrap();

    for rate in [60usize, 125, 250, 500, 1000, 0] {
        session.app.press_key("enter").unwrap();
        assert_eq!(
            session
                .app
                .screen()
                .accessibility(Some(combobox_selector))
                .unwrap()
                .unwrap()
                .expanded,
            Some(true)
        );
        session.app.press_key("down").unwrap();
        session.app.press_key("enter").unwrap();
        session.settle();

        let after_combo = session
            .app
            .screen()
            .accessibility(Some(combobox_selector))
            .unwrap()
            .unwrap();
        assert_eq!(after_combo.expanded, Some(false));
        let expected_value = if rate == 0 {
            session.handle.with(|ctx| ctx.tr("common.auto"))
        } else {
            format!("{rate} Hz")
        };
        assert_eq!(after_combo.value.as_deref(), Some(expected_value.as_str()));
        assert_eq!(
            session
                .handle
                .read(|_, ui| ui.passthrough_mouse_report_rate),
            rate as i32
        );

        let saved = Config::load(&session.path().join("config.json")).unwrap();
        assert_eq!(saved.options.passthrough_mouse_report_rate, rate as u16);
    }

    session.app.press("id:language").unwrap();
    session.app.press("id:language-2").unwrap();
    assert_eq!(session.handle.read(|_, ui| ui.locale), "zh-CN");
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some(combobox_selector))
            .unwrap()
            .unwrap()
            .value
            .as_deref(),
        Some("自动")
    );
    let expected_overlay_label = session
        .handle
        .with(|ctx| ctx.tr("settings.passthrough_overlay"));
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:overlay"))
            .unwrap()
            .unwrap()
            .label
            .as_deref(),
        Some(expected_overlay_label.as_str())
    );

    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(saved.options.language.locale(), "zh-CN");
    assert_eq!(saved.options.passthrough_mouse_report_rate, 0);
}

#[test]
fn report_rate_combobox_syncs_existing_preferences_and_escape_keeps_selection() {
    let mut session = open_sized(900., 1200.);
    session.settle();
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();
    let focus = FocusObserver::install(&mut session.app);

    session.handle.update(true, |controller, _| {
        controller
            .runtime
            .config
            .options
            .passthrough_mouse_report_rate = 500;
    });
    session.app.run_for(Duration::ZERO).unwrap();

    session.app.press("id:nav-3").unwrap();
    let combobox_selector = "id:report-rate-group >> role:combobox";
    let initial_combo = session
        .app
        .screen()
        .accessibility(Some(combobox_selector))
        .unwrap()
        .unwrap();
    assert_eq!(initial_combo.value.as_deref(), Some("500 Hz"));

    focus.tab_to(&mut session.app, "report-rate", 20);
    session.app.press_key("enter").unwrap();
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some(combobox_selector))
            .unwrap()
            .unwrap()
            .expanded,
        Some(true)
    );

    session.app.press_key("down").unwrap();
    session.app.press_key("escape").unwrap();

    let closed_combo = session
        .app
        .screen()
        .accessibility(Some(combobox_selector))
        .unwrap()
        .unwrap();
    assert_eq!(closed_combo.expanded, Some(false));
    assert_eq!(closed_combo.value.as_deref(), Some("500 Hz"));
    assert_eq!(
        session
            .handle
            .read(|_, ui| ui.passthrough_mouse_report_rate),
        500
    );

    session.app.press_key("tab").unwrap();
    assert!(
        focus.is_focused(&session.app, "reverse-scroll"),
        "Escape must return keyboard focus to the report-rate combobox before the next Tab stop"
    );
}

#[test]
fn windows_capabilities_preserve_settings_controls_and_hide_mac_approval() {
    let mut session = open_sized(900., 2200.);
    session
        .app
        .set_environment("reduceMotion", |env| env.reduce_motion = true)
        .unwrap();

    session.handle.update(true, |_, ui| {
        ui.capabilities = Capabilities {
            privacy_permissions: false,
            login_approval: false,
            notification_permission: false,
            elevation: true,
            subscription_receivers: false,
        };
    });
    session.app.run_for(Duration::ZERO).unwrap();

    session.app.press("id:nav-3").unwrap();
    for id in [
        "id:autostart-status",
        "id:login-settings",
        "id:notification-settings",
        "id:notification-permission",
    ] {
        assert_eq!(
            session.app.screen().matches(id),
            Ok(false),
            "Windows must not acquire {id}"
        );
    }

    assert_eq!(
        session.app.screen().matches("id:settings-elevate"),
        Ok(true)
    );
    let before = session.handle.read(|_, ui| ui.always_admin);
    session.app.press("id:always-admin").unwrap();
    assert_eq!(
        session
            .app
            .screen()
            .accessibility(Some("id:always-admin"))
            .unwrap()
            .unwrap()
            .checked,
        Some(if !before {
            Checked::True
        } else {
            Checked::False
        })
    );
    let saved = Config::load(&session.path().join("config.json")).unwrap();
    assert_eq!(saved.options.always_admin, !before);
}
