use nsh_base::{MenuPresentation, SelectElement, SelectEntry, SelectItem, SelectValue, select};
use nsh_core::prelude::*;

use crate::{
    Card, IconName, RADIUS_LG_PT, RADIUS_MD_PT, RADIUS_XL_PT, adaptive_color, chevron_down, icon,
    typography::{CONTROL, CONTROL_LINE_HEIGHT, CONTROL_SMALL},
};

pub fn preference_card() -> Card {
    Card::new()
        .padding(px(0.0))
        .gap(px(0.0))
        .border_color(adaptive_color(|p| p.preference_border()))
        .with_style(|v| v.rounded(px(RADIUS_XL_PT)))
}

pub fn preference_group(rows: impl IntoIterator<Item = AnyElement>) -> Card {
    let line = adaptive_color(|p| p.preference_border());
    preference_card().children(rows.into_iter().enumerate().map(|(index, row)| {
        view()
            .w_full()
            .min_h(rems(3.0))
            .px(rems(0.875))
            .py(rems(0.5))
            .justify_center()
            .when(index > 0, |v| v.border_t_1().border_color(line))
            .child(row)
    }))
}

pub fn preference_select(
    id: &'static str,
    items: Memo<Vec<SelectItem>>,
    value: Memo<SharedString>,
) -> SelectElement {
    let title = computed(move || {
        let selected = value.get();
        items.with(|items| {
            items
                .iter()
                .find(|item| item.value == selected)
                .map(|item| item.title.clone())
                .unwrap_or_default()
        })
    });
    let trigger = view()
        .test_id(id)
        .min_w(rems(7.5))
        .h(rems(1.75))
        .px(rems(0.625))
        .gap(rems(0.5))
        .flex_row()
        .items_center()
        .justify_between()
        .rounded_full()
        .bg(adaptive_color(|p| p.secondary))
        .select_none()
        .transition_colors()
        .duration(120.0)
        .hover(|s| s.bg(adaptive_color(|p| p.secondary_hover)))
        .active(|s| s.bg(adaptive_color(|p| p.secondary_active)))
        .expanded(|s| s.bg(adaptive_color(|p| p.secondary_hover)))
        .focus_visible(|s| s.ring(px(2.0)).ring_color(adaptive_color(|p| p.ring)))
        .child(
            text(title)
                .text_size(CONTROL)
                .line_height(CONTROL_LINE_HEIGHT)
                .text_color(adaptive_color(|p| p.secondary_foreground)),
        )
        .child(
            chevron_down()
                .xsmall()
                .color(adaptive_color(|p| p.muted_foreground)),
        );

    select()
        .presentation(MenuPresentation::Popover)
        .cover(Some(false))
        .align(Align::End)
        .offset(px(4.0))
        .items(move || items.get())
        .value(move || SelectValue::Controlled(Some(value.get())))
        .trigger(trigger)
        .popup_style(|s| {
            s.p(rems(0.25))
                .rounded(px(RADIUS_LG_PT))
                .bg(adaptive_color(|p| p.popover))
                .border_1()
                .border_color(adaptive_color(|p| p.border))
                .shadow_lg()
        })
        .list_style(|s| s.gap(px(2.0)))
        .item_class("focus:bg-accent hover:bg-accent")
        .item_style(|s| s.rounded(px(RADIUS_MD_PT)))
        .render_item(move |entry: &SelectEntry| {
            let item = entry.value.clone();
            view()
                .test_id(&format!("{id}-{}", entry.index))
                .flex_row()
                .items_center()
                .justify_between()
                .gap(rems(0.625))
                .px(rems(0.5))
                .py(rems(0.375))
                .rounded(px(RADIUS_MD_PT))
                .active(|s| s.bg(adaptive_color(|p| p.secondary_active)))
                .child(
                    text(entry.title.clone())
                        .text_size(CONTROL_SMALL)
                        .line_height(CONTROL_LINE_HEIGHT)
                        .text_color(adaptive_color(|p| p.popover_foreground)),
                )
                .child(
                    view()
                        .size(rems(0.875))
                        .items_center()
                        .justify_center()
                        .child(when(
                            move || value.get() == item,
                            || {
                                icon(IconName::Check)
                                    .small()
                                    .color(adaptive_color(|p| p.primary))
                            },
                        )),
                )
        })
}
