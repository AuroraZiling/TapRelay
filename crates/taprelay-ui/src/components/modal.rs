use std::rc::Rc;

use nsh_base::dialog;
use nsh_core::prelude::*;

use crate::{
    theme::{RADIUS_XL_PT, adaptive_color},
    typography::{DESCRIPTION_SMALL, TITLE_SMALL},
};

pub struct ModalCard {
    title: Option<Reactive<SharedString>>,
    description: Option<Reactive<SharedString>>,
    accessibility_label: Option<Reactive<SharedString>>,
    role: AccessibilityRole,
    width: Reactive<Length>,
    close_on_escape: Reactive<bool>,
    close_on_backdrop_press: Reactive<bool>,
    auto_focus: Reactive<bool>,
    children: Vec<AnyElement>,
    footer: Option<AnyElement>,
    test_id: Option<SharedString>,
    on_cancel: Option<Rc<dyn Fn()>>,
}

impl Default for ModalCard {
    fn default() -> Self {
        Self::new()
    }
}

impl ModalCard {
    pub fn host<E: IntoElement>(
        open: impl IntoReactive<bool>,
        render: impl Fn() -> E + 'static,
    ) -> View {
        let open = open.into_reactive();
        let modal = when(open.clone(), render);
        // NSH slides the entire native dialog, including its exit snapshot.
        // Keep the tint on the stationary host and hit testing in the dialog.
        view()
            .absolute()
            .inset_0()
            .pointer_events(PointerEvents::BoxNone)
            .bg(move || {
                if open.get() {
                    Hsla::black().opacity(0.45).into()
                } else {
                    AdaptiveColor::TRANSPARENT
                }
            })
            .transition_colors()
            .duration(nsh_core::navigation::FADE.as_millis() as f32)
            .child(modal)
    }

    pub fn new() -> Self {
        Self {
            title: None,
            description: None,
            accessibility_label: None,
            role: AccessibilityRole::Dialog,
            width: Reactive::Static(rems(30.0).into()),
            close_on_escape: Reactive::Static(true),
            close_on_backdrop_press: Reactive::Static(false),
            auto_focus: Reactive::Static(true),
            children: Vec::new(),
            footer: None,
            test_id: None,
            on_cancel: None,
        }
    }

    pub fn title(mut self, title: impl IntoReactive<SharedString>) -> Self {
        self.title = Some(title.into_reactive());
        self
    }

    pub fn description(mut self, description: impl IntoReactive<SharedString>) -> Self {
        self.description = Some(description.into_reactive());
        self
    }

    pub fn accessibility_label(mut self, label: impl IntoReactive<SharedString>) -> Self {
        self.accessibility_label = Some(label.into_reactive());
        self
    }

    pub fn alert_dialog(mut self) -> Self {
        self.role = AccessibilityRole::AlertDialog;
        self
    }

    pub fn width(mut self, width: impl IntoReactive<Length>) -> Self {
        self.width = width.into_reactive();
        self
    }

    pub fn close_on_escape(mut self, close: impl IntoReactive<bool>) -> Self {
        self.close_on_escape = close.into_reactive();
        self
    }

    pub fn close_on_backdrop_press(mut self, close: impl IntoReactive<bool>) -> Self {
        self.close_on_backdrop_press = close.into_reactive();
        self
    }

    pub fn auto_focus(mut self, focus: impl IntoReactive<bool>) -> Self {
        self.auto_focus = focus.into_reactive();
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

    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_element());
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }

    pub fn on_cancel(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }
}

impl IntoElement for ModalCard {
    fn into_element(self) -> AnyElement {
        let title_for_dialog = self.title.clone();
        let a11y_prop = self.accessibility_label;
        let close_on_escape = self.close_on_escape;
        let close_on_backdrop = self.close_on_backdrop_press;
        let on_cancel = self.on_cancel;

        let dialog_label = move || {
            if let Some(explicit) = &a11y_prop {
                Some(explicit.get())
            } else {
                title_for_dialog.as_ref().map(Reactive::get)
            }
        };

        let mut card = view()
            .w(self.width)
            .max_w_full()
            .p(rems(1.25))
            .gap(rems(1.0))
            .rounded(px(RADIUS_XL_PT))
            .bg(adaptive_color(|p| p.group_box))
            .text_color(adaptive_color(|p| p.group_box_foreground))
            .border_1()
            .border_color(adaptive_color(|p| p.border))
            .shadow_xl();

        if let Some(id) = self.test_id {
            card = card.test_id(&id);
        }

        if self.title.is_some() || self.description.is_some() {
            let mut header = view().w_full().gap(rems(0.25));
            if let Some(title) = self.title {
                header = header.child(
                    text(move || title.get())
                        .role(AccessibilityRole::Header)
                        .accessibility_level(2u32)
                        .text_size(TITLE_SMALL)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(adaptive_color(|p| p.foreground)),
                );
            }
            if let Some(desc) = self.description {
                header = header.child(
                    text(move || desc.get())
                        .text_size(DESCRIPTION_SMALL)
                        .text_color(adaptive_color(|p| p.muted_foreground)),
                );
            }
            card = card.child(header);
        }

        for child in self.children {
            card = card.child(child);
        }

        if let Some(footer) = self.footer {
            card = card.child(
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_end()
                    .gap(rems(0.5))
                    .child(footer),
            );
        }

        let on_cancel_backdrop = on_cancel.clone();
        let close_on_backdrop_for_press = close_on_backdrop.clone();
        let backdrop = view()
            .flex_1()
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .p(rems(1.0))
            // Direct2D skips a transparent solid fill. Record the full window bounds
            // so NSH's exit bitmap doesn't crop and offset the card a second time.
            .when(cfg!(windows), |v| {
                v.bg_linear_to_b()
                    .gradient_from(AdaptiveColor::TRANSPARENT)
                    .gradient_to(AdaptiveColor::TRANSPARENT)
            })
            .child(
                view()
                    .absolute()
                    .inset_0()
                    .focusable(false)
                    .on_press(move || {
                        if untracked(|| close_on_backdrop_for_press.get())
                            && let Some(cb) = &on_cancel_backdrop
                        {
                            cb();
                        }
                    }),
            )
            .child(card);

        let close_on_escape_for_prop = close_on_escape.clone();
        let mut modal_el = dialog()
            .role(self.role)
            .optional_label(dialog_label)
            .close_on_escape(close_on_escape_for_prop)
            .close_on_backdrop_press(close_on_backdrop)
            .auto_focus(self.auto_focus)
            .child(backdrop);

        // `Dialog::on_cancel` fires on every Escape press regardless of `close_on_escape`,
        // so gate dismissal on `close_on_escape` to honor active shortcut-capture locks.
        if let Some(cb) = on_cancel {
            modal_el = modal_el.on_cancel(move || {
                if untracked(|| close_on_escape.get()) {
                    cb();
                }
            });
        }

        modal_el.into_element()
    }
}
