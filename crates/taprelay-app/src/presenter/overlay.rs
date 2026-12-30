use crate::{
    presenter::{controller::Shell, presentation::input},
    runtime::passthrough::{Notice, Status},
};
use taprelay_core::function::Shortcut;

#[derive(Default)]
pub struct Overlay {
    native: Option<crate::platform::desktop::Overlay>,
    notice: Option<Notice>,
    pub(super) exit_shortcut: Option<Shortcut>,
    appearance: Option<(String, [u8; 3], [u8; 3])>,
}

impl Overlay {
    pub fn update(
        &mut self,
        notice: Option<Notice>,
        enabled: bool,
        locale: &str,
        background: [u8; 3],
        foreground: [u8; 3],
    ) {
        self.apply_native(notice, enabled, locale, background, foreground, None);
    }

    pub fn update_with_shell(
        &mut self,
        shell: &Shell,
        notice: Option<Notice>,
        enabled: bool,
        locale: &str,
        background: [u8; 3],
        foreground: [u8; 3],
    ) {
        self.apply_native(notice, enabled, locale, background, foreground, Some(shell));
    }

    pub fn hide_with_shell(&mut self, shell: &Shell) {
        match shell {
            Shell::Proxy(proxy) => proxy.overlay_hide(),
            Shell::Headless { .. } => {}
            Shell::Native(_) => {
                if let Some(native) = self.native.as_mut() {
                    native.hide();
                }
            }
        }
        self.notice = None;
    }

    fn text_parts(&self, notice: &Notice, locale: &str) -> (String, String, String) {
        let (prefix, device, mut suffix) = notice.text_parts(locale);
        if notice.status == Status::Controlling
            && let Some(shortcut) = &self.exit_shortcut
        {
            let keys = input::shortcut_labels(locale, shortcut).join("+");
            suffix.push_str(if locale.starts_with("zh") {
                "，"
            } else {
                ", "
            });
            suffix.push_str(&rust_i18n::t!("overlay.exit", locale = locale, keys = keys));
        }
        (prefix, device, suffix)
    }

    fn apply_native(
        &mut self,
        notice: Option<Notice>,
        enabled: bool,
        locale: &str,
        background: [u8; 3],
        foreground: [u8; 3],
        shell: Option<&Shell>,
    ) {
        if !enabled {
            if let Some(shell) = shell {
                self.hide_with_shell(shell);
            } else {
                if let Some(native) = self.native.as_mut() {
                    native.hide();
                }
                self.notice = None;
            }
            return;
        }
        let changed = notice.is_some();
        if let Some(notice) = notice {
            self.notice = Some(notice);
        }
        let appearance = (locale.to_owned(), background, foreground);
        let restyle = self.appearance.as_ref() != Some(&appearance);
        self.appearance = Some(appearance);
        if !(changed || restyle) {
            return;
        }
        let Some(current_notice) = &self.notice else {
            return;
        };
        let (prefix, device, suffix) = self.text_parts(current_notice, locale);
        let duration = changed.then_some(current_notice.duration());
        match shell {
            Some(Shell::Proxy(proxy)) => {
                proxy.overlay_update(
                    locale,
                    (&prefix, &device, &suffix),
                    background,
                    foreground,
                    duration,
                );
            }
            Some(Shell::Headless { .. }) => {}
            Some(Shell::Native(_)) | None => {
                let native = &mut self.native;
                let result = (|| -> anyhow::Result<()> {
                    if native.is_none() {
                        *native = Some(crate::platform::desktop::Overlay::new()?);
                    }
                    native.as_mut().unwrap().update(
                        locale,
                        (&prefix, &device, &suffix),
                        background,
                        foreground,
                        duration,
                    )?;
                    Ok(())
                })();
                if let Err(error) = result {
                    tracing::warn!(%error, "Passthrough overlay unavailable");
                    *native = None;
                    self.notice = None;
                }
            }
        }
    }

    pub fn is_visible(&self) -> bool {
        self.native
            .as_ref()
            .is_some_and(|window| window.is_visible())
    }

    pub fn is_visible_with_shell(&self, shell: &Shell) -> bool {
        match shell {
            Shell::Proxy(proxy) => proxy.overlay_is_visible(),
            Shell::Headless { .. } => false,
            Shell::Native(_) => self.is_visible(),
        }
    }

    pub fn tick(&mut self) {
        if let Some(window) = self.native.as_mut()
            && let Err(error) = window.tick()
        {
            tracing::warn!(%error, "Passthrough overlay animation failed");
            self.native = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use taprelay_core::input::MouseButton;

    #[test]
    fn only_active_control_shows_the_configured_exit_shortcut() {
        let mut notice = Notice {
            status: Status::Controlling,
            device: "Tablet".into(),
        };
        let mut overlay = Overlay::default();
        assert_eq!(overlay.text_parts(&notice, "en"), notice.text_parts("en"));
        overlay.exit_shortcut = Some(Shortcut::mouse(Default::default(), MouseButton::Side2));
        assert!(
            overlay
                .text_parts(&notice, "en")
                .2
                .contains("Side button 2 to exit")
        );
        assert!(
            overlay
                .text_parts(&notice, "zh-CN")
                .2
                .contains("侧键 2 退出透传")
        );
        for status in [Status::Stopped, Status::Disconnected] {
            notice.status = status;
            assert_eq!(overlay.text_parts(&notice, "en"), notice.text_parts("en"));
        }
    }
}
