use crate::presenter::{
    controller::Controller,
    presentation::{Presentation, updates::UpdateStatus},
};
use nsh_core::prelude::*;
use taprelay_ui::ModalCard;

mod leave;

use super::{
    context::{Editor, UiContext},
    pages,
};

pub(crate) fn compute_active_dialog(ui: &Presentation, controller: &Controller) -> u8 {
    if ui.mapping.leave_open {
        1
    } else if ui.groups.leave_open {
        4
    } else if ui.groups.confirming_delete {
        2
    } else if ui.update_dialog_open
        && ui.update_offer.is_some()
        && !controller.hidden
        && (ui.mode == 2
            || ui.update_status.committing()
            || matches!(
                ui.update_status,
                UpdateStatus::CheckFailed
                    | UpdateStatus::DownloadFailed
                    | UpdateStatus::ApplyFailed
            ))
        && Editor::visible(ui).is_none()
        && !controller.recording()
    {
        3
    } else {
        0
    }
}

pub fn render_active_dialog(ctx: &UiContext) -> AnyElement {
    let ctx = ctx.clone();
    let active = ctx.active_dialog;
    let is_open = computed(move || active.get() != 0);

    ModalCard::host(is_open, move || {
        let ctx = ctx.clone();
        dynamic(move || {
            let which = active.get();
            let ctx = ctx.clone();
            untracked(move || match which {
                1 => leave::modal(&ctx, Editor::Mapping).into_element(),
                4 => leave::modal(&ctx, Editor::Group).into_element(),
                2 => pages::groups::group_delete_dialog_modal(&ctx).into_element(),
                3 => pages::settings::updates::release_dialog_modal(&ctx).into_element(),
                _ => view().hidden().into_element(),
            })
        })
    })
    .into_element()
}
