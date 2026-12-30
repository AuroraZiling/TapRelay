use taprelay_ui::{Button, IconName, ModalCard, nsh_core::prelude::*};

use crate::ui::context::{Editor, UiCommand, UiContext};

pub(super) fn modal(ctx: &UiContext, editor: Editor) -> ModalCard {
    let ui = ctx.ui;
    let saving = computed(move || ui.with(|p| p.mapping.saving || p.groups.saving));
    let (id, title) = match editor {
        Editor::Mapping => ("mapping-leave-dialog", "mappings.save_changes"),
        Editor::Group => ("group-leave-dialog", "groups.save_changes"),
    };
    let command = move |action| match editor {
        Editor::Mapping => UiCommand::Mapping(action, String::new()),
        Editor::Group => UiCommand::Group(action, String::new()),
    };

    let ctx_keep_lbl = ctx.clone();
    let keep_label = computed(move || SharedString::from(ctx_keep_lbl.tr("common.keep_editing")));
    let ctx_keep = ctx.clone();
    let cancel_btn = Button::secondary()
        .test_id("dialog-cancel")
        .label(keep_label)
        .optional_accessibility_label(move || Some(keep_label.get()))
        .disabled(saving)
        .on_press(move || {
            ctx_keep.dispatch(command("stay"));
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
            ctx_discard.dispatch(command("discard"));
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
            ctx_save.dispatch(command("save-leave"));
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
    let ctx_esc = ctx.clone();

    ModalCard::new()
        .test_id(id)
        .width(rems(28.0))
        .title(move || SharedString::from(ctx_title.tr(title)))
        .close_on_escape(move || !saving.get())
        .close_on_backdrop_press(false)
        .on_cancel(move || {
            ctx_esc.dispatch(command("stay"));
        })
        .footer(footer)
}
