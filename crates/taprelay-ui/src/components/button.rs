use std::rc::Rc;

use nsh_base::{ButtonElement, TooltipElement, button, tooltip};
use nsh_core::{Checked, prelude::*};

use crate::{
    icons::{IconName, icon},
    theme::{Palette, RADIUS_MD_PT, RADIUS_SM_PT, adaptive_color},
    typography::{CONTROL_LINE_HEIGHT, CONTROL_SMALL, DESCRIPTION_COMPACT},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    Primary,
    #[default]
    Secondary,
    Ghost,
    Danger,
    Link,
    LightActiveTint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonSize {
    XSmall,
    Small,
    #[default]
    Medium,
}

type ButtonStyleFn = Box<dyn FnOnce(ButtonElement) -> ButtonElement>;

pub struct Button {
    variant: ButtonVariant,
    size: ButtonSize,
    leading_icon: Option<IconName>,
    trailing_icon: Option<IconName>,
    icon_scale: f32,
    icon_spin: bool,
    label: Option<Reactive<SharedString>>,
    children: Vec<AnyElement>,
    text_color_override: Option<Reactive<AdaptiveColor>>,
    tooltip_text: Option<SharedString>,
    selected: Reactive<bool>,
    toggled: Reactive<Option<bool>>,
    disabled: Reactive<bool>,
    busy: Reactive<bool>,
    expanded: Reactive<Option<bool>>,
    has_popup: Reactive<bool>,
    role: Option<AccessibilityRole>,
    accessibility_label: Reactive<Option<SharedString>>,
    element_ref: Option<ElementRef>,
    test_id: Option<SharedString>,
    full_width: bool,
    justify_between: bool,
    justify_start: bool,
    on_press: Option<Rc<dyn Fn()>>,
    custom_style: Option<ButtonStyleFn>,
}

impl Default for Button {
    fn default() -> Self {
        Self::new()
    }
}

impl Button {
    pub fn new() -> Self {
        Self {
            variant: ButtonVariant::Secondary,
            size: ButtonSize::Medium,
            leading_icon: None,
            trailing_icon: None,
            icon_scale: 1.0,
            icon_spin: false,
            label: None,
            children: Vec::new(),
            text_color_override: None,
            tooltip_text: None,
            selected: Reactive::Static(false),
            toggled: Reactive::Static(None),
            disabled: Reactive::Static(false),
            busy: Reactive::Static(false),
            expanded: Reactive::Static(None),
            has_popup: Reactive::Static(false),
            role: None,
            accessibility_label: Reactive::Static(None),
            element_ref: None,
            test_id: None,
            full_width: false,
            justify_between: false,
            justify_start: false,
            on_press: None,
            custom_style: None,
        }
    }

    pub fn primary() -> Self {
        Self::new().variant(ButtonVariant::Primary)
    }

    pub fn secondary() -> Self {
        Self::new().variant(ButtonVariant::Secondary)
    }

    pub fn ghost() -> Self {
        Self::new().variant(ButtonVariant::Ghost)
    }

    pub fn danger() -> Self {
        Self::new().variant(ButtonVariant::Danger)
    }

    pub fn link() -> Self {
        Self::new().variant(ButtonVariant::Link)
    }

    pub fn light_active() -> Self {
        Self::new().variant(ButtonVariant::LightActiveTint)
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn xsmall(self) -> Self {
        self.size(ButtonSize::XSmall)
    }

    pub fn small(self) -> Self {
        self.size(ButtonSize::Small)
    }

    pub fn medium(self) -> Self {
        self.size(ButtonSize::Medium)
    }

    pub fn icon(mut self, name: IconName) -> Self {
        self.leading_icon = Some(name);
        self
    }

    pub fn trailing_icon(mut self, name: IconName) -> Self {
        self.trailing_icon = Some(name);
        self
    }

    pub fn icon_scale(mut self, scale: f32) -> Self {
        self.icon_scale = scale;
        self
    }

    pub fn icon_spin(mut self, spin: bool) -> Self {
        self.icon_spin = spin;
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

    pub fn text_color(mut self, color: impl IntoReactive<AdaptiveColor>) -> Self {
        self.text_color_override = Some(color.into_reactive());
        self
    }

    pub fn tooltip(mut self, text_value: impl Into<SharedString>) -> Self {
        self.tooltip_text = Some(text_value.into());
        self
    }

    pub fn selected(mut self, selected: impl IntoReactive<bool>) -> Self {
        self.selected = selected.into_reactive();
        self
    }

    pub fn toggled(mut self, toggled: impl IntoReactive<Option<bool>>) -> Self {
        self.toggled = toggled.into_reactive();
        self
    }

    pub fn pressed(self, pressed: bool) -> Self {
        self.toggled(Some(pressed))
    }

    pub fn disabled(mut self, disabled: impl IntoReactive<bool>) -> Self {
        self.disabled = disabled.into_reactive();
        self
    }

    pub fn busy(mut self, busy: impl IntoReactive<bool>) -> Self {
        self.busy = busy.into_reactive();
        self
    }

    pub fn expanded(mut self, expanded: impl IntoReactive<Option<bool>>) -> Self {
        self.expanded = expanded.into_reactive();
        self
    }

    pub fn has_popup(mut self, has_popup: impl IntoReactive<bool>) -> Self {
        self.has_popup = has_popup.into_reactive();
        self
    }

    pub fn role(mut self, role: AccessibilityRole) -> Self {
        self.role = Some(role);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Reactive::Static(Some(label.into()));
        self
    }

    pub fn optional_accessibility_label(
        mut self,
        label: impl IntoReactive<Option<SharedString>>,
    ) -> Self {
        self.accessibility_label = label.into_reactive();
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

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn justify_start(mut self) -> Self {
        self.justify_start = true;
        self
    }

    pub fn justify_between(mut self) -> Self {
        self.justify_between = true;
        self
    }

    pub fn on_press(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_press = Some(Rc::new(handler));
        self
    }

    pub fn with_style(mut self, f: impl FnOnce(ButtonElement) -> ButtonElement + 'static) -> Self {
        self.custom_style = Some(match self.custom_style.take() {
            Some(prev) => Box::new(move |el| f(prev(el))),
            None => Box::new(f),
        });
        self
    }
}

pub fn styled_tooltip(content: impl Into<SharedString>) -> TooltipElement {
    reactive_tooltip(content.into())
}

pub fn reactive_tooltip(content: impl IntoReactive<SharedString>) -> TooltipElement {
    // Keep the label's measured width: stretching to the rounded popup can wrap its last glyph.
    tooltip()
        .flex_row()
        .px(rems(0.5))
        .py(rems(0.25))
        .rounded(px(RADIUS_SM_PT))
        .bg(adaptive_color(|p| p.popover))
        .border_1()
        .border_color(adaptive_color(|p| p.border))
        .shadow_md()
        .child(
            text(content)
                .max_w(rems(20.0))
                .whitespace_normal()
                .text_size(DESCRIPTION_COMPACT)
                .line_height(CONTROL_LINE_HEIGHT)
                .text_color(adaptive_color(|p| p.popover_foreground)),
        )
}

impl IntoElement for Button {
    fn into_element(self) -> AnyElement {
        let icon_only = self.label.is_none()
            && self.children.is_empty()
            && (self.leading_icon.is_some() ^ self.trailing_icon.is_some());

        let (height, pad_x, gap_len, icon_len, font_len) = match self.size {
            ButtonSize::XSmall => (
                rems(1.5),
                rems(0.5),
                rems(0.25),
                rems(0.8125),
                DESCRIPTION_COMPACT,
            ),
            ButtonSize::Small => (rems(1.75), rems(0.5), rems(0.25), rems(1.0), CONTROL_SMALL),
            ButtonSize::Medium => (rems(2.0), rems(0.625), rems(0.5), rems(1.0), CONTROL_SMALL),
        };

        let variant = self.variant;
        let selected_memo = computed({
            let sel = self.selected.clone();
            move || sel.get()
        });
        let toggled_memo = computed({
            let tog = self.toggled.clone();
            move || tog.get()
        });
        let is_active_choice =
            computed(move || selected_memo.get() || toggled_memo.get() == Some(true));
        let text_override = self.text_color_override;

        let fg_color = Rc::new(move || {
            if let Some(custom) = &text_override {
                return custom.get();
            }
            let is_selected = is_active_choice.get();
            match variant {
                ButtonVariant::Primary => adaptive_color(|p| p.primary_foreground),
                ButtonVariant::Danger => adaptive_color(|p| p.danger_foreground),
                ButtonVariant::Link => adaptive_color(|p| p.link),
                ButtonVariant::LightActiveTint => {
                    if is_selected {
                        adaptive_color(|p| {
                            if p.is_dark {
                                p.primary_foreground
                            } else {
                                p.primary
                            }
                        })
                    } else {
                        adaptive_color(|p| {
                            if p.is_dark {
                                p.secondary_foreground
                            } else {
                                p.foreground
                            }
                        })
                    }
                }
                ButtonVariant::Secondary => {
                    if is_selected {
                        adaptive_color(|p| {
                            if p.is_dark {
                                p.primary_foreground
                            } else {
                                p.primary
                            }
                        })
                    } else {
                        adaptive_color(|p| p.secondary_foreground)
                    }
                }
                ButtonVariant::Ghost => {
                    if is_selected {
                        adaptive_color(|p| p.accent_foreground)
                    } else {
                        adaptive_color(|p| p.foreground)
                    }
                }
            }
        });

        let bg_color = move || {
            let is_selected = is_active_choice.get();
            match variant {
                ButtonVariant::Primary => adaptive_color(|p| p.primary),
                ButtonVariant::Danger => adaptive_color(|p| p.danger),
                ButtonVariant::Link => AdaptiveColor::TRANSPARENT,
                ButtonVariant::LightActiveTint => {
                    if is_selected {
                        adaptive_color(|p| {
                            if p.is_dark {
                                p.primary
                            } else {
                                p.selected_tint_bg()
                            }
                        })
                    } else {
                        adaptive_color(|p| if p.is_dark { p.secondary } else { p.group_box })
                    }
                }
                ButtonVariant::Secondary => {
                    if is_selected {
                        adaptive_color(|p| {
                            if p.is_dark {
                                p.primary
                            } else {
                                p.selected_tint_bg()
                            }
                        })
                    } else {
                        adaptive_color(|p| p.secondary)
                    }
                }
                ButtonVariant::Ghost => {
                    if is_selected {
                        adaptive_color(|p| p.accent)
                    } else {
                        AdaptiveColor::TRANSPARENT
                    }
                }
            }
        };

        let hover_bg = move || {
            let is_selected = is_active_choice.get();
            match variant {
                ButtonVariant::Primary => adaptive_color(|p| p.primary_hover),
                ButtonVariant::Danger => adaptive_color(|p| p.danger_hover),
                ButtonVariant::Link => AdaptiveColor::TRANSPARENT,
                ButtonVariant::LightActiveTint => {
                    if is_selected {
                        adaptive_color(|p| {
                            if p.is_dark {
                                p.primary_hover
                            } else {
                                p.selected_tint_hover_bg()
                            }
                        })
                    } else {
                        adaptive_color(Palette::light_choice_hover_bg)
                    }
                }
                ButtonVariant::Secondary => {
                    if is_selected {
                        adaptive_color(|p| {
                            if p.is_dark {
                                p.primary_hover
                            } else {
                                p.selected_tint_hover_bg()
                            }
                        })
                    } else {
                        adaptive_color(|p| p.secondary_hover)
                    }
                }
                ButtonVariant::Ghost => adaptive_color(|p| p.button_hover),
            }
        };

        let active_bg = move || {
            let is_selected = is_active_choice.get();
            match variant {
                ButtonVariant::Primary => adaptive_color(|p| p.primary_active),
                ButtonVariant::Danger => adaptive_color(|p| p.danger_active),
                ButtonVariant::Link => AdaptiveColor::TRANSPARENT,
                ButtonVariant::LightActiveTint => {
                    if is_selected {
                        adaptive_color(|p| {
                            if p.is_dark {
                                p.primary_active
                            } else {
                                p.selected_tint_active_bg()
                            }
                        })
                    } else {
                        adaptive_color(Palette::selected_tint_bg)
                    }
                }
                ButtonVariant::Secondary => {
                    if is_selected {
                        adaptive_color(|p| {
                            if p.is_dark {
                                p.primary_active
                            } else {
                                p.selected_tint_active_bg()
                            }
                        })
                    } else {
                        adaptive_color(|p| p.secondary_active)
                    }
                }
                ButtonVariant::Ghost => adaptive_color(|p| p.button_active),
            }
        };

        let fg_root = fg_color.clone();

        let mut el = button()
            .disabled(self.disabled)
            .selected(self.selected)
            .busy(self.busy)
            .expanded(self.expanded)
            .has_popup(self.has_popup)
            .accessibility_label(self.accessibility_label)
            .accessibility_state(move || AccessibilityState {
                pressed: toggled_memo
                    .get()
                    .map(|on| if on { Checked::True } else { Checked::False }),
                ..AccessibilityState::default()
            })
            .flex_row()
            .items_center()
            .when(self.justify_between, |b| b.justify_between())
            .when(self.justify_start && !self.justify_between, |b| {
                b.justify_start()
            })
            .when(!self.justify_start && !self.justify_between, |b| {
                b.justify_center()
            })
            .when(self.full_width, |b| b.w_full())
            .h(height)
            .when(icon_only, |b| b.w(height))
            .when(!icon_only && variant != ButtonVariant::Link, |b| {
                b.px(pad_x)
            })
            .when(!icon_only && variant == ButtonVariant::Link, |b| {
                b.px(rems(0.125))
            })
            .gap(gap_len)
            .rounded(px(RADIUS_MD_PT))
            .select_none()
            .cursor_pointer()
            .bg(bg_color)
            .text_color(move || fg_root())
            .transition_colors()
            .duration(120.0)
            .when(
                matches!(
                    variant,
                    ButtonVariant::Secondary | ButtonVariant::LightActiveTint
                ),
                |b| {
                    b.border(move || if dark() { px(0.0) } else { px(1.0) })
                        .border_color(move || {
                            if is_active_choice.get() {
                                adaptive_color(|p| p.group_box.blend(p.primary.opacity(0.35)))
                            } else {
                                adaptive_color(|p| p.border)
                            }
                        })
                },
            )
            .hover(move |s| {
                if variant == ButtonVariant::Link {
                    s.underline()
                } else {
                    s.bg(hover_bg)
                }
            })
            .active(move |s| {
                if variant == ButtonVariant::Link {
                    s.opacity(0.8)
                } else {
                    s.bg(active_bg)
                }
            })
            .focus_visible(|s| {
                s.ring(px(2.0))
                    .ring_color(adaptive_color(|p| p.ring))
                    .ring_offset(px(1.0))
                    .ring_offset_color(adaptive_color(|p| p.background))
            })
            .disabled_style(|s| s.opacity(0.5));

        if let Some(role) = self.role {
            el = el.role(Some(role));
        }
        if let Some(handle) = &self.element_ref {
            el = el.element_ref(handle);
        }
        if let Some(id) = self.test_id {
            el = el.test_id(&id);
        }
        if let Some(tip) = self.tooltip_text {
            el = el.tooltip(styled_tooltip(tip));
        }
        if let Some(on_press) = self.on_press {
            el = el.on_press(move || on_press());
        }

        if let Some(leading) = self.leading_icon {
            let fg_icon = fg_color.clone();
            let mut ic = icon(leading)
                .size(icon_len)
                .color(move || fg_icon())
                .spin(self.icon_spin);
            if (self.icon_scale - 1.0).abs() > f32::EPSILON {
                ic = ic.scale(self.icon_scale);
            }
            el = el.child(ic);
        }
        if let Some(label_prop) = self.label {
            let fg_lbl = fg_color.clone();
            el = el.child(
                text(move || label_prop.get())
                    .min_w(px(0.0))
                    .max_w_full()
                    .text_size(font_len)
                    .line_height(CONTROL_LINE_HEIGHT)
                    .text_color(move || fg_lbl())
                    .truncate(),
            );
        }
        for child in self.children {
            el = el.child(child);
        }
        if let Some(trailing) = self.trailing_icon {
            let fg_trail = fg_color;
            el = el.child(icon(trailing).size(icon_len).color(move || fg_trail()));
        }
        if let Some(custom) = self.custom_style {
            el = custom(el);
        }

        el.into_element()
    }
}
