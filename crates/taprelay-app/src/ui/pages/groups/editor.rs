use std::collections::{HashMap, HashSet};

use nsh_core::{LiveRegion, prelude::*};
use taprelay_core::foreground_app::executable_identity;
use taprelay_ui::{
    ActionAlert, Button, Card, IconName, PageScroll, SegmentOption, SegmentedControl,
    adaptive_color, checkbox_row, empty_state, icon, reactive_tooltip, text_field,
    typography::{BODY_SMALL, CONTROL_LINE_HEIGHT, CONTROL_SMALL, DESCRIPTION, DESCRIPTION_SMALL},
};

use crate::ui::context::{UiCommand, UiContext};

pub fn render_group_editor(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let busy = computed(move || ui.with(|u| u.groups.busy || u.groups.saving));
    let saving = computed(move || ui.with(|u| u.groups.saving));
    let choosing_running = computed(move || ui.with(|u| u.groups.choosing_running));
    let selected_count = computed(move || ui.with(|u| u.groups.foreground_apps.len()));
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

    let ctx_input_chg = ctx.clone();
    let ctx_input_sub = ctx.clone();

    // `SubmitBehavior::Submit` prevents Enter from blurring the field when name validation fails.
    let name_field = text_field()
        .test_id("group-name")
        .element_ref(&name_input_ref)
        .value(draft_name)
        .placeholder(name_placeholder)
        .label(name_label)
        .auto_focus(true)
        .disabled(busy)
        .submit_behavior(SubmitBehavior::Submit)
        .on_change(move |next: &str| {
            ctx_input_chg.dispatch(UiCommand::SetGroupDraftName(next.to_owned()));
        })
        .on_submit(move |_: &str| {
            let can_save = ctx_input_sub
                .ui
                .with_untracked(|u| u.groups.editor_open && !u.groups.saving && !u.groups.busy)
                && ctx_input_sub.active_dialog.get_untracked() == 0;
            if can_save {
                ctx_input_sub.dispatch(UiCommand::Group("save", String::new()));
            }
        });

    let name_row = view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(1.0))
        .child(
            text(name_label)
                .flex_shrink_0()
                .text_size(BODY_SMALL)
                .text_color(adaptive_color(|p| p.foreground)),
        )
        .child(
            view()
                .flex_1()
                .max_w(rems(24.0))
                .min_w(px(0.0))
                .child(name_field),
        );

    let query = signal(String::new());
    let scroll_ref = element_ref();
    let previous = stored((false, 0));
    effect(move || {
        let running = choosing_running.get();
        let count = selected_count.get();
        let (was_running, old_count) = previous.replace((running, count));
        // Browsing can add a new file while the Added tab is already filtered.
        if running != was_running || (!running && count > old_count) {
            query.set(String::new());
        }
    });
    effect(move || {
        let _ = (choosing_running.get(), query.get());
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
    .test_id("group-tabs")
    .accessibility_label(ctx.tr("nav.groups"))
    .disabled(busy)
    .on_change(move |running| {
        let command = if *running { "running" } else { "show-selected" };
        ctx_tab.dispatch(UiCommand::Group(command, String::new()));
    });

    let ctx_toolbar = ctx.clone();
    let browse_label = computed({
        let ctx = ctx.clone();
        move || SharedString::from(ctx.tr("groups.browse"))
    });
    let ctx_brw_cmd = ctx.clone();
    let toolbar = view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(0.5))
        .child(tab_bar)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .items_end()
                .child(search_field(ctx, query, busy)),
        )
        .child(when(choosing_running, move || {
            let label = computed({
                let ctx = ctx_toolbar.clone();
                move || SharedString::from(ctx.tr("groups.refresh"))
            });
            let ctx_ref_cmd = ctx_toolbar.clone();
            Button::ghost()
                .test_id("group-refresh")
                .icon(IconName::RefreshCw)
                .optional_accessibility_label(move || Some(label.get()))
                .with_style(move |b| b.tooltip(reactive_tooltip(label)))
                .disabled(busy)
                .on_press(move || {
                    ctx_ref_cmd.dispatch(UiCommand::Group("running", String::new()));
                })
        }))
        .child(
            Button::secondary()
                .test_id("group-browse")
                .icon(IconName::FolderOpen)
                .label(browse_label)
                .optional_accessibility_label(move || Some(browse_label.get()))
                .disabled(busy)
                .on_press(move || {
                    ctx_brw_cmd.dispatch(UiCommand::Group("browse", String::new()));
                }),
        );

    let ctx_count = ctx.clone();
    let ctx_cancel = ctx.clone();
    let cancel_label = SharedString::from(ctx.tr("common.cancel"));
    let save_label = computed({
        let ctx = ctx.clone();
        move || {
            SharedString::from(ctx.tr(if saving.get() {
                "common.saving"
            } else {
                "groups.save"
            }))
        }
    });
    let ctx_save_cmd = ctx.clone();
    let footer_row = view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(0.5))
        .flex_shrink_0()
        .child(
            view().flex_1().min_w(px(0.0)).child(
                when(has_form_error, move || {
                    ActionAlert::error(move || {
                        SharedString::from(ui.with(|u| u.groups.form_error.clone()))
                    })
                    .test_id("group-form-error")
                })
                .otherwise(move || {
                    let ctx = ctx_count.clone();
                    text(move || {
                        SharedString::from(
                            ctx.tr_count("groups.selection_count", selected_count.get()),
                        )
                    })
                    .test_id("group-selection-count")
                    .role(AccessibilityRole::Status)
                    .accessibility_live_region(|| LiveRegion::Polite)
                    .text_size(BODY_SMALL)
                    .text_color(adaptive_color(|p| p.muted_foreground))
                }),
            ),
        )
        .child(
            Button::ghost()
                .test_id("group-cancel")
                .label(cancel_label.clone())
                .accessibility_label(cancel_label)
                .disabled(saving)
                .on_press(move || ctx_cancel.dispatch(UiCommand::Group("cancel", String::new()))),
        )
        .child(
            Button::primary()
                .test_id("group-save")
                .icon(IconName::Save)
                .label(save_label)
                .optional_accessibility_label(move || Some(save_label.get()))
                .disabled(busy)
                .on_press(move || {
                    ctx_save_cmd.dispatch(UiCommand::Group("save", String::new()));
                    if ctx_save_cmd.ui.with_untracked(|u| {
                        u.groups.editor_open && u.groups.selected_name.trim().is_empty()
                    }) {
                        name_input_ref.focus();
                    }
                }),
        );

    view()
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .gap(rems(0.75))
        .child(name_row)
        .child(toolbar)
        .child(
            PageScroll::new()
                .padding(px(0.0))
                .gap(rems(0.25))
                .test_id("group-editor")
                .element_ref(&scroll_ref)
                .child(app_list(ctx, query, choosing_running, busy)),
        )
        .child(footer_row)
        .into_element()
}

