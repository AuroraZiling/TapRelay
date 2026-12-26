use crate::presenter::presentation::ForegroundAppRow;
use nsh_base::{input, tab, tabs};
use nsh_core::{LiveRegion, geometry::Axis, prelude::*};
use taprelay_ui::{
    ActionAlert, Button, Card, IconName, PageScroll, RADIUS_MD_PT, adaptive_color, icon,
    typography::{BODY_SMALL, CONTROL_SMALL, DESCRIPTION, DESCRIPTION_COMPACT},
};

use super::reactive_tooltip;
use crate::ui::context::{UiCommand, UiContext};

pub fn render_group_editor(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let busy = computed(move || ui.with(|u| u.groups.busy || u.groups.saving));
    let saving = computed(move || ui.with(|u| u.groups.saving));
    let choosing_running = computed(move || ui.with(|u| u.groups.choosing_running));
    let selected_tab = computed(move || !choosing_running.get());
    let selected_count = computed(move || ui.with(|u| u.groups.foreground_apps.len()));
    let has_form_error = computed(move || ui.with(|u| !u.groups.form_error.is_empty()));
    let draft_name = computed(move || ui.with(|u| u.groups.selected_name.clone()));
    let name_placeholder = computed({
        let ctx = ctx.clone();
        move || ctx.tr("groups.name_example")
    });
    let name_a11y = computed({
        let ctx = ctx.clone();
        move || SharedString::from(ctx.tr("common.description"))
    });

    let name_input_ref = element_ref();
    ctx.register_element("group-name-input", name_input_ref);
    ctx.register_element("group-name", name_input_ref);

    let ctx_desc = ctx.clone();
    let ctx_input_chg = ctx.clone();
    let ctx_input_sub = ctx.clone();

    // `SubmitBehavior::Submit` prevents Enter from blurring the field when name validation fails.
    let name_field = input()
        .test_id("group-name")
        .element_ref(&name_input_ref)
        .value(draft_name)
        .placeholder(name_placeholder)
        .placeholder_color(move || color(adaptive_color(|p| p.muted_foreground)))
        .caret_color(move || color(adaptive_color(|p| p.primary)))
        .selection_color(move || color(adaptive_color(|p| p.selection)))
        .label(name_a11y)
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
        })
        .w_full()
        .h(rems(2.0))
        .px(rems(0.625))
        .rounded(px(RADIUS_MD_PT))
        .bg(adaptive_color(|p| p.group_box))
        .text_size(BODY_SMALL)
        .text_color(adaptive_color(|p| p.foreground))
        .border_1()
        .border_color(adaptive_color(|p| p.input))
        .focus(|s| {
            s.border_color(adaptive_color(|p| p.ring))
                .ring(px(2.0))
                .ring_color(adaptive_color(|p| p.ring.opacity(0.25)))
        })
        .disabled_style(|s| s.opacity(0.5));

    let name_row = view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(1.0))
        .child(
            text(move || SharedString::from(ctx_desc.tr("common.description")))
                .flex_shrink_0()
                .text_size(BODY_SMALL)
                .text_color(adaptive_color(|p| p.foreground)),
        )
        .child(view().flex_1().min_w(px(0.0)).child(name_field));

    let ctx_tab_sel_lbl = ctx.clone();
    let ctx_tab_sel_cmd = ctx.clone();
    let ctx_tab_run_lbl = ctx.clone();
    let ctx_tab_run_cmd = ctx.clone();

    let tab_bar = tabs()
        .test_id("group-tabs")
        .orientation(Some(Axis::Horizontal))
        .w_full()
        .flex_row()
        .items_center()
        .border_b_1()
        .border_color(adaptive_color(|p| p.border))
        .indicator_style(|s| {
            s.bottom(px(0.0))
                .h(px(2.0))
                .bg(adaptive_color(|p| p.primary))
        })
        .child(
            tab()
                .test_id("group-tab-selected")
                .selected(selected_tab)
                .disabled(busy)
                .flex_1()
                .py(rems(0.5))
                .px(rems(0.75))
                .items_center()
                .justify_center()
                .cursor_pointer()
                .select_none()
                .hover(|s| s.bg(adaptive_color(|p| p.accent.opacity(0.4))))
                .focus_visible(|s| {
                    s.ring(px(2.0))
                        .ring_color(adaptive_color(|p| p.ring))
                        .ring_inset()
                })
                .disabled_style(|s| s.opacity(0.5))
                .on_press(move || {
                    ctx_tab_sel_cmd.dispatch(UiCommand::Group("show-selected", String::new()));
                })
                .child(
                    text(move || {
                        SharedString::from(format!(
                            "{} ({})",
                            ctx_tab_sel_lbl.tr("groups.selected"),
                            selected_count.get()
                        ))
                    })
                    .text_size(CONTROL_SMALL)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || {
                        if selected_tab.get() {
                            adaptive_color(|p| p.primary)
                        } else {
                            adaptive_color(|p| p.muted_foreground)
                        }
                    }),
                ),
        )
        .child(
            tab()
                .test_id("group-tab-running")
                .selected(choosing_running)
                .disabled(busy)
                .flex_1()
                .py(rems(0.5))
                .px(rems(0.75))
                .items_center()
                .justify_center()
                .cursor_pointer()
                .select_none()
                .hover(|s| s.bg(adaptive_color(|p| p.accent.opacity(0.4))))
                .focus_visible(|s| {
                    s.ring(px(2.0))
                        .ring_color(adaptive_color(|p| p.ring))
                        .ring_inset()
                })
                .disabled_style(|s| s.opacity(0.5))
                .on_press(move || {
                    ctx_tab_run_cmd.dispatch(UiCommand::Group("running", String::new()));
                })
                .child(
                    text(move || SharedString::from(ctx_tab_run_lbl.tr("groups.running")))
                        .text_size(CONTROL_SMALL)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || {
                            if choosing_running.get() {
                                adaptive_color(|p| p.primary)
                            } else {
                                adaptive_color(|p| p.muted_foreground)
                            }
                        }),
                ),
        );

    let ctx_toolbar = ctx.clone();
    let running_toolbar = when(choosing_running, move || {
        let ctx_help = ctx_toolbar.clone();
        let ctx_ref_a11y = ctx_toolbar.clone();
        let ctx_ref_tip = ctx_toolbar.clone();
        let ctx_ref_cmd = ctx_toolbar.clone();
        let ctx_brw_lbl = ctx_toolbar.clone();
        let ctx_brw_a11y = ctx_toolbar.clone();
        let ctx_brw_cmd = ctx_toolbar.clone();

        view()
            .w_full()
            .flex_row()
            .items_center()
            .gap(rems(0.5))
            .child(
                text(move || SharedString::from(ctx_help.tr("groups.running_help")))
                    .flex_1()
                    .min_w(px(0.0))
                    .text_size(DESCRIPTION)
                    .text_color(adaptive_color(|p| p.muted_foreground)),
            )
            .child(
                Button::ghost()
                    .test_id("group-refresh")
                    .icon(IconName::RefreshCw)
                    .optional_accessibility_label(move || {
                        Some(SharedString::from(ctx_ref_a11y.tr("groups.refresh")))
                    })
                    .with_style(move |b| {
                        let ctx_t = ctx_ref_tip.clone();
                        b.tooltip(reactive_tooltip(move || {
                            SharedString::from(ctx_t.tr("groups.refresh"))
                        }))
                    })
                    .disabled(busy)
                    .on_press(move || {
                        ctx_ref_cmd.dispatch(UiCommand::Group("running", String::new()));
                    }),
            )
            .child(
                Button::secondary()
                    .test_id("group-browse")
                    .label(move || SharedString::from(ctx_brw_lbl.tr("groups.browse")))
                    .optional_accessibility_label(move || {
                        Some(SharedString::from(ctx_brw_a11y.tr("groups.browse")))
                    })
                    .disabled(busy)
                    .on_press(move || {
                        ctx_brw_cmd.dispatch(UiCommand::Group("browse", String::new()));
                    }),
            )
    });

    let active_apps = computed(move || {
        ui.with(|u| {
            let is_running = u.groups.choosing_running;
            let source = if is_running {
                &u.groups.running
            } else {
                &u.groups.foreground_apps
            };
            source
                .iter()
                .cloned()
                .map(|app| (is_running, app))
                .collect::<Vec<(bool, ForegroundAppRow)>>()
        })
    });
    let apps_empty = computed(move || active_apps.with(Vec::is_empty));

    let ctx_empty = ctx.clone();
    let ctx_rows = ctx.clone();

    let rows_list = view()
        .w_full()
        .gap(rems(0.25))
        .child(when(apps_empty, move || {
            let ctx_e = ctx_empty.clone();
            text(move || {
                let key = if choosing_running.get() {
                    "groups.running_empty"
                } else {
                    "groups.no_apps"
                };
                SharedString::from(ctx_e.tr(key))
            })
            .test_id("group-apps-empty")
            .text_size(DESCRIPTION)
            .text_color(adaptive_color(|p| p.muted_foreground))
        }))
        .child(each(
            active_apps,
            |(is_running, app): &(bool, ForegroundAppRow)| {
                format!("{}:{}", if *is_running { "r" } else { "s" }, app.path)
            },
            move |entry, _index| {
                let (is_running, path) =
                    entry.with_untracked(|(is_run, app)| (*is_run, app.path.clone()));

                let icon_src = computed({
                    let ctx = ctx_rows.clone();
                    let path = path.clone();
                    move || ctx.foreground_icon(&path)
                });
                let display_name = computed({
                    let ctx = ctx_rows.clone();
                    let path = path.clone();
                    move || {
                        let fallback = entry.with(|(_, app)| app.name.clone());
                        ctx.foreground_app_name(&path, true).unwrap_or(fallback)
                    }
                });
                let is_missing = computed({
                    let ctx = ctx_rows.clone();
                    let path = path.clone();
                    move || ctx.foreground_app_missing(&path)
                });

                let icon_box = view()
                    .size(rems(1.5))
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .child(dynamic(move || match icon_src.get() {
                        Some(src) => image(src)
                            .size(rems(1.5))
                            .pointer_events(PointerEvents::None)
                            .into_element(),
                        None => icon(IconName::AppWindow)
                            .size(rems(1.5))
                            .color(adaptive_color(|p| p.muted_foreground))
                            .into_element(),
                    }));

                let ctx_missing = ctx_rows.clone();
                let details = view()
                    .flex_1()
                    .min_w(px(0.0))
                    .gap(rems(0.125))
                    .child(
                        text(move || SharedString::from(display_name.get()))
                            .text_size(BODY_SMALL)
                            .text_color(adaptive_color(|p| p.foreground))
                            .truncate(),
                    )
                    .child(
                        text(SharedString::from(path.clone()))
                            .text_size(DESCRIPTION_COMPACT)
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
                            .text_size(DESCRIPTION_COMPACT)
                            .text_color(adaptive_color(|p| p.danger))
                    }));

                let action_key = if is_running {
                    "a11y.add_app"
                } else {
                    "a11y.remove_app"
                };
                let command_verb = if is_running { "add" } else { "remove" };
                let button_icon = if is_running {
                    IconName::Plus
                } else {
                    IconName::X
                };
                let button_id = format!("group-app-{path}");
                let row_id = format!("group-app-row-{path}");

                let ctx_btn_a11y = ctx_rows.clone();
                let ctx_btn_tip = ctx_rows.clone();
                let ctx_btn_cmd = ctx_rows.clone();
                let path_for_cmd = path;

                let action_button = Button::ghost()
                    .small()
                    .test_id(button_id)
                    .icon(button_icon)
                    .optional_accessibility_label(move || {
                        let name = display_name.get();
                        Some(SharedString::from(
                            ctx_btn_a11y.tr_object(action_key, &name),
                        ))
                    })
                    .with_style(move |b| {
                        let ctx_t = ctx_btn_tip.clone();
                        b.tooltip(reactive_tooltip(move || {
                            let name = display_name.get();
                            SharedString::from(ctx_t.tr_object(action_key, &name))
                        }))
                    })
                    .disabled(busy)
                    .on_press(move || {
                        ctx_btn_cmd.dispatch(UiCommand::Group(command_verb, path_for_cmd.clone()));
                    });

                Card::new()
                    .test_id(row_id)
                    .padding(px(0.0))
                    .gap(px(0.0))
                    .with_style(|v| {
                        v.flex_row()
                            .items_center()
                            .gap(rems(0.75))
                            .px(rems(0.75))
                            .py(rems(0.5))
                    })
                    .child(icon_box)
                    .child(details)
                    .child(action_button)
            },
        ));

    let ctx_save_lbl = ctx.clone();
    let ctx_save_a11y = ctx.clone();
    let ctx_save_cmd = ctx.clone();

    let footer_row = view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_end()
        .gap(rems(0.75))
        .flex_shrink_0()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .child(when(has_form_error, move || {
                    ActionAlert::error(move || {
                        SharedString::from(ui.with(|u| u.groups.form_error.clone()))
                    })
                    .test_id("group-form-error")
                })),
        )
        .child(
            Button::primary()
                .test_id("group-save")
                .icon(IconName::Save)
                .label(move || {
                    let key = if saving.get() {
                        "common.saving"
                    } else {
                        "groups.save"
                    };
                    SharedString::from(ctx_save_lbl.tr(key))
                })
                .optional_accessibility_label(move || {
                    let key = if saving.get() {
                        "common.saving"
                    } else {
                        "groups.save"
                    };
                    Some(SharedString::from(ctx_save_a11y.tr(key)))
                })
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
        .gap(rems(1.0))
        .child(name_row)
        .child(tab_bar)
        .child(running_toolbar)
        .child(
            PageScroll::new()
                .padding(px(0.0))
                .gap(rems(0.25))
                .test_id("group-editor")
                .child(rows_list),
        )
        .child(footer_row)
        .into_element()
}
