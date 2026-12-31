use super::*;
use crate::config::WizardStep;

impl Controller {
    pub fn recording(&self) -> bool {
        self.runtime.capture().is_some()
    }

    pub(super) fn editor_locked(&self) -> bool {
        self.exit.is_some()
            || self.updates.committing()
            || self.runtime.edits_blocked()
            || self.recording()
            || self.runtime.stopped()
    }

    pub fn cancel_capture(&mut self) -> Result<()> {
        if !self.runtime.capture_may_be_active() {
            return Ok(());
        }
        self.runtime
            .apply_binding_command(BindingCommand::CancelCapture)
    }

    pub fn binding_action(&mut self, ui: &mut Presentation, command: BindingCommand) -> Result<()> {
        if self.exit.is_some()
            || (command == BindingCommand::BeginFirstPlayPause
                && (ui.mode != 1 || WizardStep::from_page(ui.wizard_page) != WizardStep::Shortcut))
        {
            return Ok(());
        }
        let result = self.runtime.apply_binding_command(command);
        self.sync(ui);
        result
    }

    pub fn action(&mut self, ui: &mut Presentation, name: Action, value: &str) -> Result<()> {
        self.runtime.poll();
        if self.check_desktop_init_failure(ui) {
            self.sync(ui);
            return Ok(());
        }
        if self.exit.is_some() && !matches!(name, Action::Show) {
            return Ok(());
        }
        if name == Action::Quit && self.updates.committing() {
            if self.hidden {
                self.show_window(ui)?;
            }
            return Ok(());
        }
        #[cfg(windows)]
        if name == Action::Elevate && self.updates.blocks_elevation() {
            return Ok(());
        }
        if !matches!(
            name,
            Action::Show | Action::Resume | Action::LoadUpdateNotes
        ) {
            self.runtime.consume_ui_input();
        }
        if (!self.passed || self.fatal.is_some())
            && !matches!(
                name,
                Action::Show
                    | Action::ShowSettings
                    | Action::Close
                    | Action::Quit
                    | Action::Retry
                    | Action::BluetoothSettings
            )
            && !(self.fatal.is_none()
                && matches!(
                    name,
                    Action::LoadUpdateNotes
                        | Action::UpdateReleaseNotes
                        | Action::AcceptUpdate
                        | Action::SkipUpdate
                        | Action::RemindUpdateLater
                ))
        {
            return Ok(());
        }
        let ends_session = name == Action::Quit
            || (cfg!(windows) && name == Action::Elevate)
            || (name == Action::AcceptUpdate && self.updates.requires_restart());
        if (ends_session
            || matches!(
                name,
                Action::Navigate
                    | Action::EditMapping
                    | Action::Close
                    | Action::Wizard
                    | Action::Elevate
            ))
            && self.mapping_draft.is_some()
            && !self.mapping_leave(ui, Some((name, value.to_owned())))?
        {
            return Ok(());
        }
        if ends_session && !self.group_leave(ui, name)? {
            return Ok(());
        }
        match name {
            Action::SetAutoCheckUpdates => {
                let enabled = action::toggle(value)?;
                self.runtime.config.options.auto_check_updates = enabled;
                self.updates.auto_changed(enabled, Instant::now());
                self.save_pending = true;
            }
            Action::CheckUpdates => self.updates.check(true, Instant::now()),
            Action::LoadUpdateNotes => self.updates.load_notes(),
            Action::UpdateReleaseNotes => {
                let outcome = self.updates.open_release_notes(&self.desktop);
                self.track_open(outcome)?;
            }
            Action::AcceptUpdate => self.accept_update()?,
            Action::SkipUpdate | Action::RemindUpdateLater => {
                if let Some(tag) = self.updates.dismiss()
                    && name == Action::SkipUpdate
                {
                    self.runtime.config.options.skipped_update_version = Some(tag);
                    self.save_pending = true;
                }
            }
            Action::EditMapping => {
                self.mapping_command(ui, "edit", value)?;
            }
            Action::Show | Action::ShowSettings => {
                self.show_window(ui)?;
                if name == Action::ShowSettings && self.passed && self.fatal.is_none() {
                    ui.mode = 2;
                    return self.action(ui, Action::Navigate, "3");
                }
            }
            Action::Close => {
                if self.runtime.config.options.close_to_tray && self.fatal.is_none() {
                    self.cancel_capture()?;
                    self.save_geometry(ui);
                    if !self.runtime.config.options.close_hint_seen
                        && self.desktop.init_state() == desktop::DesktopInitState::Ready
                    {
                        self.desktop
                            .notify("TapRelay", &self.tr(keys::TRAY_CLOSE_HINT));
                        self.runtime.config.options.close_hint_seen = true;
                        self.save_pending = true;
                    }
                    ui.window_command = Some(WindowCommand::Hide);
                    self.hidden = true;
                } else {
                    self.action(ui, Action::Quit, "")?;
                }
            }
            Action::Quit => {
                self.runtime.shutdown()?;
                self.exit = Some(ExitIntent::Quit);
            }
            Action::Navigate => {
                let target = action::page(value)?.clamp(0, 4);
                let needs_group_selection = target == 4
                    && ui.groups.selected_id.is_empty()
                    && !self.latest_group_rules().groups.is_empty();
                if ui.mode == 2
                    && ui.page == target
                    && !ui.mapping.open
                    && !ui.groups.confirming_delete
                    && ui.groups.error.is_empty()
                    && !needs_group_selection
                    && !self.runtime.capture_may_be_active()
                {
                    return Ok(());
                }
                if ui.page == 4 && target != 4 {
                    let _ = self.flush_pending_rename(ui, false);
                }
                if !self.runtime.stopped() {
                    self.cancel_capture()?;
                }
                ui.mapping.open = false;
                ui.page = target;
                ui.groups.error = "".into();
                ui.groups.confirming_delete = false;
                if target == 4 {
                    self.ensure_group_selected(ui);
                }
            }
            Action::Listen => {
                self.runtime.set_listening(!self.runtime.listening)?;
            }
            Action::Test => {
                self.runtime.send()?;
            }
            Action::Refresh => self.runtime.refresh()?,
            Action::Retry | Action::Resume => {
                if self.recovering && self.started.elapsed() < Duration::from_secs(2) {
                    return Ok(());
                }
                if name == Action::Resume {
                    self.runtime.resume()?;
                } else {
                    self.runtime.start_bluetooth()?;
                }
                self.recovering = true;
                self.started = Instant::now();
                self.stage_since = Instant::now();
                self.last_error.clear();
            }
            Action::BluetoothSettings => {
                let outcome = self.desktop.bluetooth_settings();
                self.track_open(outcome)?;
            }
            Action::NotificationSettings => {
                let outcome = self.desktop.notification_settings();
                self.track_open(outcome)?;
            }
            Action::LoginSettings => {
                let outcome = self.desktop.login_settings();
                self.track_open(outcome)?;
            }
            Action::InputMonitoringSettings | Action::BluetoothPermissions => {
                let outcome =
                    self.desktop
                        .open_settings(if name == Action::InputMonitoringSettings {
                            desktop::SettingsTarget::InputMonitoring
                        } else {
                            desktop::SettingsTarget::BluetoothPermission
                        });
                self.track_open(outcome)?;
            }
            Action::Repository => {
                let outcome = self
                    .desktop
                    .open_url("https://github.com/AuroraZiling/TapRelay");
                self.track_open(outcome)?;
            }
            Action::Homepage => {
                let outcome = self.desktop.open_url(if self.locale().starts_with("zh") {
                    "https://taprelay.ziling.moe/zh/"
                } else {
                    "https://taprelay.ziling.moe/en/"
                });
                self.track_open(outcome)?;
            }
            Action::License => {
                let outcome = self
                    .desktop
                    .open_url("https://github.com/AuroraZiling/TapRelay/blob/main/LICENSE");
                self.track_open(outcome)?;
            }
            Action::ThirdPartyNotices => {
                let outcome = self.desktop.open_url(
                    "https://github.com/AuroraZiling/TapRelay/blob/main/THIRD_PARTY_NOTICES.md",
                );
                self.track_open(outcome)?;
            }
            Action::AppFolder => {
                let path = crate::installation::app_directory()?;
                let outcome = self.desktop.open_url(&path.to_string_lossy());
                self.track_open(outcome)?;
            }
            Action::LogsFolder => {
                let path = crate::logging::log_directory(&self.path)?;
                let outcome = self.desktop.open_url(&path.to_string_lossy());
                self.track_open(outcome)?;
            }
            Action::Device | Action::PairDevice => {
                if let Some(target) = self
                    .runtime
                    .state
                    .targets
                    .iter()
                    .find(|t| t.matches_id(value))
                    .cloned()
                {
                    if name == Action::PairDevice {
                        self.runtime.pair(target.id)?;
                    } else {
                        self.runtime.choose(target.id)?;
                    }
                }
            }
            Action::DisconnectDevice => self.runtime.disconnect()?,
            Action::Wizard => {
                self.cancel_capture()?;
                ui.mode = 1;
                self.runtime.config.wizard = Default::default();
                ui.wizard_page = self.runtime.config.wizard.page.into();
                self.save_pending = true;
            }
            Action::WizardNext | Action::WizardBack => {
                let current = WizardStep::from_page(ui.wizard_page);
                if self.recording()
                    || (current == WizardStep::Shortcut && self.runtime.busy())
                    || (name == Action::WizardNext
                        && !taprelay_core::devices::receiver_next_allowed(&self.runtime.state))
                {
                    return Ok(());
                }
                let step = match (current, name) {
                    (WizardStep::Receiver, Action::WizardNext)
                    | (WizardStep::Test, Action::WizardBack) => WizardStep::Shortcut,
                    (WizardStep::Shortcut, Action::WizardBack) => WizardStep::Receiver,
                    (WizardStep::Shortcut, Action::WizardNext) => WizardStep::Test,
                    _ => return Ok(()),
                };
                ui.wizard_page = step as i32;
                self.runtime.config.wizard.page = step as u8;
                self.save_pending = true;
            }
            Action::WizardFinish => {
                self.cancel_capture()?;
                self.runtime.config.wizard.dismissed = true;
                self.save_pending = true;
                ui.mode = 2;
                ui.page = 0;
            }
            Action::Theme => {
                self.runtime.config.options.theme = ThemeSetting::from_name(value)
                    .with_context(|| format!("Unknown theme: {value}"))?;
                self.save_pending = true;
            }
            Action::Language => {
                self.runtime.config.options.language = Language::from_name(value)
                    .with_context(|| format!("Unknown language: {value}"))?;
                self.save_pending = true;
            }
            Action::SetStartHidden => {
                self.runtime.config.options.start_hidden = action::toggle(value)?;
                self.save_pending = true;
            }
            Action::SetAutoListen => {
                self.runtime.config.options.auto_listen = action::toggle(value)?;
                self.save_pending = true;
            }
            Action::SetPassthroughOverlay => {
                self.runtime.config.options.passthrough_overlay = action::toggle(value)?;
                self.save_pending = true;
            }
            Action::SetPassthroughReverseScroll => {
                self.runtime
                    .set_passthrough_reverse_scroll(action::toggle(value)?)?;
                self.save_pending = true;
            }
            Action::SetPassthroughMouseReportRate => {
                self.runtime
                    .set_passthrough_mouse_report_rate(value.parse()?)?;
                self.save_pending = true;
            }
            Action::SetCloseToTray => {
                self.runtime.config.options.close_to_tray = action::toggle(value)?;
                self.save_pending = true;
            }
            Action::SetAlwaysAdmin => {
                self.runtime.config.options.always_admin = action::toggle(value)?;
                self.save_pending = true;
            }
            Action::SetNotifications => {
                self.runtime.config.options.notifications = action::toggle(value)?;
                self.save_pending = true;
            }
            Action::SetConnectionWaitWarning => {
                self.runtime.config.options.connection_wait_warning = action::toggle(value)?;
                self.save_pending = true;
            }
            Action::SetAutostart => {
                // Read back what the OS accepted instead of trusting the request.
                self.runtime.config.options.autostart =
                    self.desktop.set_autostart(action::toggle(value)?)?;
                if ui.capabilities.login_approval {
                    self.sync_autostart(ui);
                }
                self.save_pending = true;
            }
            Action::Elevate => {
                self.cancel_capture()?;
                #[cfg(windows)]
                {
                    self.exit = Some(ExitIntent::Elevate);
                }
                #[cfg(target_os = "macos")]
                {
                    let outcome = self
                        .desktop
                        .open_settings(desktop::SettingsTarget::Accessibility);
                    self.track_open(outcome)?;
                }
            }
        }
        self.sync(ui);
        self.save_config();
        Ok(())
    }

