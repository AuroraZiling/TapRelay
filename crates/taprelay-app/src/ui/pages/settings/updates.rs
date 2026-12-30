use crate::{
    presenter::{
        action::Action,
        presentation::updates::{UpdateOffer, UpdateStatus, download_size},
    },
    updates::NoteKind,
};
use nsh_base::progress;
use nsh_core::{LineHeight, prelude::*};
use taprelay_ui::{
    ActionAlert, Button, ModalCard, Palette, adaptive_color, taprelay_scrollbar_theme,
    typography::{BODY_SMALL, DESCRIPTION, DESCRIPTION_SMALL},
};

use super::{setting_row, setting_toggle_row};
use crate::ui::context::{UiCommand, UiContext};

fn update_setting_row(row: AnyElement) -> AnyElement {
    view()
        .w_full()
        .min_h(rems(2.75))
        .px(rems(1.0))
        .py(rems(0.625))
        .justify_center()
        .transition_colors()
        .duration(120.0)
        .hover(|s| s.bg(adaptive_color(Palette::row_hover_bg)))
        .child(row)
        .into_element()
}

pub(super) fn render_update_settings(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let status = computed(move || ui.with(|u| u.update_status));
    let has_status = computed(move || status.get() != UpdateStatus::Idle);
    let is_available = computed(move || status.get() == UpdateStatus::Available);
    let status_text = computed({
        let ctx = ctx.clone();
        move || SharedString::from(update_status_text(&ctx))
    });
    let check_disabled = computed(move || {
        ui.with(|u| {
            u.update_status == UpdateStatus::Unsupported
                || u.update_status == UpdateStatus::Checking
                || u.update_status.committing()
        })
    });
    let auto_check_disabled =
        computed(move || ui.with(|u| u.update_status == UpdateStatus::Unsupported));

    let ctx_title = ctx.clone();
    let status_block = view()
        .gap(rems(0.125))
        .child(
            text(move || SharedString::from(ctx_title.tr("updates.title")))
                .text_size(BODY_SMALL)
                .line_height(LineHeight::Multiple(1.35))
                .text_color(adaptive_color(|p| p.foreground)),
        )
        .child(when(has_status, move || {
            view()
                .flex_row()
                .items_center()
                .gap(rems(0.375))
                .child(when(is_available, || {
                    view()
                        .size(rems(0.375))
                        .rounded_full()
                        .flex_shrink_0()
                        .bg(adaptive_color(|p| p.primary))
                }))
                .child(
                    text(move || status_text.get())
                        .test_id("update-status")
                        .role(AccessibilityRole::Status)
                        .label(move || status_text.get())
                        .text_size(DESCRIPTION_SMALL)
                        .line_height(LineHeight::Multiple(1.35))
                        .text_color(move || match status.get() {
                            UpdateStatus::Available => adaptive_color(|p| p.primary),
                            UpdateStatus::CheckFailed
                            | UpdateStatus::DownloadFailed
                            | UpdateStatus::ApplyFailed => adaptive_color(|p| p.danger),
                            _ => adaptive_color(|p| p.muted_foreground),
                        }),
                )
        }));

    let ctx_check_lbl = ctx.clone();
    let ctx_check_a11y = ctx.clone();
    let ctx_check_cmd = ctx.clone();
    let check_button = dynamic(move || {
        let ctx_lbl = ctx_check_lbl.clone();
        let ctx_a11y = ctx_check_a11y.clone();
        let ctx_cmd = ctx_check_cmd.clone();
        let button = if is_available.get() {
            Button::soft_primary()
        } else {
            Button::secondary()
        };
        button
            .small()
            .test_id("check-updates")
            .label(move || SharedString::from(ctx_lbl.tr("updates.check")))
            .optional_accessibility_label(move || {
                Some(SharedString::from(ctx_a11y.tr("updates.check")))
            })
            .disabled(check_disabled)
            .on_press(move || {
                ctx_cmd.dispatch(UiCommand::App(Action::CheckUpdates, String::new()));
            })
    });

    view()
        .w_full()
        .child(update_setting_row(setting_row(
            "about-updates",
            status_block,
            view().flex_shrink_0().child(check_button),
        )))
        .child(
            view().w_full().px(rems(1.0)).child(
                view()
                    .w_full()
                    .h(px(1.0))
                    .bg(adaptive_color(Palette::divider)),
            ),
        )
        .child(update_setting_row(setting_toggle_row(
            ctx,
            "auto-check-updates",
            "updates.auto_check",
            None,
            move || ui.with(|u| u.auto_check_updates),
            auto_check_disabled,
            Action::SetAutoCheckUpdates,
        )))
        .into_element()
}

