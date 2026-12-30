pub mod dialog;
pub mod editor;

pub use dialog::group_delete_dialog_modal;

use crate::presenter::presentation::ForegroundAppGroupRow;
use nsh_base::button;
use nsh_core::{FadingEdge, prelude::*};
use taprelay_ui::{
    ActionAlert, Button, IconName, Palette, RADIUS_MD_PT, adaptive_color, empty_state, icon,
    taprelay_scrollbar_theme,
    typography::{BODY_SMALL, DESCRIPTION, DESCRIPTION_COMPACT, DESCRIPTION_SMALL},
};

use crate::ui::context::{UiCommand, UiContext};

const MASTER_WIDE_BREAKPOINT_PT: f32 = 980.0;

pub fn render_groups(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let viewport_width = ctx.viewport_width;
    let has_selection = computed(move || {
        ui.with(|u| !u.groups.selected_id.is_empty() && !u.groups.groups.is_empty())
    });
    let has_error = computed(move || ui.with(|u| !u.groups.error.is_empty()));
    let groups_memo = computed(move || ui.with(|u| u.groups.groups.clone()));
    let empty = computed(move || groups_memo.with(Vec::is_empty));

    let ctx_rows = ctx.clone();
    let ctx_empty_list = ctx.clone();
    let ctx_detail = ctx.clone();
    let ctx_empty_detail = ctx.clone();

    let master_pane = view()
        .w(move || {
            if viewport_width.get() >= MASTER_WIDE_BREAKPOINT_PT {
                rems(15.5)
            } else {
                rems(14.0)
            }
        })
        .h_full()
        .flex_shrink_0()
        .border_r_1()
        .border_color(adaptive_color(Palette::divider))
        .child(
            scroll()
                .test_id("groups")
                .flex_1()
                .w_full()
                .min_h(px(0.0))
                .fading_edge_length(|| FadingEdge::both(px(12.0)))
                .scrollbar(taprelay_scrollbar_theme(false))
                .child(
                    view()
                        .w_full()
                        .flex_grow(1.0)
                        .p(rems(0.5))
                        .gap(rems(0.1875))
                        .child(
                            when(empty, move || {
                                let ctx_inner = ctx_empty_list.clone();
                                empty_state().py(rems(2.0)).px(rems(0.75)).child(
                                    text(move || SharedString::from(ctx_inner.tr("groups.empty")))
                                        .test_id("groups-empty")
                                        .text_size(DESCRIPTION_SMALL)
                                        .text_color(adaptive_color(|p| p.muted_foreground)),
                                )
                            })
                            .otherwise(move || render_group_rows(&ctx_rows, groups_memo)),
                        ),
                ),
        );

    let detail_pane = view()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .min_h(px(0.0))
        .child(
            when(has_selection, move || {
                untracked(|| editor::render_group_detail(&ctx_detail))
            })
            .otherwise(move || {
                let ctx_title = ctx_empty_detail.clone();
                let ctx_hint = ctx_empty_detail.clone();
                let ctx_cta_lbl = ctx_empty_detail.clone();
                let ctx_cta_cmd = ctx_empty_detail.clone();
                let busy = computed(move || ui.with(|u| u.groups.busy));
                view()
                    .flex_1()
                    .w_full()
                    .h_full()
                    .min_h(px(0.0))
                    .p(rems(1.5))
                    .gap(rems(1.0))
                    .child(when(has_error, move || {
                        ActionAlert::error(move || {
                            SharedString::from(ui.with(|u| u.groups.error.clone()))
                        })
                        .test_id("groups-error")
                    }))
                    .child(
                        empty_state()
                            .px(rems(2.0))
                            .gap(rems(0.625))
                            .child(
                                icon(IconName::Folder)
                                    .size(rems(1.75))
                                    .color(adaptive_color(|p| p.muted_foreground)),
                            )
                            .child(
                                text(move || SharedString::from(ctx_title.tr("groups.empty")))
                                    .text_size(BODY_SMALL)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(adaptive_color(|p| p.foreground)),
                            )
                            .child(
                                text(move || SharedString::from(ctx_hint.tr("groups.empty_help")))
                                    .text_size(DESCRIPTION)
                                    .text_color(adaptive_color(|p| p.muted_foreground)),
                            )
                            .child(
                                view().pt(rems(0.5)).child(
                                    Button::primary()
                                        .icon(IconName::Plus)
                                        .icon_scale(0.875)
                                        .label(move || {
                                            SharedString::from(ctx_cta_lbl.tr("groups.new"))
                                        })
                                        .disabled(busy)
                                        .on_press(move || {
                                            ctx_cta_cmd
                                                .dispatch(UiCommand::Group("create", String::new()))
                                        }),
                                ),
                            ),
                    )
            }),
        );

    view()
        .flex_1()
        .w_full()
        .h_full()
        .min_h(px(0.0))
        .flex_row()
        .child(master_pane)
        .child(detail_pane)
        .into_element()
}

