use std::rc::Rc;

use nsh_base::{toggle, toggle_group};
use nsh_core::{geometry::Axis, prelude::*};

use crate::{
    components::{
        IntoSelectionProp,
        button::{ButtonSize, TooltipGroup},
    },
    icons::{IconName, icon},
    theme::{Palette, RADIUS_LG_PT, RADIUS_MD_PT, adaptive_color},
    typography::{CONTROL, CONTROL_LINE_HEIGHT, CONTROL_SMALL, DESCRIPTION_COMPACT},
};

#[derive(Clone)]
pub struct SegmentOption<V> {
    pub value: V,
    pub label: Reactive<SharedString>,
    pub leading_icon: Option<IconName>,
    pub accessibility_label: Option<Reactive<SharedString>>,
    pub test_id: Option<SharedString>,
}

impl<V> SegmentOption<V> {
    pub fn new(value: V, label: impl IntoReactive<SharedString>) -> Self {
        Self {
            value,
            label: label.into_reactive(),
            leading_icon: None,
            accessibility_label: None,
            test_id: None,
        }
    }

    pub fn icon(mut self, name: IconName) -> Self {
        self.leading_icon = Some(name);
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

type SegmentChangeHandler<V> = Rc<dyn Fn(&V)>;

pub struct SegmentedControl<V: Clone + PartialEq + 'static> {
    options: Vec<SegmentOption<V>>,
    selected: Reactive<V>,
    disabled: Reactive<bool>,
    size: ButtonSize,
    icons_only: bool,
    accessibility_label: Option<Reactive<SharedString>>,
    test_id: Option<SharedString>,
    on_change: Option<SegmentChangeHandler<V>>,
}

impl<V: Clone + PartialEq + 'static> SegmentedControl<V> {
    pub fn new(
        selected: impl IntoSelectionProp<V>,
        options: impl IntoIterator<Item = SegmentOption<V>>,
    ) -> Self {
        Self {
            options: options.into_iter().collect(),
            selected: selected.into_selection_reactive(),
            disabled: Reactive::Static(false),
            size: ButtonSize::Small,
            icons_only: false,
            accessibility_label: None,
            test_id: None,
            on_change: None,
        }
    }

    pub fn with_static(selected: V, options: impl IntoIterator<Item = SegmentOption<V>>) -> Self {
        Self::new(Reactive::Static(selected), options)
    }

