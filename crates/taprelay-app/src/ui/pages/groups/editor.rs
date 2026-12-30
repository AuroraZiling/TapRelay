use std::collections::{HashMap, HashSet};

use nsh_core::{FadingEdge, LiveRegion, prelude::*};
use taprelay_core::foreground_app::executable_identity;
use taprelay_ui::{
    ActionAlert, Button, ButtonSize, IconName, Palette, RADIUS_LG_PT, RADIUS_SM_PT, SegmentOption,
    SegmentedControl, adaptive_color, checkbox_row, empty_state, icon, reactive_tooltip,
    taprelay_scrollbar_theme, text_field,
    typography::{
        BODY_SMALL, CONTROL_LINE_HEIGHT, CONTROL_SMALL, DESCRIPTION, DESCRIPTION_COMPACT,
        DESCRIPTION_SMALL,
    },
};

use crate::ui::context::{UiCommand, UiContext};

pub fn render_group_detail(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let busy = computed(move || ui.with(|u| u.groups.busy));
    let saving = computed(move || ui.with(|u| u.groups.saving));
    let choosing_running = computed(move || ui.with(|u| u.groups.choosing_running));
    let selected_id = computed(move || ui.with(|u| u.groups.selected_id.clone()));
    let selected_count = computed(move || ui.with(|u| u.groups.foreground_apps.len()));
    let has_error = computed(move || ui.with(|u| !u.groups.error.is_empty()));
    let has_form_error = computed(move || ui.with(|u| !u.groups.form_error.is_empty()));
    let draft_name = computed(move || ui.with(|u| u.groups.selected_name.clone()));

    let name_placeholder = computed({
        let ctx = ctx.clone();
        move || ctx.tr("groups.name_example")
    });
    let name_label = computed({
        let ctx = ctx.clone();
        move || SharedString::from(ctx.tr("groups.name"))
    });

    let name_input_ref = element_ref();
    ctx.register_element("group-name-input", name_input_ref);
    ctx.register_element("group-name", name_input_ref);

    let name_focused = signal(false);
    let ctx_input_chg = ctx.clone();
    let ctx_input_sub = ctx.clone();
    let ctx_input_blur = ctx.clone();

    let name_field = text_field()
        .test_id("group-name")
        .element_ref(&name_input_ref)
        .value(draft_name)
        .placeholder(name_placeholder)
        .label(name_label)
        .font_weight(FontWeight::MEDIUM)
        .disabled(busy)
        .submit_behavior(SubmitBehavior::Submit)
        .on_focus(move || name_focused.set(true))
        .on_blur(move || {
            name_focused.set(false);
            if ctx_input_blur.active_dialog.get_untracked() != 0 {
                return;
            }
            let needs_commit = ctx_input_blur.ui.with_untracked(|u| {
                let id = &u.groups.selected_id;
                if id.is_empty() || u.groups.busy {
                    return false;
                }
                u.groups
                    .groups
                    .iter()
                    .find(|g| &g.id == id)
                    .is_some_and(|g| g.name != u.groups.selected_name.trim())
            });
            if needs_commit {
                ctx_input_blur.dispatch(UiCommand::Group("rename", String::new()));
            }
        })
        .on_change(move |next: &str| {
            ctx_input_chg.dispatch(UiCommand::SetGroupDraftName(next.to_owned()));
        })
        .on_submit(move |_: &str| {
            let can_rename = ctx_input_sub
                .ui
                .with_untracked(|u| !u.groups.selected_id.is_empty() && !u.groups.busy)
                && ctx_input_sub.active_dialog.get_untracked() == 0;
            if can_rename {
                ctx_input_sub.dispatch(UiCommand::Group("rename", String::new()));
            }
        });

    let revert_active = computed({
        let dlg = ctx.active_dialog;
        let rec = ctx.recording;
        move || name_focused.get() && dlg.get() == 0 && !rec.get()
    });
    let ctx_revert = ctx.clone();
    let revert_listener = when(revert_active, move || {
        let ctx_revert = ctx_revert.clone();
        on_key_with(
            "escape",
            KeyOptions {
                when: nsh_core::keymap::When::Always,
                ..KeyOptions::default()
            },
            move |_| {
                ctx_revert.dispatch(UiCommand::Group("revert-name", String::new()));
            },
        );
        view().hidden()
    });

    let ctx_del = ctx.clone();
    let delete_slot = dynamic(move || {
        let id = selected_id.get();
        let ctx_del = ctx_del.clone();
        untracked(move || {
            if id.is_empty() {
                return view().hidden().into_element();
            }
            let delete_id = format!("group-delete-{id}");
            let id_for_name = id.clone();
            let id_for_tip = id.clone();
            let id_for_cmd = id;
            let ctx_a11y = ctx_del.clone();
            let ctx_tip = ctx_del.clone();
            let tip = computed(move || {
                let name = ui.with(|u| {
                    u.groups
                        .groups
                        .iter()
                        .find(|g| g.id == id_for_tip)
                        .map(|g| g.name.clone())
                        .unwrap_or_else(|| u.groups.selected_name.clone())
                });
                SharedString::from(ctx_tip.tr_object("a11y.delete", &name))
            });
            Button::danger_ghost()
                .small()
                .test_id(delete_id)
                .icon(IconName::Trash)
                .optional_accessibility_label(move || {
                    let name = ui.with(|u| {
                        u.groups
                            .groups
                            .iter()
                            .find(|g| g.id == id_for_name)
                            .map(|g| g.name.clone())
                            .unwrap_or_else(|| u.groups.selected_name.clone())
                    });
                    Some(SharedString::from(ctx_a11y.tr_object("a11y.delete", &name)))
                })
                .with_style(move |b| b.tooltip(reactive_tooltip(tip)))
                .disabled(busy)
                .on_press(move || {
                    ctx_del.dispatch(UiCommand::Group("request-delete", id_for_cmd.clone()));
                })
                .into_element()
        })
    });

    let ctx_bindings = ctx.clone();
    let bindings_strip = dynamic(move || {
        let id = selected_id.get();
        let ctx_bindings = ctx_bindings.clone();
        untracked(move || {
            let usage_id = format!("group-bindings-{id}");
            let id_for_items = id;
            let items = computed(move || {
                ui.with(|u| {
                    u.groups
                        .groups
                        .iter()
                        .find(|g| g.id == id_for_items)
                        .map(|g| g.binding_items.clone())
                        .unwrap_or_default()
                })
            });
            let unused = computed(move || items.with(Vec::is_empty));
            view()
                .test_id(&usage_id)
                .w_full()
                .flex_row()
                .items_center()
                .flex_wrap()
                .gap(rems(0.375))
                .child(
                    icon(IconName::Keyboard)
                        .small()
                        .color(adaptive_color(|p| p.muted_foreground)),
                )
                .child(
                    when(unused, move || {
                        let ctx_unused = ctx_bindings.clone();
                        text(move || SharedString::from(ctx_unused.tr("groups.unused")))
                            .text_size(DESCRIPTION_COMPACT)
                            .text_color(adaptive_color(|p| p.muted_foreground))
                    })
                    .otherwise(move || {
                        each(
                            items,
                            |item: &String| item.clone(),
                            move |item, _idx| {
                                view()
                                    .px(rems(0.4375))
                                    .py(rems(0.125))
                                    .rounded(px(RADIUS_SM_PT))
                                    .bg(adaptive_color(Palette::scope_pill_bg))
                                    .child(
                                        text(move || SharedString::from(item.get()))
                                            .text_size(DESCRIPTION_COMPACT)
                                            .text_color(adaptive_color(|p| p.muted_foreground))
                                            .truncate(),
                                    )
                            },
                        )
                    }),
                )
                .into_element()
        })
    });

    let detail_header = view()
        .w_full()
        .gap(rems(0.5))
        .flex_shrink_0()
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(rems(0.75))
                .child(
                    view()
                        .flex_1()
                        .max_w(rems(22.0))
                        .min_w(px(0.0))
                        .child(name_field),
                )
                .child(view().flex_1())
                .child(delete_slot),
        )
        .child(bindings_strip);

    let query = signal(String::new());
    let scroll_ref = element_ref();
    let previous = stored((String::new(), false, 0usize));
    effect(move || {
        let id = selected_id.get();
        let running = choosing_running.get();
        let count = selected_count.get();
        let (prev_id, was_running, old_count) = previous.replace((id.clone(), running, count));
        // Clear search when switching groups, tabs, or after browsing adds an app.
        if id != prev_id || running != was_running || (!running && count > old_count) {
            query.set(String::new());
        }
    });
    effect(move || {
        let _ = (selected_id.get(), choosing_running.get(), query.get());
        scroll_ref.scroll_to(point(px(0.0), px(0.0)), false);
    });

    let ctx_running = ctx.clone();
    let ctx_added = ctx.clone();
    let ctx_tab = ctx.clone();
    let tab_bar = SegmentedControl::new(
        choosing_running,
        [
            SegmentOption::new(true, move || {
                SharedString::from(ctx_running.tr("groups.running"))
            })
            .test_id("group-tab-running"),
            SegmentOption::new(false, move || {
                SharedString::from(ctx_added.tr_count("groups.selected", selected_count.get()))
            })
            .test_id("group-tab-selected"),
        ],
    )
    .size(ButtonSize::Small)
    .test_id("group-tabs")
    .accessibility_label(ctx.tr("nav.groups"))
    .disabled(busy)
    .on_change(move |running| {
        let command = if *running { "running" } else { "show-selected" };
        ctx_tab.dispatch(UiCommand::Group(command, String::new()));
    });

    let refresh_label = computed({
        let ctx = ctx.clone();
        move || SharedString::from(ctx.tr("groups.refresh"))
    });
    let ctx_ref_cmd = ctx.clone();
    let refresh_btn = Button::ghost()
        .small()
        .test_id("group-refresh")
        .icon(IconName::RefreshCw)
        .optional_accessibility_label(move || Some(refresh_label.get()))
        .with_style(move |b| b.tooltip(reactive_tooltip(refresh_label)))
        .disabled(move || busy.get() || !choosing_running.get())
        .on_press(move || {
            ctx_ref_cmd.dispatch(UiCommand::Group("running", String::new()));
        });

    let browse_label = computed({
        let ctx = ctx.clone();
        move || SharedString::from(ctx.tr("groups.browse"))
    });
    let ctx_brw_cmd = ctx.clone();
    let browse_btn = Button::secondary()
        .small()
        .test_id("group-browse")
        .icon(IconName::FolderOpen)
        .label(browse_label)
        .optional_accessibility_label(move || Some(browse_label.get()))
        .disabled(busy)
        .on_press(move || {
            ctx_brw_cmd.dispatch(UiCommand::Group("browse", String::new()));
        });

    let toolbar = view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(0.5))
        .px(rems(0.75))
        .py(rems(0.5))
        .border_b_1()
        .border_color(adaptive_color(Palette::divider))
        .flex_shrink_0()
        .child(tab_bar)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .justify_end()
                .gap(rems(0.375))
                .child(search_field(ctx, query, busy))
                .child(refresh_btn)
                .child(browse_btn),
        );

    let ctx_count = ctx.clone();
    let ctx_saving = ctx.clone();
    let status_strip = view()
        .w_full()
        .h(rems(1.875))
        .px(rems(0.75))
        .flex_row()
        .items_center()
        .justify_between()
        .border_t_1()
        .border_color(adaptive_color(Palette::divider))
        .bg(adaptive_color(Palette::segmented_track_bg))
        .flex_shrink_0()
        .child(
            text(move || {
                SharedString::from(
                    ctx_count.tr_count("groups.selection_count", selected_count.get()),
                )
            })
            .test_id("group-selection-count")
            .role(AccessibilityRole::Status)
            .accessibility_live_region(|| LiveRegion::Polite)
            .text_size(DESCRIPTION_COMPACT)
            .tabular_nums()
            .text_color(adaptive_color(|p| p.muted_foreground)),
        )
        .child(when(saving, move || {
            let ctx_s = ctx_saving.clone();
            text(move || SharedString::from(ctx_s.tr("common.saving")))
                .text_size(DESCRIPTION_COMPACT)
                .text_color(adaptive_color(|p| p.muted_foreground))
        }));

    let picker_card = view()
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .rounded(px(RADIUS_LG_PT))
        .bg(adaptive_color(|p| p.group_box))
        .border_1()
        .border_color(adaptive_color(Palette::card_border))
        .overflow_hidden()
        .child(toolbar)
        .child(
            scroll()
                .flex_1()
                .w_full()
                .min_h(px(0.0))
                .fading_edge_length(|| FadingEdge::both(px(12.0)))
                .scrollbar(taprelay_scrollbar_theme(false))
                .test_id("group-editor")
                .element_ref(&scroll_ref)
                .child(app_list(ctx, query, choosing_running, busy)),
        )
        .child(status_strip);

    view()
        .flex_1()
        .w_full()
        .h_full()
        .min_h(px(0.0))
        .px(rems(1.5))
        .py(rems(1.0))
        .gap(rems(0.75))
        .child(revert_listener)
        .child(detail_header)
        .child(when(has_error, move || {
            ActionAlert::error(move || SharedString::from(ui.with(|u| u.groups.error.clone())))
                .test_id("groups-error")
        }))
        .child(when(has_form_error, move || {
            ActionAlert::error(move || SharedString::from(ui.with(|u| u.groups.form_error.clone())))
                .test_id("group-form-error")
        }))
        .child(picker_card)
        .into_element()
}