fn render_group_rows(ctx: &UiContext, groups_memo: Memo<Vec<ForegroundAppGroupRow>>) -> AnyElement {
    let ui = ctx.ui;
    let busy_memo = computed(move || ui.with(|u| u.groups.busy));
    let is_zh = computed(move || ui.with(|u| u.locale.starts_with("zh")));
    let ctx_row = ctx.clone();

    each(
        groups_memo,
        |row: &ForegroundAppGroupRow| row.id.clone(),
        move |row, _index| {
            let id = row.with_untracked(|r| r.id.clone());
            let card_id = format!("group-{id}");
            let edit_id = format!("group-edit-{id}");
            let edit_ref = element_ref();
            ctx_row.register_element(edit_id.clone(), edit_ref);

            let id_for_sel = id.clone();
            let is_selected = computed(move || ui.with(|u| u.groups.selected_id == id_for_sel));

            let apps_memo = computed(move || {
                row.with(|r| {
                    r.foreground_apps
                        .iter()
                        .take(4)
                        .map(|app| app.path.clone())
                        .collect::<Vec<_>>()
                })
            });

            let ctx_summary = ctx_row.clone();
            let summary_memo = computed(move || {
                let apps = row.with(|r| r.foreground_apps.clone());
                if apps.is_empty() {
                    return SharedString::from(ctx_summary.tr("groups.list_empty"));
                }
                let joined = apps
                    .iter()
                    .map(|app| {
                        ctx_summary
                            .foreground_app_name(&app.path, true)
                            .unwrap_or_else(|| friendly_stem(&app.name).to_owned())
                    })
                    .collect::<Vec<_>>()
                    .join(if is_zh.get() { "、" } else { ", " });
                if joined.is_empty() {
                    SharedString::from(ctx_summary.tr("groups.list_empty"))
                } else {
                    SharedString::from(joined)
                }
            });

            let live_name = computed(move || {
                if is_selected.get() {
                    let draft = ui.with(|u| u.groups.selected_name.clone());
                    if !draft.trim().is_empty() {
                        return SharedString::from(draft);
                    }
                }
                SharedString::from(row.with(|r| r.name.clone()))
            });

            let duration = move || if reduce_motion() { 0.0_f32 } else { 120.0 };
            let ctx_edit_focus = ctx_row.clone();
            let ctx_select_cmd = ctx_row.clone();
            let edit_focus_id = edit_id.clone();
            let id_for_press = id;

            let icon_tile = render_group_icon_tile(&ctx_row, apps_memo, is_selected);

            let row_btn = button()
                .test_id(&edit_id)
                .element_ref(&edit_ref)
                .selected(is_selected)
                .accessibility_label(move || Some(live_name.get()))
                .disabled(busy_memo)
                .w_full()
                .flex_row()
                .items_center()
                .px(rems(0.625))
                .py(rems(0.5))
                .gap(rems(0.625))
                .rounded(px(RADIUS_MD_PT))
                .select_none()
                .bg(move || {
                    if is_selected.get() {
                        adaptive_color(|p| p.accent)
                    } else {
                        AdaptiveColor::TRANSPARENT
                    }
                })
                .hover(move |s| {
                    s.bg(move || {
                        if is_selected.get() {
                            adaptive_color(|p| p.accent)
                        } else {
                            adaptive_color(|p| p.foreground.opacity(0.05))
                        }
                    })
                })
                .active(|s| s.bg(adaptive_color(|p| p.foreground.opacity(0.09))))
                .transition_colors()
                .duration(duration)
                .focus_visible(|s| {
                    s.ring(px(2.0))
                        .ring_inset()
                        .ring_color(adaptive_color(|p| p.ring))
                })
                .on_layout(move |_: &Bounds<Points>| {
                    if ctx_edit_focus.take_pending_focus(&edit_focus_id) {
                        edit_ref.focus();
                    }
                })
                .on_press(move || {
                    ctx_select_cmd.dispatch(UiCommand::Group("select", id_for_press.clone()));
                })
                .child(icon_tile)
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(1.0))
                        .child(
                            text(live_name)
                                .text_size(BODY_SMALL)
                                .font_weight(FontWeight::MEDIUM)
                                .style_when(is_selected, |s| s.font_weight(FontWeight::SEMIBOLD))
                                .text_color(adaptive_color(|p| p.foreground))
                                .truncate(),
                        )
                        .child(
                            text(summary_memo)
                                .text_size(DESCRIPTION_COMPACT)
                                .text_color(adaptive_color(|p| p.muted_foreground))
                                .truncate(),
                        ),
                )
                .child(
                    text(move || SharedString::from(row.with(|r| r.count.to_string())))
                        .flex_shrink_0()
                        .text_size(DESCRIPTION_COMPACT)
                        .tabular_nums()
                        .text_color(adaptive_color(|p| p.muted_foreground)),
                );

            view().w_full().test_id(&card_id).child(row_btn)
        },
    )
    .into_element()
}

