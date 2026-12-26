use nsh_core::prelude::*;

use crate::{
    icons::{IconName, icon},
    theme::{RADIUS_SM_PT, adaptive_color},
    typography::{DESCRIPTION_COMPACT, DESCRIPTION_SMALL},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TagTone {
    #[default]
    Neutral,
    Primary,
    Secondary,
    Success,
    Info,
    Warning,
    Danger,
}

pub struct Tag {
    tone: TagTone,
    outline: bool,
    large: bool,
    borderless: bool,
    leading_icon: Option<IconName>,
    label: Option<Reactive<SharedString>>,
    children: Vec<AnyElement>,
    max_width: Option<Length>,
    test_id: Option<SharedString>,
    custom_style: Option<Box<dyn FnOnce(View) -> View>>,
}

impl Default for Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl Tag {
    pub fn new() -> Self {
        Self {
            tone: TagTone::Neutral,
            outline: false,
            large: false,
            borderless: false,
            leading_icon: None,
            label: None,
            children: Vec::new(),
            max_width: None,
            test_id: None,
            custom_style: None,
        }
    }

    pub fn neutral() -> Self {
        Self::new().tone(TagTone::Neutral)
    }

    pub fn primary() -> Self {
        Self::new().tone(TagTone::Primary)
    }

    pub fn secondary() -> Self {
        Self::new().tone(TagTone::Secondary)
    }

    pub fn success() -> Self {
        Self::new().tone(TagTone::Success)
    }

    pub fn info() -> Self {
        Self::new().tone(TagTone::Info)
    }

    pub fn warning() -> Self {
        Self::new().tone(TagTone::Warning)
    }

    pub fn danger() -> Self {
        Self::new().tone(TagTone::Danger)
    }

    pub fn tone(mut self, tone: TagTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn outline(mut self) -> Self {
        self.outline = true;
        self
    }

    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }

    pub fn border_0(mut self) -> Self {
        self.borderless = true;
        self
    }

    pub fn icon(mut self, name: IconName) -> Self {
        self.leading_icon = Some(name);
        self
    }

    pub fn label(mut self, label: impl IntoReactive<SharedString>) -> Self {
        self.label = Some(label.into_reactive());
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }

    pub fn max_w(mut self, max_width: impl Into<Length>) -> Self {
        self.max_width = Some(max_width.into());
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }

    pub fn with_style(mut self, f: impl FnOnce(View) -> View + 'static) -> Self {
        self.custom_style = Some(Box::new(f));
        self
    }
}

impl IntoElement for Tag {
    fn into_element(self) -> AnyElement {
        let fg = match self.tone {
            TagTone::Neutral | TagTone::Secondary => adaptive_color(|p| p.secondary_foreground),
            TagTone::Primary => adaptive_color(|p| p.primary),
            TagTone::Success => adaptive_color(|p| p.success),
            TagTone::Info => adaptive_color(|p| p.info),
            TagTone::Warning => adaptive_color(|p| p.warning),
            TagTone::Danger => adaptive_color(|p| p.danger),
        };

        let bg = if self.outline {
            AdaptiveColor::TRANSPARENT
        } else {
            match self.tone {
                TagTone::Neutral | TagTone::Secondary => adaptive_color(|p| p.secondary),
                TagTone::Primary => {
                    adaptive_color(|p| p.primary.opacity(if p.is_dark { 0.18 } else { 0.12 }))
                }
                TagTone::Success => {
                    adaptive_color(|p| p.success.opacity(if p.is_dark { 0.18 } else { 0.12 }))
                }
                TagTone::Info => {
                    adaptive_color(|p| p.info.opacity(if p.is_dark { 0.18 } else { 0.12 }))
                }
                TagTone::Warning => {
                    adaptive_color(|p| p.warning.opacity(if p.is_dark { 0.18 } else { 0.12 }))
                }
                TagTone::Danger => {
                    adaptive_color(|p| p.danger.opacity(if p.is_dark { 0.18 } else { 0.12 }))
                }
            }
        };

        let border_col = match self.tone {
            TagTone::Neutral | TagTone::Secondary => adaptive_color(|p| p.border),
            TagTone::Primary => adaptive_color(|p| p.primary.opacity(0.35)),
            TagTone::Success => adaptive_color(|p| p.success.opacity(0.35)),
            TagTone::Info => adaptive_color(|p| p.info.opacity(0.35)),
            TagTone::Warning => adaptive_color(|p| p.warning.opacity(0.35)),
            TagTone::Danger => adaptive_color(|p| p.danger.opacity(0.35)),
        };

        let (pad_x, pad_y, font_len, icon_len) = if self.large {
            (rems(0.625), rems(0.25), DESCRIPTION_SMALL, rems(0.875))
        } else {
            (rems(0.4375), rems(0.125), DESCRIPTION_COMPACT, rems(0.75))
        };

        let mut el = view()
            .flex_row()
            .items_center()
            .flex_shrink_0()
            .px(pad_x)
            .py(pad_y)
            .gap(rems(0.25))
            .rounded(px(RADIUS_SM_PT))
            .bg(bg)
            .text_color(fg)
            .when(!self.borderless, |v| v.border_1().border_color(border_col))
            .when(self.borderless, |v| v.border(px(0.0)).border_none());

        if let Some(max_w) = self.max_width {
            el = el.max_w(max_w);
        }
        if let Some(id) = self.test_id {
            el = el.test_id(&id);
        }
        if let Some(leading) = self.leading_icon {
            el = el.child(icon(leading).size(icon_len).color(fg));
        }
        if let Some(label_prop) = self.label {
            el = el.child(
                text(move || label_prop.get())
                    .text_size(font_len)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .truncate(),
            );
        }
        for child in self.children {
            el = el.child(child);
        }
        if let Some(custom) = self.custom_style {
            el = custom(el);
        }

        el.into_element()
    }
}
