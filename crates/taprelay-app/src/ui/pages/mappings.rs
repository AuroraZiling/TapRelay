pub mod editor;

use crate::presenter::presentation::MappingRow;
use taprelay_ui::{
    ActionAlert, Button, Card, IconName, PageScroll, TooltipGroup, adaptive_color, empty_state,
    icon, keycaps,
    nsh_core::{FadingEdge, prelude::*},
    reactive_tooltip,
    typography::{BODY_SMALL, DESCRIPTION, DESCRIPTION_SMALL},
};

use crate::ui::{
    context::{UiCommand, UiContext},
    pages::bindings::styled_switch,
};

const INPUT_KEYS_MAX_WIDTH_REMS: f32 = 11.0;
const ACTIONS_COL_WIDTH_REMS: f32 = 4.5;

pub fn render_mappings(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let editor_open = computed(move || ui.with(|p| p.mapping.editor));
    let ctx_editor = ctx.clone();
    let ctx_list = ctx.clone();

    view()
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .child(
            when(editor_open, move || {
                editor::render_mapping_editor(&ctx_editor)
            })
            .otherwise(move || render_mappings_list(&ctx_list)),
        )
        .into_element()
}

fn render_mappings_list(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let mapping_error = computed(move || ui.with(|p| p.mapping.error.clone()));
    let has_error = computed(move || !mapping_error.with(String::is_empty));
    let rows_memo = computed(move || ui.with(|p| p.mapping.rows.clone()));
    let is_empty = computed(move || rows_memo.with(Vec::is_empty));

    let ctx_empty = ctx.clone();
    let ctx_table = ctx.clone();

    view()
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .gap(rems(1.0))
        .child(when(has_error, move || {
            view().w_full().px(rems(1.5)).pt(rems(1.25)).child(
                ActionAlert::error(move || SharedString::from(mapping_error.get()))
                    .test_id("mappings-error"),
            )
        }))
        .child(
            when(is_empty, move || {
                let ctx_inner = ctx_empty.clone();
                empty_state().px(rems(1.5)).py(rems(1.25)).child(
                    text(move || SharedString::from(ctx_inner.tr("mappings.empty")))
                        .test_id("mappings-empty")
                        .text_size(DESCRIPTION)
                        .text_color(adaptive_color(|p| p.muted_foreground)),
                )
            })
            .otherwise(move || render_mappings_table(&ctx_table, rows_memo)),
        )
        .into_element()
}

fn render_mappings_table(ctx: &UiContext, rows_memo: Memo<Vec<MappingRow>>) -> AnyElement {
    let ctx_h1 = ctx.clone();
    let ctx_h2 = ctx.clone();
    let ctx_h3 = ctx.clone();
    let ctx_h4 = ctx.clone();
    let ctx_h5 = ctx.clone();

    let header = view()
        .w_full()
        .flex_row()
        .items_center()
        .h(rems(1.75))
        .px(rems(1.0))
        .gap(rems(1.0))
        .child(
            caption(move || SharedString::from(ctx_h1.tr("common.enabled")))
                .w(rems(2.25))
                .flex_shrink_0(),
        )
        .child(
            caption(move || SharedString::from(ctx_h2.tr("common.description")))
                .w(rems(10.0))
                .flex_shrink_0(),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap(rems(0.75))
                .child(
                    caption(move || SharedString::from(ctx_h3.tr("mappings.input")))
                        .flex_1()
                        .min_w(px(0.0))
                        .max_w(rems(INPUT_KEYS_MAX_WIDTH_REMS)),
                )
                .child(view().w(rems(1.0)).flex_shrink_0())
                .child(
                    caption(move || SharedString::from(ctx_h4.tr("mappings.output")))
                        .flex_1()
                        .min_w(px(0.0)),
                ),
        )
        .child(
            caption(move || SharedString::from(ctx_h5.tr("common.actions")))
                .w(rems(ACTIONS_COL_WIDTH_REMS))
                .flex_shrink_0(),
        );

    let ctx_rows = ctx.clone();
    let list_body = view()
        .w_full()
        .px(rems(1.5))
        .py(rems(1.25))
        .gap(rems(0.5))
        .child(header)
        .child(Card::new().padding(px(0.0)).gap(px(0.0)).child(each(
            rows_memo,
            |row: &MappingRow| row.id.clone(),
            move |row, index| {
                view()
                    .w_full()
                    .style_when(
                        move || index.get() > 0,
                        |s| s.border_t_1().border_color(adaptive_color(|p| p.border)),
                    )
                    .child(render_mapping_row(&ctx_rows, row))
            },
        )));

    PageScroll::new()
        .padding(px(0.0))
        .gap(rems(0.5))
        .fading_edge(FadingEdge {
            start: px(0.0),
            end: px(12.0),
        })
        .test_id("mappings")
        .child(list_body)
        .into_element()
}

