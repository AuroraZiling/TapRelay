use nsh_base::{CheckboxElement, checkbox, input};
use nsh_core::prelude::*;

use crate::{
    icons::{IconName, icon},
    theme::{RADIUS_MD_PT, RADIUS_SM_PT, adaptive_color},
    typography::BODY_SMALL,
};

pub fn text_field() -> Input {
    input()
        .w_full()
        .h(rems(2.0))
        .px(rems(0.625))
        .rounded(px(RADIUS_MD_PT))
        .bg(adaptive_color(|p| p.group_box))
        .text_size(BODY_SMALL)
        .text_color(adaptive_color(|p| p.foreground))
        .placeholder_color(move || color(adaptive_color(|p| p.muted_foreground)))
        .caret_color(move || color(adaptive_color(|p| p.primary)))
        .selection_color(move || color(adaptive_color(|p| p.selection)))
        .border_1()
        .border_color(adaptive_color(|p| p.input))
        .hover(|s| s.border_color(adaptive_color(|p| p.muted_foreground)))
        .focus(|s| {
            s.border_color(adaptive_color(|p| p.ring))
                .ring(px(2.0))
                .ring_color(adaptive_color(|p| p.ring.opacity(0.25)))
        })
        .disabled_style(|s| s.opacity(0.5))
}

pub fn checkbox_row(checked: Memo<bool>) -> CheckboxElement {
    let duration = || if reduce_motion() { 0.0_f32 } else { 120.0 };
    checkbox()
        .checked(checked)
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(0.75))
        .px(rems(0.75))
        .py(rems(0.625))
        .select_none()
        .cursor_pointer()
        .bg(move || {
            if checked.get() {
                adaptive_color(|p| p.selected_tint_bg())
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .hover(move |s| {
            s.bg(move || {
                if checked.get() {
                    adaptive_color(|p| p.selected_tint_hover_bg())
                } else {
                    adaptive_color(|p| p.foreground.opacity(0.05))
                }
            })
        })
        .active(|s| s.bg(adaptive_color(|p| p.primary.opacity(0.2))))
        .transition_colors()
        .duration(duration)
        .focus_visible(|s| {
            s.ring(px(2.0))
                .ring_inset()
                .ring_color(adaptive_color(|p| p.ring))
        })
        .disabled_style(|s| s.opacity(0.5))
        .indicator_style(move |s| {
            s.size(rems(1.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded(px(RADIUS_SM_PT))
                .border_1()
                .border_color(adaptive_color(|p| p.muted_foreground.opacity(0.75)))
                .checked(|s| {
                    s.bg(adaptive_color(|p| p.primary))
                        .border_color(adaptive_color(|p| p.primary))
                })
                .transition_colors()
                .duration(duration)
        })
        .indicator(when(checked, || {
            icon(IconName::Check)
                .xsmall()
                .color(adaptive_color(|p| p.primary_foreground))
        }))
}