    pub fn disabled(mut self, disabled: impl IntoReactive<bool>) -> Self {
        self.disabled = disabled.into_reactive();
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn icons_only(mut self) -> Self {
        self.icons_only = true;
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

    pub fn on_change(mut self, handler: impl Fn(&V) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl<V: Clone + PartialEq + 'static> IntoElement for SegmentedControl<V> {
    fn into_element(self) -> AnyElement {
        let (seg_height, pad_x, icon_len, font_len) = match self.size {
            ButtonSize::XSmall => (rems(1.375), rems(0.5), rems(0.8125), DESCRIPTION_COMPACT),
            ButtonSize::Small => (rems(1.625), rems(0.625), rems(0.875), CONTROL_SMALL),
            ButtonSize::Medium => (rems(1.875), rems(0.75), rems(1.0), CONTROL),
        };

        let selected = self.selected;
        let on_change = self.on_change;
        let icons_only = self.icons_only;
        let icon_width = 2.375;

        let mut group = toggle_group()
            .axis(Some(Axis::Horizontal))
            .disabled(self.disabled)
            .flex_row()
            .items_center()
            .p(px(2.0))
            .bg(adaptive_color(Palette::segmented_track_bg))
            .border_1()
            .border_color(adaptive_color(Palette::card_border));

        if icons_only {
            let values: Vec<_> = self.options.iter().map(|o| o.value.clone()).collect();
            let current = selected.clone();
            let selection = view()
                .absolute()
                .left(px(2.0))
                .top(px(2.0))
                .w(rems(icon_width))
                .h(seg_height)
                .rounded_full()
                .bg(adaptive_color(Palette::segmented_thumb_bg))
                .border_1()
                .border_color(adaptive_color(Palette::segmented_thumb_border))
                .shadow_xs()
                .pointer_events(PointerEvents::None)
                .translate_x(move || {
                    let value = current.get();
                    let index = values.iter().position(|v| *v == value).unwrap_or_default();
                    rems(index as f32 * icon_width)
                })
                .transition_transform()
                .ease_in_out()
                .duration(|| if reduce_motion() { 0.0 } else { 150.0_f32 });
            group = group.rounded_full().child(selection);
        } else {
            group = group.gap(px(2.0)).rounded(px(RADIUS_LG_PT));
        }

        if let Some(id) = self.test_id {
            group = group.test_id(&id);
        }

        let tips = icons_only.then(TooltipGroup::row);
        for option in self.options {
            let value_for_state = option.value.clone();
            let value_for_press = option.value;
            let selected_for_opt = selected.clone();
            let is_pressed = computed(move || selected_for_opt.get() == value_for_state);
            let on_change = on_change.clone();

            let fg_color = move || {
                if !is_pressed.get() {
                    adaptive_color(|p| p.muted_foreground)
                } else {
                    adaptive_color(|p| p.foreground)
                }
            };

            let icon_color = move || {
                if !is_pressed.get() {
                    adaptive_color(|p| p.muted_foreground)
                } else if icons_only {
                    adaptive_color(|p| p.foreground)
                } else {
                    adaptive_color(|p| p.primary)
                }
            };

            let bg_color = move || {
                if is_pressed.get() {
                    adaptive_color(Palette::segmented_thumb_bg)
                } else {
                    AdaptiveColor::TRANSPARENT
                }
            };

            let opt_label = option.label;
            let opt_a11y = option
                .accessibility_label
                .unwrap_or_else(|| opt_label.clone());
            let mut item = toggle()
                .pressed(move || is_pressed.get())
                .accessibility_label(move || Some(opt_a11y.get()))
                .flex_row()
                .items_center()
                .justify_center()
                .h(seg_height)
                .select_none()
                .text_color(fg_color)
                .transition_colors()
                .duration(|| if reduce_motion() { 0.0_f32 } else { 120.0 })
                .focus_visible(|s| s.ring(px(2.0)).ring_color(adaptive_color(|p| p.ring)))
                .disabled_style(|s| s.opacity(0.5))
                .on_change(move |_: &bool| {
                    if !is_pressed.get_untracked()
                        && let Some(cb) = &on_change
                    {
                        cb(&value_for_press);
                    }
                });

            if let Some(id) = option.test_id {
                item = item.test_id(&id);
            }
            if let Some(leading) = option.leading_icon {
                item = item.child(icon(leading).size(icon_len).color(icon_color));
            }
            if let Some(tips) = tips {
                item = item
                    .w(rems(icon_width))
                    .rounded_full()
                    .hover(|s| s.bg(adaptive_color(|p| p.foreground.opacity(0.06))))
                    .active(|s| s.bg(adaptive_color(|p| p.foreground.opacity(0.12))));
                item = tips.attach(item, opt_label);
            } else {
                item = item
                    .px(pad_x)
                    .gap(rems(0.375))
                    .rounded(px(RADIUS_MD_PT))
                    .border_1()
                    .border_color(move || {
                        if is_pressed.get() {
                            adaptive_color(Palette::segmented_thumb_border)
                        } else {
                            AdaptiveColor::TRANSPARENT
                        }
                    })
                    .bg(bg_color)
                    .style_when(is_pressed, |s| s.shadow_xs())
                    .hover(move |s| {
                        s.bg(move || {
                            if is_pressed.get() {
                                bg_color()
                            } else {
                                adaptive_color(|p| p.foreground.opacity(0.06))
                            }
                        })
                        .text_color(adaptive_color(|p| p.foreground))
                    })
                    .child(
                        text(move || opt_label.get())
                            .text_size(font_len)
                            .line_height(CONTROL_LINE_HEIGHT)
                            .font_weight(FontWeight::MEDIUM)
                            .tabular_nums()
                            .text_color(fg_color),
                    );
            }
            group = group.child(item);
        }

        if let Some(group_label) = self.accessibility_label {
            view()
                .role(AccessibilityRole::Group)
                .label(move || group_label.get())
                .child(group)
                .into_element()
        } else {
            group.into_element()
        }
    }
}