fn search_field(ctx: &UiContext, query: Signal<String>, busy: Memo<bool>) -> View {
    let field = element_ref();
    let label = ctx.tr("groups.search");
    let ctx_clear = ctx.clone();
    view()
        .relative()
        .w_full()
        .max_w(rems(14.0))
        .justify_center()
        .child(
            text_field()
                .test_id("group-search")
                .element_ref(&field)
                .value(query)
                .label(label.clone())
                .placeholder(label)
                .text_size(CONTROL_SMALL)
                .pl(rems(2.0))
                .pr(rems(1.875))
                .disabled(busy)
                .on_change(move |value: &str| query.set(value.to_owned())),
        )
        .child(
            view()
                .absolute()
                .left(rems(0.625))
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
                view().absolute().right(rems(0.25)).child(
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
            empty_state().child(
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
        let rows = each(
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
                    .border_color(adaptive_color(|p| p.border.opacity(0.45)))
                    .child(app_row(&ctx, entry, id, checked, busy))
            },
        );
        Card::new()
            .padding(px(0.0))
            .gap(px(0.0))
            .overflow_hidden()
            .child(rows)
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
        .size(rems(1.375))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .child(dynamic(move || match icon_src.get() {
            Some(src) => image(src)
                .size(rems(1.375))
                .pointer_events(PointerEvents::None)
                .into_element(),
            None => icon(IconName::AppWindow)
                .size(rems(1.375))
                .color(adaptive_color(|p| p.muted_foreground))
                .into_element(),
        }));

    let ctx_missing = ctx.clone();

    let details = view()
        .flex_1()
        .min_w(px(0.0))
        .gap(rems(0.125))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(rems(1.0))
                .child(
                    text(move || entry.with(|app| SharedString::from(app.name.clone())))
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(BODY_SMALL)
                        .line_height(CONTROL_LINE_HEIGHT)
                        .text_color(adaptive_color(|p| p.foreground))
                        .truncate(),
                )
                .child(
                    text(move || entry.with(|app| SharedString::from(app.detail.clone())))
                        .max_w(relative(0.55))
                        .text_size(DESCRIPTION_SMALL)
                        .line_height(CONTROL_LINE_HEIGHT)
                        .text_color(adaptive_color(|p| p.muted_foreground))
                        .truncate(),
                ),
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
