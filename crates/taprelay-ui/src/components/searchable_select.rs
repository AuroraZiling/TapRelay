use std::rc::Rc;

use nsh_base::{MenuPresentation, SelectEntry, SelectGroup, SelectItem, SelectValue, select};
use nsh_core::prelude::*;

use crate::{
    components::IntoCollectionProp,
    icons::{IconName, chevron_down, icon},
    theme::{RADIUS_LG_PT, RADIUS_MD_PT, RADIUS_SM_PT, adaptive_color},
    typography::{CONTROL_LINE_HEIGHT, CONTROL_SMALL, DESCRIPTION_COMPACT, DESCRIPTION_SMALL},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchableOption {
    pub value: SharedString,
    pub label: SharedString,
    pub category: SharedString,
    pub leading_icon: Option<IconName>,
}

impl SearchableOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            category: SharedString::default(),
            leading_icon: None,
        }
    }

    pub fn category(mut self, category: impl Into<SharedString>) -> Self {
        self.category = category.into();
        self
    }

    pub fn icon(mut self, name: IconName) -> Self {
        self.leading_icon = Some(name);
        self
    }
}

pub fn matches_search_query(option: &SearchableOption, query: &str) -> bool {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return true;
    }
    let needle = trimmed.to_lowercase();
    option.label.to_lowercase().contains(&needle)
        || option.category.to_lowercase().contains(&needle)
        || (!option.category.is_empty()
            && format!("{} {}", option.category, option.label)
                .to_lowercase()
                .contains(&needle))
}

pub fn filter_searchable_options<'a>(
    options: &'a [SearchableOption],
    query: &str,
) -> Vec<&'a SearchableOption> {
    options
        .iter()
        .filter(|opt| matches_search_query(opt, query))
        .collect()
}

type SelectChangeHandler = Rc<dyn Fn(&SharedString)>;

pub struct SearchableSelect {
    options: Reactive<Vec<SearchableOption>>,
    selected: Reactive<Option<SharedString>>,
    placeholder: Reactive<SharedString>,
    action_label: Option<Reactive<SharedString>>,
    search_placeholder: Reactive<SharedString>,
    empty_message: Reactive<SharedString>,
    accessibility_label: Option<Reactive<SharedString>>,
    search_accessibility_label: Option<Reactive<SharedString>>,
    search_test_id: Option<SharedString>,
    disabled: Reactive<bool>,
    show_groups: bool,
    menu_width: Length,
    width: Option<Length>,
    test_id: Option<SharedString>,
    on_change: Option<SelectChangeHandler>,
}

impl SearchableSelect {
    pub fn new(
        options: impl IntoCollectionProp<Vec<SearchableOption>>,
        selected: impl IntoReactive<Option<SharedString>>,
    ) -> Self {
        Self {
            options: options.into_collection_reactive(),
            selected: selected.into_reactive(),
            placeholder: Reactive::Static(SharedString::default()),
            action_label: None,
            search_placeholder: Reactive::Static(SharedString::default()),
            empty_message: Reactive::Static(SharedString::from("No matches")),
            accessibility_label: None,
            search_accessibility_label: None,
            search_test_id: None,
            disabled: Reactive::Static(false),
            show_groups: true,
            menu_width: rems(20.0).into(),
            width: None,
            test_id: None,
            on_change: None,
        }
    }

    pub fn placeholder(mut self, placeholder: impl IntoReactive<SharedString>) -> Self {
        self.placeholder = placeholder.into_reactive();
        self
    }

    pub fn action_label(mut self, label: impl IntoReactive<SharedString>) -> Self {
        self.action_label = Some(label.into_reactive());
        self
    }

    pub fn search_placeholder(mut self, placeholder: impl IntoReactive<SharedString>) -> Self {
        self.search_placeholder = placeholder.into_reactive();
        self
    }

    pub fn empty_message(mut self, message: impl IntoReactive<SharedString>) -> Self {
        self.empty_message = message.into_reactive();
        self
    }

    pub fn accessibility_label(mut self, label: impl IntoReactive<SharedString>) -> Self {
        self.accessibility_label = Some(label.into_reactive());
        self
    }

    pub fn search_accessibility_label(mut self, label: impl IntoReactive<SharedString>) -> Self {
        self.search_accessibility_label = Some(label.into_reactive());
        self
    }

