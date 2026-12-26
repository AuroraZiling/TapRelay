use nsh_base::{SwitchElement, switch};
use nsh_core::prelude::*;

use crate::theme::adaptive_color;

pub fn toggle_switch() -> SwitchElement {
    styled_switch(false)
}

pub fn preference_switch() -> SwitchElement {
    styled_switch(true).track_class(
        "hover:ring-1 hover:ring-foreground/20 active:ring-2 active:ring-foreground/25",
    )
}

fn styled_switch(preference: bool) -> SwitchElement {
    let (width, height, inset) = if preference {
        (2.75, 1.5, 4.0)
    } else {
        (2.25, 1.25, 2.0)
    };
    switch()
        .flex_row()
        .items_center()
        .cursor_pointer()
        .rounded_full()
        .select_none()
        .focus_visible(|s| {
            s.ring(px(2.0))
                .ring_color(adaptive_color(|p| p.ring))
                .ring_offset(px(2.0))
                .ring_offset_color(adaptive_color(|p| p.group_box))
        })
        .disabled_style(|s| s.opacity(0.5))
        .track_style(move |s| {
            s.w(rems(width))
                .h(rems(height))
                // Snap the inset, not the thumb diameter, so both edges round alike.
                .p(move || round_to_nearest_pixel(px(inset)))
                .flex_row()
                .items_center()
                .rounded_full()
                .bg(adaptive_color(|p| {
                    if preference && p.is_dark {
                        p.secondary
                    } else {
                        p.switch
                    }
                }))
                .checked(|c| c.bg(adaptive_color(|p| p.primary)))
                .transition_colors()
                .duration(150.0)
        })
        .thumb_style(move |s| {
            s.h_full()
                .aspect_ratio(1.0)
                .flex_shrink_0()
                .rounded_full()
                .bg(adaptive_color(|p| {
                    if preference && p.is_dark {
                        p.foreground.lighten(0.7)
                    } else {
                        p.primary_foreground
                    }
                }))
                .shadow_xs()
                .checked(|c| {
                    c.translate_x(rems(width - height))
                        .bg(adaptive_color(|p| p.primary_foreground))
                })
                .transition_transform()
                .duration(150.0)
        })
}
