use nsh_core::prelude::*;
use taprelay_ui::{
    ActionAlert, Button, ModalCard, adaptive_color, taprelay_scrollbar_theme,
    typography::BODY_SMALL,
};

use crate::ui::context::{UiCommand, UiContext};

pub fn group_delete_dialog_modal(ctx: &UiContext) -> ModalCard {
    let ui = ctx.ui;
    let saving = computed(move || ui.with(|u| u.groups.saving));
    let not_saving = computed(move || !saving.get());
    let has_form_error = computed(move || ui.with(|u| !u.groups.form_error.is_empty()));

    let dialog_title = computed({
        let ctx = ctx.clone();
        move || {
            let name = ui.with(|u| {
                u.groups
                    .groups
                    .iter()
                    .find(|g| g.id == u.groups.delete_target_id)
                    .map(|g| g.name.clone())
                    .unwrap_or_else(|| u.groups.selected_name.clone())
            });
            SharedString::from(format!("{} — {}", ctx.tr("groups.delete"), name))
        }
    });

    let ctx_cancel_lbl = ctx.clone();
    let ctx_cancel_a11y = ctx.clone();
    let ctx_cancel_cmd = ctx.clone();
    let ctx_del_lbl = ctx.clone();
    let ctx_del_a11y = ctx.clone();
    let ctx_del_cmd = ctx.clone();
    let ctx_esc = ctx.clone();
    let ctx_scope = ctx.clone();

    let footer = view()
        .flex_row()
        .items_center()
        .justify_end()
        .gap(rems(0.5))
        .child(
            Button::secondary()
                .test_id("dialog-cancel")
                .label(move || SharedString::from(ctx_cancel_lbl.tr("common.cancel")))
                .optional_accessibility_label(move || {
                    Some(SharedString::from(ctx_cancel_a11y.tr("common.cancel")))
                })
                .disabled(saving)
                .on_press(move || {
                    ctx_cancel_cmd.dispatch(UiCommand::Group("cancel", String::new()));
                }),
        )
        .child(
            Button::danger()
                .test_id("dialog-delete")
                .label(move || {
                    let key = if saving.get() {
                        "common.saving"
                    } else {
                        "groups.delete_confirm"
                    };
                    SharedString::from(ctx_del_lbl.tr(key))
                })
                .optional_accessibility_label(move || {
                    let key = if saving.get() {
                        "common.saving"
                    } else {
                        "groups.delete_confirm"
                    };
                    Some(SharedString::from(ctx_del_a11y.tr(key)))
                })
                .disabled(saving)
                .on_press(move || {
                    ctx_del_cmd.dispatch(UiCommand::Group("delete", String::new()));
                }),
        );

    ModalCard::new()
        .test_id("group-delete-dialog")
        .alert_dialog()
        .width(rems(32.0))
        .title(move || dialog_title.get())
        .description(move || SharedString::from(ctx_scope.tr("groups.delete_warning")))
        .accessibility_label(move || dialog_title.get())
        .close_on_backdrop_press(false)
        .close_on_escape(not_saving)
        .on_cancel(move || {
            if !ctx_esc.ui.with_untracked(|u| u.groups.saving) {
                ctx_esc.dispatch(UiCommand::Group("cancel", String::new()));
            }
        })
        .child(
            view()
                .w_full()
                .gap(rems(0.75))
                .child(
                    scroll()
                        .w_full()
                        .max_h(move || px(window().height.0 * 0.35))
                        .scrollbar(taprelay_scrollbar_theme(false))
                        .child(
                            view().w_full().pr(rems(0.75)).child(
                                text(move || {
                                    SharedString::from(
                                        ui.with(|u| u.groups.deletion_warning.clone()),
                                    )
                                })
                                .test_id("group-delete-effects")
                                .text_size(BODY_SMALL)
                                .line_height(nsh_core::LineHeight::Multiple(1.6))
                                .text_color(adaptive_color(|p| p.foreground)),
                            ),
                        ),
                )
                .child(when(has_form_error, move || {
                    ActionAlert::error(move || {
                        SharedString::from(ui.with(|u| u.groups.form_error.clone()))
                    })
                    .test_id("group-delete-error")
                })),
        )
        .footer(footer)
}