pub fn release_dialog_modal(ctx: &UiContext) -> ModalCard {
    let ui = ctx.ui;
    let committing = computed(move || ui.with(|u| u.update_status.committing()));
    let not_committing = computed(move || !committing.get());
    let is_preparing = computed(move || ui.with(|u| u.update_status == UpdateStatus::Preparing));
    let is_downloading =
        computed(move || ui.with(|u| matches!(u.update_status, UpdateStatus::Downloading(_))));
    let is_applying = computed(move || ui.with(|u| u.update_status == UpdateStatus::Applying));
    let is_failed = computed(move || {
        ui.with(|u| {
            matches!(
                u.update_status,
                UpdateStatus::CheckFailed
                    | UpdateStatus::ApplyFailed
                    | UpdateStatus::DownloadFailed
            )
        })
    });
    let status_text = computed({
        let ctx = ctx.clone();
        move || SharedString::from(update_status_text(&ctx))
    });
    let installed_bytes = computed(move || {
        ui.with(|u| {
            u.update_offer
                .as_ref()
                .and_then(|o| o.installed_package_bytes)
        })
    });
    let has_installed_bytes = computed(move || installed_bytes.get().is_some());
    let is_portable =
        computed(move || ui.with(|u| u.update_offer.as_ref().is_some_and(|o| o.portable)));

    let dialog_title = computed({
        let ctx = ctx.clone();
        move || {
            let tag = ui.with(|u| {
                u.update_offer
                    .as_ref()
                    .map(|o| o.tag.clone())
                    .unwrap_or_default()
            });
            SharedString::from(ctx.tr_object("updates.dialog_title", &tag))
        }
    });

    let ctx_notes_region = ctx.clone();
    let pre_commit_content = when(not_committing, move || {
        let ctx_size_txt = ctx_notes_region.clone();
        let ctx_size_lbl = ctx_notes_region.clone();
        let ctx_notes = ctx_notes_region.clone();
        view()
            .w_full()
            .gap(rems(0.5))
            .child(when(has_installed_bytes, move || {
                let ctx_t = ctx_size_txt.clone();
                let ctx_l = ctx_size_lbl.clone();
                text(move || {
                    let bytes = installed_bytes.get().unwrap_or(0);
                    SharedString::from(
                        ctx_t.tr_object("updates.download_size", &download_size(bytes)),
                    )
                })
                .test_id("update-download-size")
                .label(move || {
                    let bytes = installed_bytes.get().unwrap_or(0);
                    SharedString::from(
                        ctx_l.tr_object("updates.download_size", &download_size(bytes)),
                    )
                })
                .text_size(DESCRIPTION)
                .text_color(adaptive_color(|p| p.muted_foreground))
            }))
            .child(render_release_notes(&ctx_notes))
    });

    let preparing_content = when(is_preparing, move || {
        text(move || status_text.get())
            .test_id("update-preparing-label")
            .role(AccessibilityRole::Status)
            .label(move || status_text.get())
            .text_size(BODY_SMALL)
            .text_color(adaptive_color(|p| p.foreground))
    });

    let ctx_prog_lbl = ctx.clone();
    let downloading_content = when(is_downloading, move || {
        let ctx_p = ctx_prog_lbl.clone();
        view()
            .w_full()
            .gap(rems(0.375))
            .child(
                text(move || status_text.get())
                    .test_id("update-progress-label")
                    .role(AccessibilityRole::Status)
                    .label(move || status_text.get())
                    .text_size(BODY_SMALL)
                    .text_color(adaptive_color(|p| p.foreground)),
            )
            .child(
                progress()
                    .test_id("update-progress")
                    .value(move || match ui.with(|u| u.update_status) {
                        UpdateStatus::Downloading(pct) => f32::from(pct),
                        _ => 0.0,
                    })
                    .accessibility_label(move || {
                        Some(SharedString::from(ctx_p.tr("updates.download_progress")))
                    })
                    .w_full()
                    .track_style(|s| {
                        s.w_full()
                            .h(px(6.0))
                            .rounded_full()
                            .overflow_hidden()
                            .bg(adaptive_color(|p| p.muted))
                    })
                    .indicator_style(|s| {
                        s.h_full()
                            .rounded_full()
                            .bg(adaptive_color(|p| p.primary))
                            .transition_all()
                            .duration(150.0)
                    }),
            )
    });

    let applying_content = when(is_applying, move || {
        text(move || status_text.get())
            .test_id("update-applying-label")
            .role(AccessibilityRole::Status)
            .label(move || status_text.get())
            .text_size(BODY_SMALL)
            .text_color(adaptive_color(|p| p.foreground))
    });

    let failed_content = when(is_failed, move || {
        ActionAlert::error(move || status_text.get()).test_id("update-error")
    });

    let ctx_footer = ctx.clone();
    let footer_actions = when(not_committing, move || {
        let ctx_skip_lbl = ctx_footer.clone();
        let ctx_skip_a11y = ctx_footer.clone();
        let ctx_skip_cmd = ctx_footer.clone();
        let ctx_later_lbl = ctx_footer.clone();
        let ctx_later_a11y = ctx_footer.clone();
        let ctx_later_cmd = ctx_footer.clone();
        let ctx_acc_lbl = ctx_footer.clone();
        let ctx_acc_a11y = ctx_footer.clone();
        let ctx_acc_cmd = ctx_footer.clone();

        view()
            .w_full()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(rems(0.5))
            .flex_wrap()
            .child(
                Button::ghost()
                    .test_id("update-skip")
                    .label(move || SharedString::from(ctx_skip_lbl.tr("updates.skip")))
                    .optional_accessibility_label(move || {
                        Some(SharedString::from(ctx_skip_a11y.tr("updates.skip")))
                    })
                    .on_press(move || {
                        ctx_skip_cmd.dispatch(UiCommand::App(Action::SkipUpdate, String::new()));
                    }),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_end()
                    .gap(rems(0.5))
                    .flex_wrap()
                    .child(
                        Button::secondary()
                            .test_id("update-later")
                            .label(move || SharedString::from(ctx_later_lbl.tr("updates.later")))
                            .optional_accessibility_label(move || {
                                Some(SharedString::from(ctx_later_a11y.tr("updates.later")))
                            })
                            .on_press(move || {
                                ctx_later_cmd.dispatch(UiCommand::App(
                                    Action::RemindUpdateLater,
                                    String::new(),
                                ));
                            }),
                    )
                    .child(
                        Button::primary()
                            .test_id("update-accept")
                            .label(move || {
                                let key = if is_portable.get() {
                                    "updates.portable"
                                } else {
                                    "updates.install"
                                };
                                SharedString::from(ctx_acc_lbl.tr(key))
                            })
                            .optional_accessibility_label(move || {
                                let key = if is_portable.get() {
                                    "updates.portable"
                                } else {
                                    "updates.install"
                                };
                                Some(SharedString::from(ctx_acc_a11y.tr(key)))
                            })
                            .on_press(move || {
                                ctx_acc_cmd
                                    .dispatch(UiCommand::App(Action::AcceptUpdate, String::new()));
                            }),
                    ),
            )
    });

    let ctx_cancel = ctx.clone();
    ModalCard::new()
        .test_id("release-dialog")
        .width(move || {
            if committing.get() {
                Length::from(rems(28.0))
            } else {
                Length::from(rems(35.0))
            }
        })
        .title(move || dialog_title.get())
        .accessibility_label(move || dialog_title.get())
        .close_on_backdrop_press(false)
        .close_on_escape(not_committing)
        .on_cancel(move || {
            if !ctx_cancel
                .ui
                .with_untracked(|u| u.update_status.committing())
            {
                ctx_cancel.dispatch(UiCommand::App(Action::RemindUpdateLater, String::new()));
            }
        })
        .child(
            view()
                .w_full()
                .gap(rems(0.5))
                .child(pre_commit_content)
                .child(preparing_content)
                .child(downloading_content)
                .child(applying_content)
                .child(failed_content),
        )
        .child(footer_actions)
}