    pub fn search_test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.search_test_id = Some(id.into());
        self
    }

    pub fn disabled(mut self, disabled: impl IntoReactive<bool>) -> Self {
        self.disabled = disabled.into_reactive();
        self
    }

    pub fn show_groups(mut self, show: bool) -> Self {
        self.show_groups = show;
        self
    }

    pub fn menu_width(mut self, width: impl Into<Length>) -> Self {
        self.menu_width = width.into();
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }

    pub fn on_change(mut self, handler: impl Fn(&SharedString) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    fn action_trigger(label: Memo<SharedString>) -> View {
        view()
            .h(rems(2.0))
            .px(rems(0.625))
            .gap(rems(0.375))
            .flex_row()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS_MD_PT))
            .bg(AdaptiveColor::TRANSPARENT)
            .cursor_pointer()
            .select_none()
            .transition_colors()
            .duration(|| if reduce_motion() { 0.0_f32 } else { 120.0 })
            .hover(|s| s.bg(adaptive_color(|p| p.button_hover)))
            .active(|s| s.bg(adaptive_color(|p| p.button_active)))
            .expanded(|s| s.bg(adaptive_color(|p| p.button_hover)))
            .focus_visible(|s| {
                s.ring(px(2.0))
                    .ring_color(adaptive_color(|p| p.ring))
                    .ring_offset(px(1.0))
                    .ring_offset_color(adaptive_color(|p| p.background))
            })
            .disabled_style(|s| s.opacity(0.5))
            .child(
                icon(IconName::Keyboard)
                    .small()
                    .color(adaptive_color(|p| p.muted_foreground)),
            )
            .child(
                text(label)
                    .min_w(px(0.0))
                    .text_size(CONTROL_SMALL)
                    .line_height(CONTROL_LINE_HEIGHT)
                    .text_color(adaptive_color(|p| p.foreground))
                    .truncate(),
            )
            .child(
                chevron_down()
                    .xsmall()
                    .color(adaptive_color(|p| p.muted_foreground)),
            )
    }

    fn selection_trigger(
        options_memo: Memo<Vec<SearchableOption>>,
        selected_memo: Memo<Option<SharedString>>,
        placeholder_memo: Memo<SharedString>,
    ) -> View {
        let selected_option = computed(move || {
            let current = selected_memo.get()?;
            options_memo
                .get()
                .into_iter()
                .find(|opt| opt.value == current)
        });

        view()
            .w_full()
            .h(rems(1.875))
            .px(rems(0.625))
            .gap(rems(0.5))
            .flex_row()
            .items_center()
            .justify_between()
            .rounded(px(RADIUS_MD_PT))
            .bg(adaptive_color(|p| p.group_box))
            .border_1()
            .border_color(adaptive_color(|p| p.border))
            .cursor_pointer()
            .select_none()
            .transition_colors()
            .duration(120.0)
            .hover(|s| s.bg(adaptive_color(|p| p.secondary_hover)))
            .focus_visible(|s| s.ring(px(2.0)).ring_color(adaptive_color(|p| p.ring)))
            .child(
                view()
                    .flex_1()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.375))
                    .overflow_hidden()
                    .child(dynamic(move || match selected_option.get() {
                        Some(opt) => {
                            let mut row = view()
                                .flex_1()
                                .flex_row()
                                .items_center()
                                .gap(rems(0.375))
                                .overflow_hidden();
                            if let Some(ic) = opt.leading_icon {
                                row = row.child(
                                    icon(ic)
                                        .small()
                                        .color(adaptive_color(|p| p.muted_foreground)),
                                );
                            }
                            row.child(
                                text(opt.label)
                                    .flex_1()
                                    .text_size(CONTROL_SMALL)
                                    .line_height(CONTROL_LINE_HEIGHT)
                                    .text_color(adaptive_color(|p| p.foreground))
                                    .truncate(),
                            )
                            .into_element()
                        }
                        None => text(move || placeholder_memo.get())
                            .flex_1()
                            .text_size(CONTROL_SMALL)
                            .line_height(CONTROL_LINE_HEIGHT)
                            .text_color(adaptive_color(|p| p.muted_foreground))
                            .truncate()
                            .into_element(),
                    })),
            )
            .child(
                chevron_down()
                    .xsmall()
                    .color(adaptive_color(|p| p.muted_foreground)),
            )
    }
}

