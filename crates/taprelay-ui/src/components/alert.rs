use std::rc::Rc;

use nsh_core::{LiveRegion, prelude::*};

use crate::{
    components::button::{Button, ButtonVariant},
    icons::{IconName, icon},
    theme::{RADIUS_LG_PT, adaptive_color},
    typography::{BODY_SMALL, DESCRIPTION_SMALL},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlertTone {
    Default,
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

impl AlertTone {
    pub const fn default_icon(self) -> IconName {
        match self {
            Self::Default | Self::Info => IconName::Info,
            Self::Success => IconName::CircleCheck,
            Self::Warning => IconName::TriangleAlert,
            Self::Error => IconName::CircleX,
        }
    }

    pub fn foreground(self) -> AdaptiveColor {
        match self {
            Self::Default => adaptive_color(|p| p.foreground),
            Self::Info => adaptive_color(|p| p.info),
            Self::Success => adaptive_color(|p| p.success),
            Self::Warning => adaptive_color(|p| p.warning),
            Self::Error => adaptive_color(|p| p.danger),
        }
    }
}

pub struct ActionAlert {
    tone: AlertTone,
    leading_icon: Option<IconName>,
    title: Option<Reactive<SharedString>>,
    message: Reactive<SharedString>,
    action: Option<Button>,
    on_close: Option<Rc<dyn Fn()>>,
    close_accessibility_label: Option<SharedString>,
    accessibility_label: Option<Reactive<SharedString>>,
    test_id: Option<SharedString>,
}

impl ActionAlert {
    pub fn new(message: impl IntoReactive<SharedString>) -> Self {
        Self {
            tone: AlertTone::Info,
            leading_icon: None,
            title: None,
            message: message.into_reactive(),
            action: None,
            on_close: None,
            close_accessibility_label: None,
            accessibility_label: None,
            test_id: None,
        }
    }

    pub fn info(message: impl IntoReactive<SharedString>) -> Self {
        Self::new(message).tone(AlertTone::Info)
    }

    pub fn success(message: impl IntoReactive<SharedString>) -> Self {
        Self::new(message).tone(AlertTone::Success)
    }

    pub fn warning(message: impl IntoReactive<SharedString>) -> Self {
        Self::new(message).tone(AlertTone::Warning)
    }

    pub fn error(message: impl IntoReactive<SharedString>) -> Self {
        Self::new(message).tone(AlertTone::Error)
    }

    pub fn tone(mut self, tone: AlertTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn icon(mut self, name: IconName) -> Self {
        self.leading_icon = Some(name);
        self
    }

    pub fn title(mut self, title: impl IntoReactive<SharedString>) -> Self {
        self.title = Some(title.into_reactive());
        self
    }

    pub fn action(mut self, button: Button) -> Self {
        self.action = Some(button);
        self
    }

    pub fn on_close(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    pub fn close_accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_accessibility_label = Some(label.into());
        self
    }

    pub fn accessibility_label(mut self, label: impl IntoReactive<SharedString>) -> Self {
        self.accessibility_label = Some(label.into_reactive());
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }
}

impl IntoElement for ActionAlert {
    fn into_element(self) -> AnyElement {
        let fg = self.tone.foreground();
        let (bg, border_col) = if self.tone == AlertTone::Default {
            (
                adaptive_color(|p| p.background),
                adaptive_color(|p| p.border),
            )
        } else {
            (
                fg.map(|c| c.mix_oklab(transparent_white(), 0.04)),
                fg.map(|c| c.mix_oklab(transparent_white(), 0.30)),
            )
        };
        let icon_name = self
            .leading_icon
            .unwrap_or_else(|| self.tone.default_icon());

        let title_for_label = self.title.clone();
        let msg_for_label = self.message.clone();
        let custom_a11y = self.accessibility_label;

        let computed_label = move || {
            if let Some(override_label) = &custom_a11y {
                return override_label.get();
            }
            let msg = msg_for_label.get();
            match &title_for_label {
                Some(t) => {
                    let title_text = t.get();
                    if title_text.is_empty() {
                        msg
                    } else {
                        SharedString::from(format!("{title_text}: {msg}"))
                    }
                }
                None => msg,
            }
        };

        let mut text_col = view().flex_1().gap(rems(0.1875));
        if let Some(title) = self.title {
            text_col = text_col.child(
                text(move || title.get())
                    .text_size(BODY_SMALL)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg),
            );
        }
        let message_prop = self.message;
        text_col = text_col.child(
            text(move || message_prop.get())
                .text_size(DESCRIPTION_SMALL)
                .text_color(fg),
        );

        let mut root = view()
            .w_full()
            .flex_row()
            .items_center()
            .gap(rems(0.75))
            .px(rems(0.875))
            .py(rems(0.6875))
            .rounded(px(RADIUS_LG_PT))
            .bg(bg)
            .border_1()
            .border_color(border_col)
            .role(AccessibilityRole::Alert)
            .accessibility_live_region(|| LiveRegion::Assertive)
            .label(computed_label)
            .child(icon(icon_name).size(rems(1.0)).color(fg))
            .child(text_col);

        if let Some(id) = self.test_id {
            root = root.test_id(&id);
        }
        if let Some(action_btn) = self.action {
            root = root.child(
                action_btn
                    .variant(ButtonVariant::Ghost)
                    .small()
                    .text_color(fg),
            );
        }
        if let Some(on_close) = self.on_close {
            let close_label = self
                .close_accessibility_label
                .unwrap_or_else(|| SharedString::from("Close alert"));
            let close_btn = Button::ghost()
                .xsmall()
                .icon(IconName::Close)
                .text_color(fg)
                .accessibility_label(close_label)
                .on_press(move || on_close());
            root = root.child(close_btn);
        }

        root.into_element()
    }
}
