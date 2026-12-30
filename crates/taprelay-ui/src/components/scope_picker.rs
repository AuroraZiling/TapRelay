use std::{collections::BTreeSet, rc::Rc};

use nsh_base::{MenuEvent, MenuPresentation, OpenChangeReason, button, menu, menu_item};
use nsh_core::prelude::*;

use crate::{
    components::IntoCollectionProp,
    icons::{IconName, chevron_down, icon},
    theme::{Palette, RADIUS_LG_PT, RADIUS_MD_PT, RADIUS_SM_PT, adaptive_color},
    typography::{CONTROL_LINE_HEIGHT, CONTROL_SMALL},
};

pub const ALL_APPS_SCOPE_ID: &str = "";

pub fn normalize_scope_selection(raw: &BTreeSet<String>) -> BTreeSet<String> {
    let named: BTreeSet<String> = raw.iter().filter(|id| !id.is_empty()).cloned().collect();
    if named.is_empty() {
        BTreeSet::from([ALL_APPS_SCOPE_ID.to_string()])
    } else {
        named
    }
}

pub fn toggle_scope_selection(current: &BTreeSet<String>, toggled_id: &str) -> BTreeSet<String> {
    if toggled_id.is_empty() {
        return BTreeSet::from([ALL_APPS_SCOPE_ID.to_string()]);
    }

    let mut next: BTreeSet<String> = current
        .iter()
        .filter(|id| !id.is_empty())
        .cloned()
        .collect();

    if !next.remove(toggled_id) {
        next.insert(toggled_id.to_string());
    }

    if next.is_empty() {
        next.insert(ALL_APPS_SCOPE_ID.to_string());
    }

    next
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeOption {
    pub id: SharedString,
    pub label: SharedString,
}

impl ScopeOption {
    pub fn all_apps(label: impl Into<SharedString>) -> Self {
        Self {
            id: ALL_APPS_SCOPE_ID.into(),
            label: label.into(),
        }
    }

    pub fn group(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

type OverflowFormatter = Rc<dyn Fn(usize) -> SharedString>;
type ScopeChangeHandler = Rc<dyn Fn(&BTreeSet<String>)>;

pub struct ScopePicker {
    options: Reactive<Vec<ScopeOption>>,
    selected: Reactive<BTreeSet<String>>,
    visible_limit: usize,
    overflow_formatter: OverflowFormatter,
    accessibility_label: Option<Reactive<SharedString>>,
    disabled: Reactive<bool>,
    quiet: Reactive<bool>,
    width: Option<Length>,
    popup_min_width: Length,
    test_id: Option<SharedString>,
    trigger_test_id: Option<SharedString>,
    on_change: Option<ScopeChangeHandler>,
}

impl ScopePicker {
    pub fn new(
        options: impl IntoCollectionProp<Vec<ScopeOption>>,
        selected: impl IntoCollectionProp<BTreeSet<String>>,
    ) -> Self {
        Self {
            options: options.into_collection_reactive(),
            selected: selected.into_collection_reactive(),
            visible_limit: 1,
            overflow_formatter: Rc::new(|count| format!("+{count}").into()),
            accessibility_label: None,
            disabled: Reactive::Static(false),
            quiet: Reactive::Static(false),
            width: None,
            popup_min_width: rems(14.0).into(),
            test_id: None,
            trigger_test_id: None,
            on_change: None,
        }
    }

    pub fn visible_limit(mut self, limit: usize) -> Self {
        self.visible_limit = limit.max(1);
        self
    }

    pub fn overflow_formatter(
        mut self,
        formatter: impl Fn(usize) -> SharedString + 'static,
    ) -> Self {
        self.overflow_formatter = Rc::new(formatter);
        self
    }

    pub fn accessibility_label(mut self, label: impl IntoReactive<SharedString>) -> Self {
        self.accessibility_label = Some(label.into_reactive());
        self
    }

    pub fn disabled(mut self, disabled: impl IntoReactive<bool>) -> Self {
        self.disabled = disabled.into_reactive();
        self
    }

    pub fn quiet(mut self, quiet: impl IntoReactive<bool>) -> Self {
        self.quiet = quiet.into_reactive();
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    pub fn popup_min_width(mut self, width: impl Into<Length>) -> Self {
        self.popup_min_width = width.into();
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }

    pub fn trigger_test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.trigger_test_id = Some(id.into());
        self
    }

    pub fn on_change(mut self, handler: impl Fn(&BTreeSet<String>) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl IntoElement for ScopePicker {
    fn into_element(self) -> AnyElement {
        let options_memo = computed(move || self.options.get());
        let selected = self.selected;
        let disabled_memo = computed(move || self.disabled.get());
        let quiet_memo = computed(move || self.quiet.get());
        let normalized = computed(move || normalize_scope_selection(&selected.get()));
        let is_all_apps = computed(move || normalized.with(|n| n.contains(ALL_APPS_SCOPE_ID)));
        let visible_limit = self.visible_limit;
        let overflow_formatter = self.overflow_formatter;
        let on_change = self.on_change;
        let a11y_memo = self
            .accessibility_label
            .map(|lbl| computed(move || lbl.get()));

        let selected_labels = computed(move || {
            let active = normalized.get();
            let opts = options_memo.get();
            let mut chosen: Vec<SharedString> = opts
                .iter()
                .filter(|opt| active.contains(opt.id.as_ref()))
                .map(|opt| opt.label.clone())
                .collect();
            if chosen.is_empty()
                && let Some(first) = opts.first()
            {
                chosen.push(first.label.clone());
            }
            chosen
        });

        let trigger_summary = computed(move || selected_labels.with(|labels| labels.join(", ")));

        let is_auto = self.width == Some(Length::Auto);
        let trigger_ref = element_ref();
        let trigger_btn = button()
            .element_ref(&trigger_ref)
            .disabled(disabled_memo)
            .accessibility_label(move || {
                let summary = trigger_summary.get();
                Some(match a11y_memo {
                    Some(lbl) => SharedString::from(format!("{}: {summary}", lbl.get())),
                    None => SharedString::from(summary),
                })
            })
            .flex_row()
            .items_center()
            .justify_between()
            .h(rems(1.75))
            .px(rems(0.5))
            .gap(rems(0.25))
            .max_w_full()
            .rounded(px(RADIUS_MD_PT))
            .bg(AdaptiveColor::TRANSPARENT)
            .select_none()
            .opacity(move || if quiet_memo.get() { 0.55_f32 } else { 1.0_f32 })
            .transition_colors()
            .duration(120.0)
            .hover(|s| s.bg(adaptive_color(Palette::row_hover_bg)).opacity(1.0))
            .active(|s| s.bg(adaptive_color(Palette::row_active_bg)).opacity(1.0));
        let mut trigger_btn = Styled::expanded(trigger_btn, |s| {
            s.bg(adaptive_color(|p| p.secondary)).opacity(1.0)
        })
        .focus_visible(|s| s.ring(px(2.0)).ring_color(adaptive_color(|p| p.ring)))
        .disabled_style(|s| s.opacity(0.5));

        if let Some(tid) = self.trigger_test_id {
            trigger_btn = trigger_btn.test_id(&tid);
        }
        if let Some(w) = self.width {
            trigger_btn = trigger_btn.w(w);
        } else {
            trigger_btn = trigger_btn.w_full();
        }

        trigger_btn = trigger_btn
            .child(dynamic(move || {
                let labels = selected_labels.get();
                let visible = labels.len().min(visible_limit);
                let overflow = labels.len() - visible;
                let text_color = move || {
                    if !is_all_apps.get() && !quiet_memo.get() {
                        adaptive_color(|p| p.foreground)
                    } else {
                        adaptive_color(|p| p.muted_foreground)
                    }
                };
                view()
                    .when(!is_auto, |v| v.flex_1())
                    .min_w(px(0.0))
                    .flex_row()
                    .items_center()
                    .gap(rems(0.375))
                    .child(
                        text(labels[..visible].join(" / "))
                            .when(!is_auto, |t| t.flex_1())
                            .min_w(px(0.0))
                            .text_size(CONTROL_SMALL)
                            .line_height(CONTROL_LINE_HEIGHT)
                            .text_color(text_color)
                            .truncate(),
                    )
                    .when(overflow > 0, |row| {
                        row.child(
                            text(overflow_formatter(overflow))
                                .flex_shrink_0()
                                .text_size(CONTROL_SMALL)
                                .line_height(CONTROL_LINE_HEIGHT)
                                .text_color(adaptive_color(|p| p.muted_foreground)),
                        )
                    })
            }))
            .child(
                chevron_down()
                    .xsmall()
                    .color(adaptive_color(|p| p.muted_foreground)),
            );

        let popup_min_w = self.popup_min_width;
        let group_ref = element_ref();
        let waiting_for_trigger = signal(false);
        let selected_item = stored(None::<ElementRef>);
        effect(move || {
            if disabled_memo.get() {
                return;
            }
            if waiting_for_trigger.get_untracked() {
                waiting_for_trigger.set(false);
                trigger_ref.focus();
            } else if let Some(item) = selected_item.replace(None) {
                item.focus();
            }
        });
        let pop = menu()
            .presentation(MenuPresentation::Popover)
            .placement(Placement::Bottom)
            .align(Align::End)
            .offset(px(4.0))
            .on_open_change(move |ev: &MenuEvent| {
                let MenuEvent::OpenChange(false, reason) = ev else {
                    return;
                };
                selected_item.replace(None);
                if *reason != OpenChangeReason::Cancel {
                    return;
                }
                if disabled_memo.get_untracked() {
                    // Hold the tab stop here until the trigger is enabled, unless focus moves on.
                    waiting_for_trigger.set(true);
                    group_ref.focus();
                } else {
                    trigger_ref.focus();
                }
            })
            .popup_style(move |s| {
                s.min_w(popup_min_w)
                    .max_h(rems(16.0))
                    .p(rems(0.25))
                    .rounded(px(RADIUS_LG_PT))
                    .bg(adaptive_color(|p| p.popover))
                    .border_1()
                    .border_color(adaptive_color(|p| p.border))
                    .shadow_lg()
            })
            .trigger(trigger_btn)
            .child(each(
                move || options_memo.get(),
                |opt| opt.id.clone(),
                move |opt_sig, _| {
                    let opt = opt_sig.get_untracked();
                    let opt_id = opt.id.clone();
                    let opt_id_check = opt.id.clone();
                    let is_checked =
                        computed(move || normalized.with(|n| n.contains(opt_id_check.as_ref())));
                    let label_memo = computed(move || opt_sig.with(|o| o.label.clone()));
                    let on_change = on_change.clone();
                    let item_fg = adaptive_color(|p| p.popover_foreground);
                    let item_ref = element_ref();
                    menu_item()
                        .element_ref(&item_ref)
                        .close_on_select(false)
                        .checked(move || Some(is_checked.get()))
                        .disabled(disabled_memo)
                        .accessibility_label(move || Some(label_memo.get()))
                        .indicator_style(|s| s.size(rems(0.875)).items_center().justify_center())
                        .indicator(when(is_checked, move || {
                            icon(IconName::Check)
                                .small()
                                .color(adaptive_color(|p| p.primary))
                        }))
                        .w_full()
                        .flex_row()
                        .items_center()
                        .gap(rems(0.5))
                        .px(rems(0.5))
                        .py(rems(0.375))
                        .rounded(px(RADIUS_SM_PT))
                        .select_none()
                        .bg(move || {
                            if is_checked.get() {
                                adaptive_color(|p| p.accent.opacity(0.45))
                            } else {
                                AdaptiveColor::TRANSPARENT
                            }
                        })
                        .hover(|s| s.bg(adaptive_color(|p| p.accent)))
                        .focus(|s| s.bg(adaptive_color(|p| p.accent)))
                        .focus_visible(|s| s.ring(px(2.0)).ring_color(adaptive_color(|p| p.ring)))
                        .disabled_style(|s| s.opacity(0.5))
                        .on_select(move || {
                            if disabled_memo.get_untracked() {
                                return;
                            }
                            item_ref.focus();
                            let current = normalized.get_untracked();
                            let next = toggle_scope_selection(&current, opt_id.as_ref());
                            if next == current {
                                return;
                            }
                            if let Some(cb) = &on_change {
                                selected_item.replace(Some(item_ref));
                                cb(&next);
                            }
                        })
                        .child(
                            text(move || label_memo.get())
                                .flex_1()
                                .text_size(CONTROL_SMALL)
                                .line_height(CONTROL_LINE_HEIGHT)
                                .text_color(item_fg)
                                .truncate(),
                        )
                },
            ));

        let mut group = view()
            .element_ref(&group_ref)
            .focusable(waiting_for_trigger)
            .on_blur(move || waiting_for_trigger.set(false))
            .rounded(px(RADIUS_MD_PT))
            .focus_visible(|s| s.ring(px(2.0)).ring_color(adaptive_color(|p| p.ring)))
            .role(AccessibilityRole::Group)
            .optional_label(move || a11y_memo.map(|l| l.get()))
            .child(pop);

        if let Some(w) = self.width {
            group = group.w(w).max_w_full();
        } else {
            group = group.w_full();
        }
        if let Some(id) = self.test_id {
            group = group.test_id(&id);
        }

        group.into_element()
    }
}