fn render_group_icon_tile(
    ctx: &UiContext,
    apps_memo: Memo<Vec<String>>,
    is_selected: Memo<bool>,
) -> View {
    let ctx_tile = ctx.clone();
    view()
        .size(rems(1.75))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_MD_PT))
        .bg(adaptive_color(|p| p.group_box))
        .border_1()
        .border_color(adaptive_color(Palette::card_border))
        .overflow_hidden()
        .child(dynamic(move || {
            let paths = apps_memo.get();
            let ctx = ctx_tile.clone();
            if paths.is_empty() {
                icon(IconName::Folder)
                    .size(rems(0.875))
                    .color(move || {
                        adaptive_color(|p| {
                            if is_selected.get() {
                                p.primary
                            } else {
                                p.muted_foreground
                            }
                        })
                    })
                    .into_element()
            } else if paths.len() == 1 {
                let path = paths[0].clone();
                let icon_src = computed({
                    let ctx = ctx.clone();
                    move || ctx.foreground_icon(&path)
                });
                dynamic(move || match icon_src.get() {
                    Some(src) => image(src)
                        .size(rems(1.125))
                        .pointer_events(PointerEvents::None)
                        .into_element(),
                    None => icon(IconName::AppWindow)
                        .size(rems(1.0))
                        .color(adaptive_color(|p| p.muted_foreground))
                        .into_element(),
                })
                .into_element()
            } else {
                let top = render_mini_icon_pair(&ctx, &paths, 0);
                let bottom = render_mini_icon_pair(&ctx, &paths, 2);
                view()
                    .w(px(22.0))
                    .h(px(22.0))
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(2.0))
                    .child(top)
                    .child(bottom)
                    .into_element()
            }
        }))
}

fn render_mini_icon_pair(ctx: &UiContext, paths: &[String], start: usize) -> View {
    let mut row = view()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(2.0));
    for offset in 0..2 {
        if let Some(path) = paths.get(start + offset).cloned() {
            let icon_src = computed({
                let ctx = ctx.clone();
                move || ctx.foreground_icon(&path)
            });
            row = row.child(
                view()
                    .size(px(10.0))
                    .items_center()
                    .justify_center()
                    .child(dynamic(move || match icon_src.get() {
                        Some(src) => image(src)
                            .size(px(10.0))
                            .pointer_events(PointerEvents::None)
                            .into_element(),
                        None => icon(IconName::AppWindow)
                            .size(px(10.0))
                            .color(adaptive_color(|p| p.muted_foreground))
                            .into_element(),
                    })),
            );
        }
    }
    row
}

fn friendly_stem(file_name: &str) -> &str {
    file_name
        .strip_suffix(".exe")
        .or_else(|| file_name.strip_suffix(".app"))
        .unwrap_or(file_name)
}