fn render_release_notes(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let notes_snapshot = computed(move || {
        ui.with(|u| {
            let Some(offer) = &u.update_offer else {
                return (None, false, String::new());
            };
            (offer.notes.clone(), offer.notes_loading, u.locale.clone())
        })
    });

    let ctx = ctx.clone();
    dynamic(move || {
        let (notes_arc, notes_loading, locale) = notes_snapshot.get();
        let ctx_inner = ctx.clone();
        untracked(move || {
            let localized = notes_arc
                .as_ref()
                .map(|notes| {
                    if locale.starts_with("zh") {
                        &notes.zh
                    } else {
                        &notes.en
                    }
                })
                .filter(|n| !n.blocks.is_empty());

            let mut body = view().w_full().min_w(px(0.0)).gap(rems(0.5));

            if let Some(notes) = localized {
                if notes.fallback {
                    let ctx_orig = ctx_inner.clone();
                    body = body.child(
                        text(move || SharedString::from(ctx_orig.tr("updates.notes_original")))
                            .text_size(DESCRIPTION)
                            .text_color(adaptive_color(|p| p.muted_foreground)),
                    );
                }

                let mut blocks = view().w_full().pr(rems(0.75)).gap(rems(0.5));
                for (ix, block) in notes.blocks.iter().enumerate() {
                    let note_id = format!("release-note-{ix}");
                    let content_str = SharedString::from(block.text.clone());
                    let item = match block.kind {
                        NoteKind::Paragraph => text(content_str.clone())
                            .test_id(&note_id)
                            .label(content_str)
                            .min_w(px(0.0))
                            .text_size(BODY_SMALL)
                            .text_color(adaptive_color(|p| p.foreground))
                            .into_element(),
                        NoteKind::Bullet => view()
                            .w_full()
                            .flex_row()
                            .items_start()
                            .gap(rems(0.5))
                            .child(
                                text("•")
                                    .text_size(BODY_SMALL)
                                    .text_color(adaptive_color(|p| p.muted_foreground)),
                            )
                            .child(
                                text(content_str.clone())
                                    .test_id(&note_id)
                                    .label(content_str)
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_size(BODY_SMALL)
                                    .text_color(adaptive_color(|p| p.foreground)),
                            )
                            .into_element(),
                        NoteKind::Added
                        | NoteKind::Improved
                        | NoteKind::Fixed
                        | NoteKind::Heading => text(content_str.clone())
                            .test_id(&note_id)
                            .label(content_str)
                            .role(AccessibilityRole::Header)
                            .accessibility_level(3u32)
                            .min_w(px(0.0))
                            .text_size(BODY_SMALL)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(adaptive_color(|p| p.foreground))
                            .when(ix > 0, |t| t.mt(rems(0.25)))
                            .into_element(),
                    };
                    blocks = blocks.child(item);
                }

                body = body.child(
                    scroll()
                        .test_id("release-notes")
                        .w_full()
                        .max_h(move || px((window().height.0 * 0.43).max(120.0)))
                        .scrollbar(taprelay_scrollbar_theme(false))
                        .child(blocks),
                );
            } else if notes_loading {
                let ctx_load_txt = ctx_inner.clone();
                let ctx_load_lbl = ctx_inner;
                body = body.child(
                    text(move || SharedString::from(ctx_load_txt.tr("updates.notes_loading")))
                        .test_id("release-notes-loading")
                        .role(AccessibilityRole::Status)
                        .label(move || SharedString::from(ctx_load_lbl.tr("updates.notes_loading")))
                        .text_size(DESCRIPTION)
                        .text_color(adaptive_color(|p| p.muted_foreground)),
                );
            } else {
                let ctx_link_lbl = ctx_inner.clone();
                let ctx_link_a11y = ctx_inner.clone();
                let ctx_link_cmd = ctx_inner;
                body = body.child(
                    view().self_start().child(
                        Button::link()
                            .test_id("update-release-link")
                            .role(AccessibilityRole::Link)
                            .label(move || {
                                SharedString::from(ctx_link_lbl.tr("updates.release_link"))
                            })
                            .optional_accessibility_label(move || {
                                Some(SharedString::from(ctx_link_a11y.tr("updates.release_link")))
                            })
                            .on_press(move || {
                                ctx_link_cmd.dispatch(UiCommand::App(
                                    Action::UpdateReleaseNotes,
                                    String::new(),
                                ));
                            }),
                    ),
                );
            }

            body.into_element()
        })
    })
}

fn update_status_text(ctx: &UiContext) -> String {
    let (status, offer_tag) = ctx.ui.with(|u| {
        (
            u.update_status,
            u.update_offer
                .as_ref()
                .map(|offer: &UpdateOffer| offer.tag.clone()),
        )
    });
    let key = match status {
        UpdateStatus::Idle => "updates.title",
        UpdateStatus::Checking => "updates.checking",
        UpdateStatus::Preparing => "updates.preparing",
        UpdateStatus::Current => "updates.current",
        UpdateStatus::Available => "updates.available",
        UpdateStatus::CheckFailed => "updates.check_failed",
        UpdateStatus::DownloadFailed => "updates.download_failed",
        UpdateStatus::ApplyFailed => "updates.apply_failed",
        UpdateStatus::Unsupported => "updates.unsupported",
        UpdateStatus::Applying => "updates.applying",
        UpdateStatus::Downloading(value) => {
            return ctx.tr_object("updates.downloading", &value.to_string());
        }
    };
    if status == UpdateStatus::Available
        && let Some(tag) = offer_tag
    {
        ctx.tr_object(key, &tag)
    } else {
        ctx.tr(key)
    }
}