fn search_field(ctx: &UiContext, query: Signal<String>, busy: Memo<bool>) -> View {
    let field = element_ref();
    let label = ctx.tr("groups.search");
    let ctx_clear = ctx.clone();
    view()
        .relative()
        .flex_1()
        .max_w(rems(13.0))
        .min_w(rems(6.5))
        .justify_center()
        .child(
            text_field()
                .test_id("group-search")
                .element_ref(&field)
                .h(rems(1.75))
                .value(query)
                .label(label.clone())
                .placeholder(label)
                .text_size(CONTROL_SMALL)
                .pl(rems(1.875))
                .pr(rems(1.75))
                .disabled(busy)
                .on_change(move |value: &str| query.set(value.to_owned())),
        )
        .child(
            view()
                .absolute()
                .left(rems(0.5625))
                .pointer_events(PointerEvents::None)
                .child(
                    icon(IconName::Search)
                        .small()
                        .color(adaptive_color(|p| p.muted_foreground)),
                ),
        )
        .child(when(
            move || !query.with(String::is_empty),
            move || {
                let label = ctx_clear.tr("groups.clear_search");
                view().absolute().right(rems(0.1875)).child(
                    Button::ghost()
                        .xsmall()
                        .icon(IconName::X)
                        .test_id("group-search-clear")
                        .accessibility_label(label.clone())
                        .tooltip(label)
                        .disabled(busy)
                        .on_press(move || {
                            query.set(String::new());
                            field.focus();
                        }),
                )
            },
        ))
}

