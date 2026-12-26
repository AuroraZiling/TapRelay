use taprelay_ui::{Button, IconName, ModalCard, nsh_core::prelude::*};

use crate::ui::context::{UiCommand, UiContext};

pub fn mapping_leave_dialog_modal(ctx: &UiContext) -> ModalCard {
    let ui = ctx.ui;
    let saving = computed(move || ui.with(|p| p.mapping.saving));

    let ctx_keep_lbl = ctx.clone();
    let keep_label = computed(move || SharedString::from(ctx_keep_lbl.tr("common.keep_editing")));
    let ctx_keep = ctx.clone();
    let cancel_btn = Button::secondary()
        .test_id("dialog-cancel")
        .label(keep_label)
        .optional_accessibility_label(move || Some(keep_label.get()))
        .disabled(saving)
        .on_press(move || {
            ctx_keep.dispatch(UiCommand::Mapping("stay", String::new()));
        });

    let ctx_discard_lbl = ctx.clone();
    let discard_label =
        computed(move || SharedString::from(ctx_discard_lbl.tr("common.discard_changes")));
    let ctx_discard = ctx.clone();
    let discard_btn = Button::secondary()
        .test_id("dialog-discard")
        .label(discard_label)
        .optional_accessibility_label(move || Some(discard_label.get()))
        .disabled(saving)
        .on_press(move || {
            ctx_discard.dispatch(UiCommand::Mapping("discard", String::new()));
        });

    let ctx_save_lbl = ctx.clone();
    let save_label = computed(move || SharedString::from(ctx_save_lbl.tr("common.save")));
    let ctx_save = ctx.clone();
    let save_btn = Button::primary()
        .test_id("dialog-save")
        .icon(IconName::Save)
        .label(save_label)
        .optional_accessibility_label(move || Some(save_label.get()))
        .disabled(saving)
        .on_press(move || {
            ctx_save.dispatch(UiCommand::Mapping("save-leave", String::new()));
        });

    let footer = view()
        .flex_row()
        .items_center()
        .justify_end()
        .gap(rems(0.5))
        .child(cancel_btn)
        .child(discard_btn)
        .child(save_btn);

    let ctx_title = ctx.clone();
    let ctx_desc = ctx.clone();
    let ctx_esc = ctx.clone();

    ModalCard::new()
        .test_id("mapping-leave-dialog")
        .width(rems(28.0))
        .title(move || SharedString::from(ctx_title.tr("common.save_changes")))
        .description(move || SharedString::from(ctx_desc.tr("mappings.unsaved_help")))
        .close_on_escape(move || !saving.get())
        .close_on_backdrop_press(false)
        .on_cancel(move || {
            ctx_esc.dispatch(UiCommand::Mapping("stay", String::new()));
        })
        .footer(footer)
}