fn render_mapping_row(ctx: &UiContext, row_sig: ReadSignal<MappingRow>) -> AnyElement {
    let row_id = row_sig.with_untracked(|r| r.id.clone());
    let ui = ctx.ui;
    let mapping_busy = computed(move || ui.with(|p| p.mapping.busy));

    let row_name = computed(move || row_sig.with(|r| r.name.clone()));
    let row_enabled = computed(move || row_sig.with(|r| r.enabled));
    let inputs = computed(move || row_sig.with(|r| r.input.clone()));
    let output = computed(move || row_sig.with(|r| r.output.clone()));
    let row_scope = computed(move || row_sig.with(|r| r.scope.clone()));

    let id_toggle = row_id.clone();
    let ctx_toggle = ctx.clone();
    let toggle_switch = view().w(rems(2.25)).flex_shrink_0().child(styled_switch(
        format!("mapping-toggle-{row_id}"),
        row_enabled,
        mapping_busy,
        move || Some(SharedString::from(row_name.get())),
        move |_| {
            ctx_toggle.dispatch(UiCommand::Mapping("toggle", id_toggle.clone()));
        },
    ));

    let ctx_scope = ctx.clone();
    let name_col = view()
        .w(rems(10.0))
        .flex_shrink_0()
        .gap(rems(0.125))
        .child(
            text(move || SharedString::from(row_name.get()))
                .text_size(BODY_SMALL)
                .text_color(adaptive_color(|p| p.foreground))
                .tooltip(reactive_tooltip(move || SharedString::from(row_name.get())))
                .truncate(),
        )
        .child(
            view()
                .test_id(&format!("mapping-scope-label-{row_id}"))
                .label(move || {
                    SharedString::from(ctx_scope.tr_object("a11y.scope", &row_scope.get()))
                })
                .tooltip(reactive_tooltip(move || {
                    SharedString::from(row_scope.get())
                }))
                .child(
                    caption(move || SharedString::from(row_scope.get()))
                        .text_size(DESCRIPTION_SMALL),
                ),
        );

    let summary_col = view()
        .test_id(&format!("mapping-keys-{row_id}"))
        .flex_1()
        .min_w(px(0.0))
        .child(dynamic(move || {
            let inputs = inputs.get();
            let output = output.get();
            let label = format!(
                "{} → {}",
                inputs
                    .iter()
                    .map(|keys| keys.join("+"))
                    .collect::<Vec<_>>()
                    .join(" / "),
                output.join("+")
            );
            key_flow(input_keys(inputs), keycaps(output)).label(SharedString::from(label))
        }));

    let tips = TooltipGroup::row();
    let edit_id = format!("mapping-edit-{row_id}");
    let edit_ref = element_ref();
    ctx.register_element(edit_id.clone(), edit_ref);

    let ctx_edit_lbl = ctx.clone();
    let edit_label =
        computed(move || SharedString::from(ctx_edit_lbl.tr_object("a11y.edit", &row_name.get())));
    let ctx_edit_focus = ctx.clone();
    let edit_focus_id = edit_id.clone();
    let id_for_edit = row_id.clone();
    let ctx_edit = ctx.clone();
    let edit_btn = Button::ghost()
        .element_ref(&edit_ref)
        .test_id(edit_id)
        .icon(IconName::Pencil)
        .optional_accessibility_label(move || Some(edit_label.get()))
        .grouped_tooltip(tips, edit_label)
        .disabled(mapping_busy)
        .with_style(move |b| {
            b.on_layout(move |_: &Bounds<Points>| {
                if ctx_edit_focus.take_pending_focus(&edit_focus_id) {
                    edit_ref.focus();
                }
            })
        })
        .on_press(move || {
            ctx_edit.dispatch(UiCommand::Mapping("edit", id_for_edit.clone()));
        });

    let ctx_del_lbl = ctx.clone();
    let delete_label =
        computed(move || SharedString::from(ctx_del_lbl.tr_object("a11y.delete", &row_name.get())));
    let id_for_del = row_id.clone();
    let ctx_del = ctx.clone();
    let delete_btn = Button::ghost()
        .test_id(format!("mapping-delete-{row_id}"))
        .icon(IconName::Trash)
        .optional_accessibility_label(move || Some(delete_label.get()))
        .disabled(mapping_busy)
        .on_press(move || {
            ctx_del.dispatch(UiCommand::Mapping("delete", id_for_del.clone()));
        })
        .grouped_tooltip(tips, delete_label);

    let actions_col = view()
        .flex_row()
        .items_center()
        .w(rems(ACTIONS_COL_WIDTH_REMS))
        .gap(rems(0.25))
        .flex_shrink_0()
        .child(edit_btn)
        .child(delete_btn);

    view()
        .test_id(&format!("mapping-{row_id}"))
        .w_full()
        .flex_row()
        .items_center()
        .min_w(px(0.0))
        .min_h(rems(3.75))
        .px(rems(1.0))
        .py(rems(0.625))
        .gap(rems(1.0))
        .child(toggle_switch)
        .child(name_col)
        .child(summary_col)
        .child(actions_col)
        .into_element()
}

fn input_keys(inputs: Vec<Vec<String>>) -> View {
    view()
        .w_full()
        .gap(rems(0.375))
        .children(inputs.into_iter().map(keycaps))
}

fn key_flow(inputs: impl IntoElement, output: impl IntoElement) -> View {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(0.75))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .max_w(rems(INPUT_KEYS_MAX_WIDTH_REMS))
                .child(inputs),
        )
        .child(
            icon(IconName::ArrowRight)
                .size(rems(1.0))
                .color(adaptive_color(|p| p.muted_foreground)),
        )
        .child(view().flex_1().min_w(px(0.0)).child(output))
}

fn caption(label: impl IntoReactive<SharedString>) -> Text {
    text(label)
        .text_size(DESCRIPTION)
        .text_color(adaptive_color(|p| p.muted_foreground))
        .truncate()
}