    pub(super) fn continue_navigation(&mut self, ui: &mut Presentation) -> Result<()> {
        if let Some((action, value)) = self.pending_navigation.take() {
            self.action(ui, action, &value)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presenter::controller::startup_tests::{controller, ready};
    use std::sync::{Arc, mpsc};

    #[test]
    fn homepage_follows_the_effective_language_and_manual_overrides() {
        let (mut app, _folder) = controller(ready());
        let (tx, rx) = mpsc::channel();
        app.desktop = Shell::Proxy(desktop::DesktopProxy::new_with_openers_for_test(
            Arc::new(|job| job()),
            move |url| {
                tx.send(url.to_owned())?;
                Ok(())
            },
            |_| Ok(()),
        ));
        app.passed = true;
        app.system_language = Some("zh-CN".into());
        app.runtime.config.options.language = Language::System;
        let mut ui = Presentation::default();
        app.action(&mut ui, Action::Homepage, "").unwrap();
        assert_eq!(rx.try_recv().unwrap(), "https://taprelay.ziling.moe/zh/");
        app.action(&mut ui, Action::Language, "en").unwrap();
        app.action(&mut ui, Action::Homepage, "").unwrap();
        assert_eq!(rx.try_recv().unwrap(), "https://taprelay.ziling.moe/en/");
    }
}