#[derive(Clone, PartialEq)]
struct PickerApp {
    id: String,
    name: String,
    path: String,
    detail: String,
}

fn app_list(
    ctx: &UiContext,
    query: Signal<String>,
    running: Memo<bool>,
    busy: Memo<bool>,
) -> AnyElement {
    let ui = ctx.ui;
    let selected = computed(move || {
        ui.with(|u| {
            u.groups
                .foreground_apps
                .iter()
                .map(|app| executable_identity(&app.path))
                .collect::<HashSet<_>>()
        })
    });
    let source = computed(move || {
        ui.with(|u| {
            if u.groups.choosing_running {
                u.groups.running.clone()
            } else {
                u.groups.foreground_apps.clone()
            }
        })
    });
    let ctx_apps = ctx.clone();
    let apps = computed(move || {
        source.with(|rows| {
            let mut apps = rows
                .iter()
                .map(|app| {
                    let name = ctx_apps.foreground_app_name(&app.path, true);
                    let path = ctx_apps.foreground_app_path(&app.path);
                    let file = path.rsplit(['\\', '/']).next().unwrap_or(&path);
                    let name = name.unwrap_or_else(|| {
                        file.strip_suffix(".exe")
                            .or_else(|| file.strip_suffix(".app"))
                            .unwrap_or(file)
                            .to_owned()
                    });
                    PickerApp {
                        id: app.path.clone(),
                        name,
                        detail: file.to_owned(),
                        path,
                    }
                })
                .collect::<Vec<_>>();
            qualify_duplicate_files(&mut apps);
            apps
        })
    });
    let filter = computed(move || query.with(|q| q.trim().to_lowercase()));
    let results = computed(move || {
        let needle = filter.get();
        apps.with(|apps| {
            apps.iter()
                .filter(|app| {
                    needle.is_empty()
                        || app.name.to_lowercase().contains(&needle)
                        || app.detail.to_lowercase().contains(&needle)
                })
                .cloned()
                .collect::<Vec<_>>()
        })
    });

    let ctx_empty = ctx.clone();
    let ctx_rows = ctx.clone();
    when(
        move || results.with(Vec::is_empty),
        move || {
            let ctx = ctx_empty.clone();
            empty_state().py(rems(2.0)).px(rems(1.0)).child(
                text(move || {
                    let key = if !filter.with(String::is_empty) {
                        "groups.no_matches"
                    } else if running.get() {
                        "groups.running_empty"
                    } else {
                        "groups.no_apps"
                    };
                    SharedString::from(ctx.tr(key))
                })
                .test_id("group-apps-empty")
                .text_size(DESCRIPTION)
                .text_color(adaptive_color(|p| p.muted_foreground)),
            )
        },
    )
    .otherwise(move || {
        let ctx = ctx_rows.clone();
        each(
            results,
            |app: &PickerApp| app.id.clone(),
            move |entry, index| {
                let id = entry.with_untracked(|app| app.id.clone());
                let key = executable_identity(&id);
                let checked = computed(move || selected.with(|set| set.contains(&key)));
                view()
                    .test_id(&format!("group-app-row-{id}"))
                    .w_full()
                    .border_t(move || px(if index.get() == 0 { 0.0 } else { 1.0 }))
                    .border_color(adaptive_color(Palette::divider))
                    .child(app_row(&ctx, entry, id, checked, busy))
            },
        )
    })
    .into_element()
}