impl IntoElement for SearchableSelect {
    fn into_element(self) -> AnyElement {
        let options_memo = computed(move || self.options.get());
        let selected_memo = computed(move || self.selected.get());
        let placeholder_memo = computed(move || self.placeholder.get());
        let action_label = self.action_label.map(|label| computed(move || label.get()));
        let search_placeholder = self.search_placeholder;
        let empty_message = self.empty_message;
        let show_groups = self.show_groups;
        let menu_width = self.menu_width;
        let a11y_memo = self
            .accessibility_label
            .map(|lbl| computed(move || lbl.get()))
            .or(action_label);
        let search_a11y_memo = self
            .search_accessibility_label
            .map(|lbl| computed(move || lbl.get()))
            .or(a11y_memo);
        let on_change = self.on_change;

        let items = computed(move || {
            options_memo
                .get()
                .into_iter()
                .map(|opt| {
                    let combined = (!opt.category.is_empty())
                        .then(|| SharedString::from(format!("{} {}", opt.category, opt.label)));
                    let mut item = SelectItem::new(opt.value, opt.label);
                    if !opt.category.is_empty() {
                        let mut keywords = vec![opt.category.clone()];
                        if let Some(full) = combined {
                            keywords.push(full);
                        }
                        item = item.keywords(keywords);
                        if show_groups {
                            item = item.group(opt.category);
                        }
                    }
                    item
                })
                .collect::<Vec<_>>()
        });

        let trigger = match action_label {
            Some(label) => Self::action_trigger(label),
            None => Self::selection_trigger(options_memo, selected_memo, placeholder_memo),
        };

        let empty_view = view()
            .w_full()
            .py(rems(1.25))
            .px(rems(0.75))
            .items_center()
            .justify_center()
            .child(
                text(move || empty_message.get())
                    .text_size(DESCRIPTION_SMALL)
                    .text_color(adaptive_color(|p| p.muted_foreground)),
            );

        let mut sel = select()
            .presentation(MenuPresentation::Popover)
            .cover(Some(false))
            .offset(px(4.0))
            .items(move || items.get())
            .value(move || SelectValue::Controlled(selected_memo.get()))
            .searchable(true)
            .disabled(self.disabled)
            .placeholder(move || Some(placeholder_memo.get()))
            .search_placeholder(move || Some(search_placeholder.get()))
            .search_accessibility_label(move || search_a11y_memo.map(|l| l.get()))
            .accessibility_label(move || a11y_memo.map(|l| l.get()))
            .popup_style(move |s| {
                s.w(menu_width)
                    .max_h(rems(18.0))
                    .p(rems(0.375))
                    .gap(rems(0.25))
                    .rounded(px(RADIUS_LG_PT))
                    .bg(adaptive_color(|p| p.popover))
                    .border_1()
                    .border_color(adaptive_color(|p| p.border))
                    .shadow_lg()
            })
            .search_class("px-2.5 py-1.5 rounded-md border text-sm")
            .list_style(|s| s.max_h(rems(14.5)).gap(px(2.0)))
            .item_class("px-2 py-1.5 rounded-sm focus:opacity-95")
            .trigger(trigger)
            .empty(empty_view)
            .render_group(|g: &SelectGroup| {
                view()
                    .w_full()
                    .px(rems(0.5))
                    .pt(rems(0.375))
                    .pb(rems(0.125))
                    .child(
                        text(g.title.clone())
                            .text_size(DESCRIPTION_COMPACT)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(adaptive_color(|p| p.muted_foreground)),
                    )
            })
            .render_item(move |entry: &SelectEntry| {
                let icon_name = options_memo
                    .get_untracked()
                    .into_iter()
                    .find(|o| o.value == entry.value)
                    .and_then(|o| o.leading_icon);
                let is_chosen = {
                    let val = entry.value.clone();
                    computed(move || selected_memo.get().as_ref() == Some(&val))
                };
                let mut row = view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.5))
                    .px(rems(0.5))
                    .py(rems(0.375))
                    .rounded(px(RADIUS_SM_PT))
                    .hover(|s| s.bg(adaptive_color(|p| p.accent)));

                if let Some(ic) = icon_name {
                    row = row.child(
                        icon(ic)
                            .small()
                            .color(adaptive_color(|p| p.muted_foreground)),
                    );
                }
                row = row
                    .child(
                        text(entry.title.clone())
                            .flex_1()
                            .text_size(CONTROL_SMALL)
                            .line_height(CONTROL_LINE_HEIGHT)
                            .text_color(adaptive_color(|p| p.popover_foreground))
                            .truncate(),
                    )
                    .child(
                        view()
                            .size(rems(0.875))
                            .items_center()
                            .justify_center()
                            .child(when(is_chosen, || {
                                icon(IconName::Check)
                                    .small()
                                    .color(adaptive_color(|p| p.primary))
                            })),
                    );
                row
            })
            .on_change(move |next: &Option<SharedString>| {
                if let (Some(chosen), Some(cb)) = (next, &on_change) {
                    cb(chosen);
                }
            });

        if let Some(search_id) = self.search_test_id {
            sel = sel.search_test_id(Some(search_id));
        }

        let mut wrapper = view()
            .role(AccessibilityRole::Group)
            .optional_label(move || a11y_memo.map(|l| l.get()))
            .child(sel);

        if let Some(w) = self.width {
            wrapper = wrapper.w(w);
        } else if action_label.is_some() {
            wrapper = wrapper.self_center().max_w_full();
        } else {
            wrapper = wrapper.w_full();
        }
        if let Some(id) = self.test_id {
            wrapper = wrapper.test_id(&id);
        }

        wrapper.into_element()
    }
}
