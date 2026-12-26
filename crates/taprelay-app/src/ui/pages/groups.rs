pub mod dialog;
pub mod editor;

pub use dialog::group_delete_dialog_modal;

use crate::presenter::presentation::ForegroundAppGroupRow;
use nsh_base::{TooltipElement, tooltip};
use nsh_core::prelude::*;
use taprelay_ui::{
    ActionAlert, Button, Card, IconName, PageScroll, RADIUS_SM_PT, adaptive_color,
    typography::{BODY_SMALL, DESCRIPTION, DESCRIPTION_COMPACT},
};

use crate::ui::context::{UiCommand, UiContext};

pub fn render_groups(ctx: &UiContext) -> AnyElement {
    let editor_open = computed({
        let ui = ctx.ui;
        move || ui.with(|u| u.groups.editor_open)
    });

    let ctx_editor = ctx.clone();
    let ctx_list = ctx.clone();

    view()
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .child(
            when(editor_open, move || {
                untracked(|| editor::render_group_editor(&ctx_editor))
            })
            .otherwise(move || untracked(|| render_groups_list(&ctx_list))),
        )
        .into_element()
}

fn render_groups_list(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let has_error = computed(move || ui.with(|u| !u.groups.error.is_empty()));
    let groups_memo = computed(move || ui.with(|u| u.groups.groups.clone()));
    let busy_memo = computed(move || ui.with(|u| u.groups.busy));

    let ctx_row = ctx.clone();
    let rows = view().w_full().gap(rems(0.5)).child(each(
        groups_memo,
        |row: &ForegroundAppGroupRow| row.id.clone(),
        move |row, _index| {
            let id = row.with_untracked(|r| r.id.clone());
            let edit_id = format!("group-edit-{id}");
            let delete_id = format!("group-delete-{id}");
            let card_id = format!("group-{id}");

            let edit_ref = element_ref();
            ctx_row.register_element(edit_id.clone(), edit_ref);

            let ctx_summary = ctx_row.clone();
            let summary_memo = computed(move || {
                let apps = row.with(|r| r.foreground_apps.clone());
                if apps.is_empty() {
                    return SharedString::from(ctx_summary.tr("groups.list_empty"));
                }
                // A text summary must not queue native icon decoding.
                let joined = apps
                    .iter()
                    .map(|app| {
                        ctx_summary
                            .foreground_app_name(&app.path, false)
                            .unwrap_or_else(|| app.name.clone())
                    })
                    .collect::<Vec<_>>()
                    .join(" · ");
                if joined.is_empty() {
                    SharedString::from(ctx_summary.tr("groups.list_empty"))
                } else {
                    SharedString::from(joined)
                }
            });

            let ctx_edit_a11y = ctx_row.clone();
            let ctx_edit_tip = ctx_row.clone();
            let ctx_edit_focus = ctx_row.clone();
            let ctx_edit_cmd = ctx_row.clone();
            let edit_focus_id = edit_id.clone();
            let id_for_edit = id.clone();

            let edit_button = Button::secondary()
                .test_id(edit_id)
                .element_ref(&edit_ref)
                .icon(IconName::Pencil)
                .optional_accessibility_label(move || {
                    let name = row.with(|r| r.name.clone());
                    Some(SharedString::from(
                        ctx_edit_a11y.tr_object("a11y.edit", &name),
                    ))
                })
                .with_style(move |b| {
                    let ctx_t = ctx_edit_tip.clone();
                    b.tooltip(reactive_tooltip(move || {
                        let name = row.with(|r| r.name.clone());
                        SharedString::from(ctx_t.tr_object("a11y.edit", &name))
                    }))
                    .on_layout(move |_: &Bounds<Points>| {
                        if ctx_edit_focus.take_pending_focus(&edit_focus_id) {
                            edit_ref.focus();
                        }
                    })
                })
                .disabled(busy_memo)
                .on_press(move || {
                    ctx_edit_cmd.dispatch(UiCommand::Group("edit", id_for_edit.clone()));
                });

            let ctx_del_a11y = ctx_row.clone();
            let ctx_del_tip = ctx_row.clone();
            let ctx_del_cmd = ctx_row.clone();
            let id_for_del = id;

            let delete_button = Button::danger()
                .test_id(delete_id)
                .icon(IconName::Trash)
                .optional_accessibility_label(move || {
                    let name = row.with(|r| r.name.clone());
                    Some(SharedString::from(
                        ctx_del_a11y.tr_object("a11y.delete", &name),
                    ))
                })
                .with_style(move |b| {
                    let ctx_t = ctx_del_tip.clone();
                    b.tooltip(reactive_tooltip(move || {
                        let name = row.with(|r| r.name.clone());
                        SharedString::from(ctx_t.tr_object("a11y.delete", &name))
                    }))
                })
                .disabled(busy_memo)
                .on_press(move || {
                    ctx_del_cmd.dispatch(UiCommand::Group("request-delete", id_for_del.clone()));
                });

            Card::new()
                .test_id(card_id)
                .with_style(|v| v.flex_row().items_center().gap(rems(0.75)))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(rems(0.3125))
                        .child(
                            text(move || SharedString::from(row.with(|r| r.name.clone())))
                                .text_size(BODY_SMALL)
                                .text_color(adaptive_color(|p| p.foreground))
                                .truncate(),
                        )
                        .child(
                            text(move || summary_memo.get())
                                .text_size(DESCRIPTION_COMPACT)
                                .text_color(adaptive_color(|p| p.muted_foreground))
                                .truncate(),
                        ),
                )
                .child(
                    text(move || SharedString::from(row.with(|r| r.count_label.clone())))
                        .flex_shrink_0()
                        .text_size(DESCRIPTION)
                        .text_color(adaptive_color(|p| p.muted_foreground)),
                )
                .child(edit_button)
                .child(delete_button)
        },
    ));

    view()
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .gap(rems(1.0))
        .child(when(has_error, move || {
            ActionAlert::error(move || SharedString::from(ui.with(|u| u.groups.error.clone())))
                .test_id("groups-error")
        }))
        .child(
            PageScroll::new()
                .padding(px(0.0))
                .gap(rems(0.5))
                .test_id("groups")
                .child(rows),
        )
        .into_element()
}

pub(super) fn reactive_tooltip(content: impl IntoReactive<SharedString>) -> TooltipElement {
    tooltip()
        .px(rems(0.5))
        .py(rems(0.25))
        .rounded(px(RADIUS_SM_PT))
        .bg(adaptive_color(|p| p.popover))
        .border_1()
        .border_color(adaptive_color(|p| p.border))
        .shadow_md()
        .child(
            text(content)
                .text_size(DESCRIPTION_COMPACT)
                .text_color(adaptive_color(|p| p.popover_foreground)),
        )
}