fn qualify_duplicate_files(apps: &mut [PickerApp]) {
    let mut by_file = HashMap::<String, Vec<usize>>::new();
    for (i, app) in apps.iter().enumerate() {
        by_file
            .entry(app.detail.to_lowercase())
            .or_default()
            .push(i);
    }
    for group in by_file.values().filter(|items| items.len() > 1) {
        for &i in group {
            let path = &apps[i].path;
            let shared = group
                .iter()
                .filter(|&&j| j != i)
                .map(|&j| {
                    path.rsplit(['\\', '/'])
                        .zip(apps[j].path.rsplit(['\\', '/']))
                        .take_while(|(a, b)| a.eq_ignore_ascii_case(b))
                        .count()
                })
                .max()
                .unwrap_or_default();
            let start = path
                .rmatch_indices(['\\', '/'])
                .nth(shared)
                .map_or(0, |(pos, _)| pos + 1);
            apps[i].detail = path[start..].to_owned();
        }
    }
}

fn app_row(
    ctx: &UiContext,
    entry: ReadSignal<PickerApp>,
    path: String,
    checked: Memo<bool>,
    busy: Memo<bool>,
) -> impl IntoElement {
    let icon_src = computed({
        let ctx = ctx.clone();
        let path = path.clone();
        move || ctx.foreground_icon(&path)
    });
    let is_missing = computed({
        let ctx = ctx.clone();
        let path = path.clone();
        move || ctx.foreground_app_missing(&path)
    });

    let icon_box = view()
        .size(rems(1.25))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .child(dynamic(move || match icon_src.get() {
            Some(src) => image(src)
                .size(rems(1.25))
                .pointer_events(PointerEvents::None)
                .into_element(),
            None => icon(IconName::AppWindow)
                .size(rems(1.25))
                .color(adaptive_color(|p| p.muted_foreground))
                .into_element(),
        }));

    let ctx_missing = ctx.clone();

    let details = view()
        .flex_1()
        .min_w(px(0.0))
        .gap(px(1.0))
        .child(
            text(move || entry.with(|app| SharedString::from(app.name.clone())))
                .text_size(BODY_SMALL)
                .font_weight(FontWeight::MEDIUM)
                .line_height(CONTROL_LINE_HEIGHT)
                .text_color(adaptive_color(|p| p.foreground))
                .truncate(),
        )
        .child(
            text(move || entry.with(|app| SharedString::from(app.detail.clone())))
                .font_family("monospace")
                .text_size(DESCRIPTION_COMPACT)
                .line_height(CONTROL_LINE_HEIGHT)
                .text_color(adaptive_color(|p| p.muted_foreground))
                .truncate(),
        )
        .child(when(is_missing, move || {
            let ctx_m_txt = ctx_missing.clone();
            let ctx_m_lbl = ctx_missing.clone();
            text(move || SharedString::from(ctx_m_txt.tr("groups.missing")))
                .role(AccessibilityRole::Alert)
                .accessibility_live_region(|| LiveRegion::Assertive)
                .label(move || SharedString::from(ctx_m_lbl.tr("groups.missing")))
                .text_size(DESCRIPTION_SMALL)
                .text_color(adaptive_color(|p| p.danger))
        }));

    let ctx_change = ctx.clone();
    let full_path = computed(move || entry.with(|app| SharedString::from(app.path.clone())));
    checkbox_row(checked)
        .test_id(&format!("group-app-{path}"))
        .accessibility_label(move || Some(entry.with(|app| SharedString::from(app.name.clone()))))
        .accessibility_hint(move || Some(full_path.get()))
        .tooltip(reactive_tooltip(full_path))
        .disabled(busy)
        .on_change(move |next: &bool| {
            let command = if *next { "add" } else { "remove" };
            ctx_change.dispatch(UiCommand::Group(command, path.clone()));
        })
        .child(icon_box)
        .child(details)
}
