use nsh_core::{LineHeight, prelude::*};

use crate::{
    theme::{RADIUS_LG_PT, adaptive_color},
    typography::TITLE_COMPACT,
};

pub struct Card {
    title: Option<Reactive<SharedString>>,
    header_right: Option<AnyElement>,
    children: Vec<AnyElement>,
    padding: Length,
    gap: Length,
    bg_override: Option<Reactive<AdaptiveColor>>,
    border_override: Option<Reactive<AdaptiveColor>>,
    always_bordered: bool,
    overflow_hidden: bool,
    element_ref: Option<ElementRef>,
    test_id: Option<SharedString>,
    custom_style: Option<Box<dyn FnOnce(View) -> View>>,
}

impl Default for Card {
    fn default() -> Self {
        Self::new()
    }
}

impl Card {
    pub fn new() -> Self {
        Self {
            title: None,
            header_right: None,
            children: Vec::new(),
            padding: rems(1.0).into(),
            gap: rems(1.0).into(),
            bg_override: None,
            border_override: None,
            always_bordered: false,
            overflow_hidden: false,
            element_ref: None,
            test_id: None,
            custom_style: None,
        }
    }

    pub fn title(mut self, title: impl IntoReactive<SharedString>) -> Self {
        self.title = Some(title.into_reactive());
        self
    }

    pub fn header_right(mut self, element: impl IntoElement) -> Self {
        self.header_right = Some(element.into_element());
        self
    }

    pub fn padding(mut self, padding: impl Into<Length>) -> Self {
        self.padding = padding.into();
        self
    }

    pub fn gap(mut self, gap: impl Into<Length>) -> Self {
        self.gap = gap.into();
        self
    }

    pub fn bg(mut self, color: impl IntoReactive<AdaptiveColor>) -> Self {
        self.bg_override = Some(color.into_reactive());
        self
    }

    pub fn border_color(mut self, color: impl IntoReactive<AdaptiveColor>) -> Self {
        self.border_override = Some(color.into_reactive());
        self.always_bordered = true;
        self
    }

    pub fn always_bordered(mut self, bordered: bool) -> Self {
        self.always_bordered = bordered;
        self
    }

    pub fn overflow_hidden(mut self) -> Self {
        self.overflow_hidden = true;
        self
    }

    pub fn element_ref(mut self, handle: &ElementRef) -> Self {
        self.element_ref = Some(*handle);
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }

    pub fn children(mut self, items: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.children
            .extend(items.into_iter().map(IntoElement::into_element));
        self
    }

    pub fn with_style(mut self, f: impl FnOnce(View) -> View + 'static) -> Self {
        self.custom_style = Some(Box::new(f));
        self
    }
}

impl IntoElement for Card {
    fn into_element(self) -> AnyElement {
        let bg_override = self.bg_override;
        let border_override = self.border_override;
        let always_bordered = self.always_bordered;

        let mut body = view()
            .w_full()
            .p(self.padding)
            .gap(self.gap)
            .rounded(px(RADIUS_LG_PT))
            .bg(move || {
                bg_override
                    .as_ref()
                    .map(Reactive::get)
                    .unwrap_or_else(|| adaptive_color(|p| p.group_box))
            })
            .text_color(adaptive_color(|p| p.group_box_foreground))
            .border(move || {
                if always_bordered || !dark() {
                    px(1.0)
                } else {
                    px(0.0)
                }
            })
            .border_color(move || {
                border_override
                    .as_ref()
                    .map(Reactive::get)
                    .unwrap_or_else(|| adaptive_color(|p| p.border))
            });

        if self.overflow_hidden {
            body = body.overflow_hidden();
        }
        if let Some(handle) = &self.element_ref {
            body = body.element_ref(handle);
        }
        if let Some(custom) = self.custom_style {
            body = custom(body);
        }
        for child in self.children {
            body = body.child(child);
        }

        if let Some(title_prop) = self.title {
            let mut header = view().w_full().flex_row().items_center().justify_between();
            header = header.child(
                text(move || title_prop.get())
                    .role(AccessibilityRole::Header)
                    .accessibility_level(2u32)
                    .text_size(TITLE_COMPACT)
                    .line_height(LineHeight::Multiple(1.25))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(adaptive_color(|p| p.muted_foreground)),
            );
            if let Some(right) = self.header_right {
                header = header.child(right);
            }

            let mut wrapper = view().w_full().gap(rems(0.75)).child(header).child(body);
            if let Some(id) = self.test_id {
                wrapper = wrapper.test_id(&id);
            }
            wrapper.into_element()
        } else {
            if let Some(id) = self.test_id {
                body = body.test_id(&id);
            }
            body.into_element()
        }
    }
}
