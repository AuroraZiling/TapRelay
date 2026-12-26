use std::{cell::Cell, rc::Rc};

use crate::presenter::presentation::{ForegroundAppScopeOption, input::modifier_labels};
use taprelay_core::function::ModifierSet;
use taprelay_ui::{
    ActionAlert, Button, CaptureButton, Card, IconName, PageScroll, RADIUS_LG_PT, RADIUS_MD_PT,
    RADIUS_SM_PT, SearchableOption, SearchableSelect, adaptive_color, chevron_down,
    current_palette, icon, keycaps,
    nsh_base::{MenuPresentation, checkbox, input, menu, menu_item},
    nsh_core::prelude::*,
    typography::{BODY_SMALL, CONTROL, CONTROL_LINE_HEIGHT, CONTROL_SMALL, DESCRIPTION},
};

use crate::ui::{
    context::{UiCommand, UiContext},
    pages::bindings::clip_bounds_to_viewport,
};

pub fn render_mapping_editor(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let recording_any = ctx.recording;
    let saving = computed(move || ui.with(|p| p.mapping.saving));
    let busy =
        computed(move || ui.with(|p| p.mapping.busy || p.mapping.saving) || recording_any.get());

    let scroll_ref = element_ref();
    let scroll_viewport: Rc<Cell<Option<Bounds<Points>>>> = Rc::new(Cell::new(None));
    {
        let viewport = scroll_viewport.clone();
        nsh_core::element::watch_measure(
            move || scroll_ref.node(),
            move |m: &Measurement, _: Size<Points>| {
                viewport.set(Some(Bounds::new(m.page, m.frame.size)));
            },
        );
    }

    let has_preview = computed(move || {
        ui.with(|p| {
            let m = &p.mapping;
            !m.inputs.is_empty()
                || !m.selected_output.value.is_empty()
                || m.capture_slot == 2
                || m.ctrl
                || m.shift
                || m.alt
                || m.meta
        })
    });
    let preview_ctx = ctx.clone();
    let left_column = render_left_column(ctx, busy, scroll_viewport.clone());
    let right_column = render_right_column(ctx, busy, scroll_viewport);

    let columns = view()
        .w_full()
        .flex_row()
        .items_start()
        .gap(rems(1.5))
        .child(left_column)
        .child(right_column);

    let capture_error = computed(move || ui.with(|p| p.mapping.capture_error.clone()));
    let has_capture_error = computed(move || !capture_error.with(String::is_empty));
    let input_error = computed(move || ui.with(|p| p.mapping.input_error.clone()));
    let conflict_slot = computed(move || ui.with(|p| p.mapping.conflict_slot));
    let has_conflict = computed(move || !recording_any.get() && conflict_slot.get().is_some());
    let form_error = computed(move || ui.with(|p| p.mapping.error.clone()));
    let has_form_error =
        computed(move || !has_conflict.get() && !form_error.with(String::is_empty));

    let ctx_conflict_lbl = ctx.clone();
    let ctx_conflict_press = ctx.clone();
    let feedback = view()
        .flex_1()
        .min_w(px(0.0))
        .gap(rems(0.5))
        .child(when(has_capture_error, move || {
            ActionAlert::error(move || SharedString::from(capture_error.get()))
                .test_id("mapping-capture-error")
        }))
        .child(when(has_form_error, move || {
            ActionAlert::error(move || SharedString::from(form_error.get()))
                .test_id("mapping-form-error")
        }))
        .child(when(has_conflict, move || {
            ActionAlert::error(move || SharedString::from(input_error.get()))
                .test_id("mapping-input-error")
        }));

    let retry_ref = element_ref();
    ctx.register_element("mapping-conflict", retry_ref);
    let retry = when(has_conflict, move || {
        let ctx_lbl = ctx_conflict_lbl.clone();
        let ctx_press = ctx_conflict_press.clone();
        let label = computed(move || SharedString::from(ctx_lbl.tr("mappings.record_again")));
        Button::secondary()
            .test_id("mapping-conflict")
            .element_ref(&retry_ref)
            .label(label)
            .optional_accessibility_label(move || Some(label.get()))
            .disabled(busy)
            .on_press(move || {
                if let Some(slot) = conflict_slot.get_untracked() {
                    ctx_press.dispatch(UiCommand::Mapping("capture-input", slot.to_string()));
                }
            })
    });

    let ctx_save_lbl = ctx.clone();
    let save_label = computed(move || {
        SharedString::from(ctx_save_lbl.tr(if saving.get() {
            "common.saving"
        } else {
            "common.save"
        }))
    });
    let ctx_save = ctx.clone();
    let save_btn = Button::primary()
        .test_id("mapping-save")
        .icon(IconName::Save)
        .label(save_label)
        .optional_accessibility_label(move || Some(save_label.get()))
        .disabled(busy)
        .on_press(move || {
            ctx_save.dispatch(UiCommand::Mapping("save", String::new()));
        });

    let footer = view()
        .w_full()
        .flex_row()
        .justify_end()
        .items_center()
        .gap(rems(0.75))
        .flex_shrink_0()
        .child(feedback)
        .child(retry)
        .child(save_btn);

    view()
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .gap(rems(1.0))
        .child(
            PageScroll::new()
                .padding(rems(0.125))
                .gap(rems(1.0))
                .element_ref(&scroll_ref)
                .test_id("mapping-editor")
                .child(when(has_preview, move || render_preview(&preview_ctx)))
                .child(columns),
        )
        .child(footer)
        .into_element()
}

fn render_preview(ctx: &UiContext) -> Card {
    let ui = ctx.ui;
    let ctx_input = ctx.clone();
    let ctx_output = ctx.clone();
    let inputs = computed(move || ui.with(|p| p.mapping.inputs.clone()));
    let output = computed(move || {
        ui.with(|p| {
            let mapping = &p.mapping;
            let mut keys = if mapping.selected_output.is_mouse {
                Vec::new()
            } else {
                modifier_labels(ModifierSet {
                    ctrl: mapping.ctrl,
                    shift: mapping.shift,
                    alt: mapping.alt,
                    win: mapping.meta,
                })
            };
            if !mapping.selected_output.value.is_empty() {
                keys.push(mapping.selected_output.label.clone());
            }
            keys
        })
    });
    let recording_output = computed(move || ui.with(|p| p.mapping.capture_slot == 2));
    let capture_text = computed(move || ui.with(|p| p.mapping.capture_text.clone()));
    let input_preview = view()
        .test_id("mapping-input-preview")
        .w_full()
        .items_end()
        .child(dynamic(move || {
            let inputs = inputs.get();
            if inputs.is_empty() {
                super::caption(SharedString::from(ctx_input.tr("mappings.input"))).into_element()
            } else {
                super::input_keys(inputs).items_end().into_element()
            }
        }));
    let output_preview = view()
        .test_id("mapping-output-preview")
        .w_full()
        .items_start()
        .child(dynamic(move || {
            if recording_output.get() {
                let preview = ui.with(|u| u.capture_keys.clone());
                if !preview.is_empty() {
                    return keycaps(preview).into_element();
                }
                return field_title(SharedString::from(capture_text.get())).into_element();
            }
            let keys = output.get();
            if keys.is_empty() {
                super::caption(SharedString::from(ctx_output.tr("mappings.output"))).into_element()
            } else {
                keycaps(keys).into_element()
            }
        }));

    Card::new().padding(rems(1.0)).child(
        super::key_flow(input_preview, output_preview)
            .test_id("mapping-output-preview-text")
            .role(AccessibilityRole::Status),
    )
}

fn render_left_column(
    ctx: &UiContext,
    busy: Memo<bool>,
    scroll_viewport: Rc<Cell<Option<Bounds<Points>>>>,
) -> AnyElement {
    let ui = ctx.ui;

    let name_ref = element_ref();
    ctx.register_element("mapping-name-input", name_ref);
    ctx.register_element("mapping-name", name_ref);

    let draft_name = computed(move || ui.with(|p| p.mapping.name.clone()));
    let ctx_desc_lbl = ctx.clone();
    let ctx_input_a11y = ctx.clone();
    let ctx_placeholder = ctx.clone();
    let ctx_change = ctx.clone();
    let name_input = input()
        .element_ref(&name_ref)
        .test_id("mapping-name")
        .value(move || draft_name.get())
        .placeholder(move || ctx_placeholder.tr("mappings.name_example"))
        .placeholder_color(move || current_palette().muted_foreground)
        .caret_color(move || current_palette().primary)
        .selection_color(move || current_palette().selection)
        .label(move || SharedString::from(ctx_input_a11y.tr("common.description")))
        .disabled(busy)
        .on_change(move |val: &str| {
            ctx_change.dispatch(UiCommand::SetMappingDraftName(val.to_owned()));
        })
        .w_full()
        .h(rems(2.0))
        .px(rems(0.625))
        .rounded(px(RADIUS_MD_PT))
        .bg(adaptive_color(|p| p.group_box))
        .text_size(CONTROL_SMALL)
        .text_color(adaptive_color(|p| p.foreground))
        .border_1()
        .border_color(adaptive_color(|p| p.input))
        .focus(|s| {
            s.border_color(adaptive_color(|p| p.ring))
                .ring(px(2.0))
                .ring_color(adaptive_color(|p| p.ring))
        })
        .disabled_style(|s| s.opacity(0.5));

    let name_field = field_block(
        move || SharedString::from(ctx_desc_lbl.tr("common.description")),
        name_input,
    );

    let ctx_scope_title = ctx.clone();
    let scope_field = field_block(
        move || SharedString::from(ctx_scope_title.tr("common.effective_scope")),
        render_scope_dropdown(ctx, busy),
    );

    let ctx_input_title = ctx.clone();
    let input_field = field_block(
        move || SharedString::from(ctx_input_title.tr("mappings.input")),
        render_input_shortcuts(ctx, busy, scroll_viewport),
    );

    view()
        .test_id("mapping-input-column")
        .flex_1()
        .min_w(px(0.0))
        .gap(rems(1.0))
        .child(input_field)
        .child(scope_field)
        .child(name_field)
        .into_element()
}

fn render_scope_dropdown(ctx: &UiContext, busy: Memo<bool>) -> AnyElement {
    let ui = ctx.ui;
    let scope_label = computed(move || ui.with(|p| p.mapping.scope_label.clone()));
    let scopes_memo = computed(move || ui.with(|p| p.mapping.scopes.clone()));

    let ctx_a11y = ctx.clone();
    let trigger = Button::secondary()
        .test_id("mapping-scope-choice")
        .full_width()
        .justify_between()
        .disabled(busy)
        .optional_accessibility_label(move || {
            Some(SharedString::from(
                ctx_a11y.tr_object("a11y.scope", &scope_label.get()),
            ))
        })
        .child(
            text(move || SharedString::from(scope_label.get()))
                .flex_1()
                .text_size(CONTROL_SMALL)
                .line_height(CONTROL_LINE_HEIGHT)
                .font_weight(FontWeight::MEDIUM)
                .text_color(adaptive_color(|p| p.foreground))
                .truncate(),
        )
        .child(
            chevron_down()
                .xsmall()
                .color(adaptive_color(|p| p.muted_foreground)),
        );

    let ctx_items = ctx.clone();
    menu()
        .presentation(MenuPresentation::Popover)
        .placement(Placement::Bottom)
        .align(Align::Start)
        .offset(px(4.0))
        .popup_style(|s| {
            s.min_w(rems(14.0))
                .max_h(rems(16.0))
                .p(rems(0.25))
                .rounded(px(RADIUS_LG_PT))
                .bg(adaptive_color(|p| p.popover))
                .border_1()
                .border_color(adaptive_color(|p| p.border))
                .shadow_lg()
        })
        .trigger(trigger)
        .child(each(
            scopes_memo,
            |opt: &ForegroundAppScopeOption| opt.id.clone(),
            move |opt_sig, _idx| {
                let opt_id = opt_sig.with_untracked(|o| o.id.clone());
                let opt_name = computed(move || opt_sig.with(|o| o.name.clone()));
                let is_checked = computed(move || opt_sig.with(|o| o.checked));
                let ctx_sel = ctx_items.clone();
                let item_tid = if opt_id.is_empty() {
                    "mapping-scope-all".to_owned()
                } else {
                    format!("mapping-scope-{opt_id}")
                };

                menu_item()
                    .test_id(&item_tid)
                    .checked(move || Some(is_checked.get()))
                    .disabled(busy)
                    .accessibility_label(move || Some(SharedString::from(opt_name.get())))
                    .on_select(move || {
                        ctx_sel.dispatch(UiCommand::Mapping("scope", opt_id.clone()));
                    })
                    .indicator_style(|s| s.size(rems(0.875)).items_center().justify_center())
                    .indicator(when(is_checked, || {
                        icon(IconName::Check)
                            .small()
                            .color(adaptive_color(|p| p.primary))
                    }))
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.5))
                    .px(rems(0.5))
                    .py(rems(0.375))
                    .rounded(px(RADIUS_SM_PT))
                    .select_none()
                    .hover(|s| s.bg(adaptive_color(|p| p.accent)))
                    .focus(|s| s.bg(adaptive_color(|p| p.accent)))
                    .active(|s| s.bg(adaptive_color(|p| p.secondary_active)))
                    .disabled_style(|s| s.opacity(0.5))
                    .child(
                        text(move || SharedString::from(opt_name.get()))
                            .flex_1()
                            .text_size(CONTROL_SMALL)
                            .line_height(CONTROL_LINE_HEIGHT)
                            .text_color(adaptive_color(|p| p.popover_foreground))
                            .truncate(),
                    )
            },
        ))
        .into_element()
}

fn render_input_shortcuts(
    ctx: &UiContext,
    busy: Memo<bool>,
    scroll_viewport: Rc<Cell<Option<Bounds<Points>>>>,
) -> AnyElement {
    let ui = ctx.ui;
    let inputs = computed(move || ui.with(|p| p.mapping.inputs.clone()));
    let inputs_len = computed(move || inputs.with(Vec::len));
    let capture_slot = computed(move || ui.with(|p| p.mapping.capture_slot));
    let capture_text = computed(move || ui.with(|p| p.mapping.capture_text.clone()));

    let has_slot_0 = computed(move || inputs_len.get() >= 1);
    let has_slot_1 = computed(move || inputs_len.get() >= 2);
    let show_add = computed(move || inputs_len.get() < 2);

    let ctx_s0 = ctx.clone();
    let viewport_s0 = scroll_viewport.clone();
    let slot_0 = when(has_slot_0, move || {
        render_mapping_input_chip(
            &ctx_s0,
            0,
            inputs,
            busy,
            capture_slot,
            capture_text,
            viewport_s0.clone(),
        )
    });

    let ctx_s1 = ctx.clone();
    let viewport_s1 = scroll_viewport.clone();
    let slot_1 = when(has_slot_1, move || {
        render_mapping_input_chip(
            &ctx_s1,
            1,
            inputs,
            busy,
            capture_slot,
            capture_text,
            viewport_s1.clone(),
        )
    });

    let add_ref = element_ref();
    ctx.register_element("mapping-add-input", add_ref);
    let ctx_add = ctx.clone();
    let viewport_add = scroll_viewport.clone();
    let add_chip = when(show_add, move || {
        let is_recording = computed(move || capture_slot.get() == inputs_len.get() as i32);
        let ctx_lbl = ctx_add.clone();
        let display_label = computed(move || {
            SharedString::from(if is_recording.get() {
                capture_text.get()
            } else {
                ctx_lbl.tr("shortcuts.add")
            })
        });

        {
            let ctx_cleanup = ctx_add.clone();
            let was_recording = stored(false);
            effect(move || {
                let now = is_recording.get();
                let prev = was_recording.replace(now);
                if prev && !now && !ctx_cleanup.recording.get_untracked() {
                    ctx_cleanup.set_cancel_button_layout(None);
                }
            });
        }

        let ctx_a11y = ctx_add.clone();
        let ctx_cancel_a11y = ctx_add.clone();
        let ctx_press = ctx_add.clone();
        let ctx_cancel = ctx_add.clone();
        let ctx_kd = ctx_add.clone();
        let ctx_ku = ctx_add.clone();
        let ctx_layout = ctx_add.clone();
        let viewport_add_cb = viewport_add.clone();
        let cancel_tip = SharedString::from(ctx_add.tr("capture.cancel_shortcut"));

        CaptureButton::new(display_label)
            .keys(move || ui.with(|u| u.capture_keys.clone()))
            .width(Length::Auto)
            .recording(is_recording)
            .empty(move || !is_recording.get())
            .compact_add(move || inputs_len.get() > 0)
            .disabled(busy)
            .clearable(false)
            .accessibility_label(move || SharedString::from(ctx_a11y.tr("shortcuts.add")))
            .cancel_accessibility_label(move || {
                SharedString::from(ctx_cancel_a11y.tr("capture.cancel_shortcut"))
            })
            .cancel_tooltip(cancel_tip)
            .test_id("mapping-add-input")
            .element_ref(&add_ref)
            .cancel_test_id("mapping-cancel-capture")
            .on_press(move || {
                let slot = inputs_len.get_untracked();
                ctx_press.dispatch(UiCommand::Mapping("capture-input", slot.to_string()));
            })
            .on_cancel(move || {
                ctx_cancel.dispatch(UiCommand::Mapping("cancel-capture", String::new()));
            })
            .on_key_down(move |ev: &KeyEvent| {
                if is_recording.get_untracked() {
                    ctx_kd.handle_capture_key(&ev.key, true);
                }
            })
            .on_key_up(move |ev: &KeyEvent| {
                if is_recording.get_untracked() {
                    ctx_ku.handle_capture_key(&ev.key, false);
                }
            })
            .on_cancel_layout(move |bounds| {
                if is_recording.get_untracked() {
                    ctx_layout.set_cancel_button_layout(
                        bounds.and_then(|b| clip_bounds_to_viewport(b, viewport_add_cb.get())),
                    );
                } else if bounds.is_none() && !ctx_layout.recording.get_untracked() {
                    ctx_layout.set_cancel_button_layout(None);
                }
            })
    });

    let ctx_focus = ctx.clone();
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(rems(0.5))
        .on_layout(move |_: &Bounds<Points>| {
            if ctx_focus.take_pending_focus("mapping-add-input") {
                add_ref.focus();
            }
        })
        .child(slot_0)
        .child(slot_1)
        .child(add_chip)
        .into_element()
}

fn render_mapping_input_chip(
    ctx: &UiContext,
    slot_idx: usize,
    inputs: Memo<Vec<Vec<String>>>,
    busy: Memo<bool>,
    capture_slot: Memo<i32>,
    capture_text: Memo<String>,
    scroll_viewport: Rc<Cell<Option<Bounds<Points>>>>,
) -> AnyElement {
    let slot_i32 = slot_idx as i32;
    let is_recording = computed(move || capture_slot.get() == slot_i32);
    let keys =
        computed(move || inputs.with(|list| list.get(slot_idx).cloned().unwrap_or_default()));
    let saved_text = computed(move || keys.with(|keys| keys.join("+")));
    let display_label = computed(move || {
        SharedString::from(if is_recording.get() {
            capture_text.get()
        } else {
            saved_text.get()
        })
    });

    {
        let ctx_cleanup = ctx.clone();
        let was_recording = stored(false);
        effect(move || {
            let now = is_recording.get();
            let prev = was_recording.replace(now);
            if prev && !now && !ctx_cleanup.recording.get_untracked() {
                ctx_cleanup.set_cancel_button_layout(None);
            }
        });
    }

    let ctx_a11y = ctx.clone();
    let ctx_rm_a11y = ctx.clone();
    let ctx_cancel_a11y = ctx.clone();
    let ctx_press = ctx.clone();
    let ctx_clear = ctx.clone();
    let ctx_cancel = ctx.clone();
    let ctx_kd = ctx.clone();
    let ctx_ku = ctx.clone();
    let ctx_layout = ctx.clone();
    let cancel_tip = SharedString::from(ctx.tr("capture.cancel_shortcut"));
    let slot_str = slot_idx.to_string();
    let slot_clear_str = slot_str.clone();
    let slot_cancel_str = slot_str.clone();

    let ui = ctx.ui;
    CaptureButton::new(display_label)
        .keys(move || {
            if is_recording.get() {
                ui.with(|u| u.capture_keys.clone())
            } else {
                keys.get()
            }
        })
        .width(Length::Auto)
        .recording(is_recording)
        .empty(false)
        .disabled(busy)
        .clearable(true)
        .accessibility_label(move || {
            SharedString::from(ctx_a11y.tr_object("a11y.record_shortcut", &saved_text.get()))
        })
        .clear_accessibility_label(move || {
            SharedString::from(ctx_rm_a11y.tr_object("a11y.remove_shortcut", &saved_text.get()))
        })
        .cancel_accessibility_label(move || {
            SharedString::from(ctx_cancel_a11y.tr("capture.cancel_shortcut"))
        })
        .cancel_tooltip(cancel_tip)
        .test_id(format!("mapping-input-{slot_idx}"))
        .clear_test_id(format!("mapping-remove-input-{slot_idx}"))
        .cancel_test_id("mapping-cancel-capture")
        .on_press(move || {
            ctx_press.dispatch(UiCommand::Mapping("capture-input", slot_str.clone()));
        })
        .on_clear(move || {
            ctx_clear.dispatch(UiCommand::Mapping("remove-input", slot_clear_str.clone()));
        })
        .on_cancel(move || {
            ctx_cancel.dispatch(UiCommand::Mapping(
                "cancel-capture",
                slot_cancel_str.clone(),
            ));
        })
        .on_key_down(move |ev: &KeyEvent| {
            if is_recording.get_untracked() {
                ctx_kd.handle_capture_key(&ev.key, true);
            }
        })
        .on_key_up(move |ev: &KeyEvent| {
            if is_recording.get_untracked() {
                ctx_ku.handle_capture_key(&ev.key, false);
            }
        })
        .on_cancel_layout(move |bounds| {
            if is_recording.get_untracked() {
                ctx_layout.set_cancel_button_layout(
                    bounds.and_then(|b| clip_bounds_to_viewport(b, scroll_viewport.get())),
                );
            } else if bounds.is_none() && !ctx_layout.recording.get_untracked() {
                ctx_layout.set_cancel_button_layout(None);
            }
        })
        .into_element()
}

fn render_right_column(
    ctx: &UiContext,
    busy: Memo<bool>,
    scroll_viewport: Rc<Cell<Option<Bounds<Points>>>>,
) -> AnyElement {
    let ui = ctx.ui;
    let entry_mode = computed(move || ui.with(|p| p.mapping.entry_mode));
    let capture_slot = computed(move || ui.with(|p| p.mapping.capture_slot));
    let is_mouse_output = computed(move || ui.with(|p| p.mapping.selected_output.is_mouse));

    let mode_btn = |mode: i32, key: &'static str, tid: &'static str| {
        let is_selected = computed(move || entry_mode.get() == mode);
        let ctx_lbl = ctx.clone();
        let label = computed(move || SharedString::from(ctx_lbl.tr(key)));
        let ctx_press = ctx.clone();
        Button::secondary()
            .test_id(tid)
            .label(label)
            .optional_accessibility_label(move || Some(label.get()))
            .selected(is_selected)
            .toggled(move || Some(is_selected.get()))
            .disabled(busy)
            .on_press(move || {
                ctx_press.set_mapping_entry_mode(mode);
            })
            .with_style(|b| b.flex_1())
    };

    let modes_row = view()
        .w_full()
        .flex_row()
        .gap(rems(0.25))
        .p(rems(0.25))
        .rounded(px(RADIUS_MD_PT))
        .bg(adaptive_color(|p| p.group_box))
        .child(mode_btn(0, "mappings.entry_record", "entry-mode-0"))
        .child(mode_btn(1, "mappings.entry_manual", "entry-mode-1"));

    let is_record_mode = computed(move || entry_mode.get() == 0);
    let ctx_rec = ctx.clone();
    let ctx_manual = ctx.clone();
    let viewport_rec = scroll_viewport;
    let output_control = view().flex_1().min_w(rems(12.5)).max_w(rems(20.0)).child(
        when(is_record_mode, move || {
            render_output_record_control(&ctx_rec, busy, capture_slot, viewport_rec.clone())
        })
        .otherwise(move || render_output_searchable_select(&ctx_manual, busy)),
    );

    let show_modifiers = computed(move || !is_mouse_output.get());
    let ctx_mods = ctx.clone();
    let modifiers = when(show_modifiers, move || {
        render_output_modifiers(&ctx_mods, busy)
    });

    let controls_row = view()
        .test_id("mapping-output-controls")
        .w_full()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(rems(0.5))
        .child(output_control)
        .child(modifiers);

    let show_manual_help = computed(move || entry_mode.get() == 1);
    let ctx_help = ctx.clone();
    let manual_help = when(show_manual_help, move || {
        let ctx_inner = ctx_help.clone();
        text(move || SharedString::from(ctx_inner.tr("mappings.manual_output_help")))
            .test_id("mapping-output-help")
            .text_size(DESCRIPTION)
            .text_color(adaptive_color(|p| p.muted_foreground))
    });

    let ctx_title = ctx.clone();
    view()
        .test_id("mapping-output-column")
        .flex_1()
        .min_w(px(0.0))
        .gap(rems(0.5))
        .child(field_title(move || {
            SharedString::from(ctx_title.tr("mappings.output"))
        }))
        .child(modes_row)
        .child(controls_row)
        .child(manual_help)
        .into_element()
}

fn render_output_record_control(
    ctx: &UiContext,
    busy: Memo<bool>,
    capture_slot: Memo<i32>,
    scroll_viewport: Rc<Cell<Option<Bounds<Points>>>>,
) -> AnyElement {
    let recording_output = computed(move || capture_slot.get() == 2);
    let capture_sink_ref = element_ref();
    let record_ref = element_ref();
    let cancel_ref = element_ref();

    // Focus the non-pressable `KeyCapture::All` wrapper while recording so Enter/Space
    // are captured as shortcut keys rather than activating `"mapping-cancel-output"`.
    {
        let was_recording = stored(false);
        effect(move || {
            let on = recording_output.get();
            let prev = was_recording.replace(on);
            if on {
                nsh_core::element::suspend_shortcuts();
                if !prev {
                    capture_sink_ref.focus();
                }
            } else if prev {
                record_ref.focus();
            }
        });
    }

    let ctx_cancel_branch = ctx.clone();
    let ctx_record_branch = ctx.clone();
    let ctx_kd = ctx.clone();
    let ctx_ku = ctx.clone();

    view()
        .element_ref(&capture_sink_ref)
        .focusable(recording_output)
        .w_full()
        .capture_keys(move || {
            if recording_output.get() {
                KeyCapture::All
            } else {
                KeyCapture::None
            }
        })
        .on_key_down(move |ev: &KeyEvent| {
            if recording_output.get_untracked() {
                ctx_kd.handle_capture_key(&ev.key, true);
            }
        })
        .on_key_up(move |ev: &KeyEvent| {
            if recording_output.get_untracked() {
                ctx_ku.handle_capture_key(&ev.key, false);
            }
        })
        .child(
            when(recording_output, move || {
                let ctx_cleanup = ctx_cancel_branch.clone();
                cleanup(move || {
                    if recording_output.get_untracked() || !ctx_cleanup.recording.get_untracked() {
                        ctx_cleanup.set_cancel_button_layout(None);
                    }
                });

                let ctx_lbl = ctx_cancel_branch.clone();
                let cancel_label =
                    computed(move || SharedString::from(ctx_lbl.tr("capture.cancel_shortcut")));
                let ctx_press = ctx_cancel_branch.clone();
                let ctx_layout = ctx_cancel_branch.clone();
                let viewport_out = scroll_viewport.clone();
                nsh_core::element::watch_measure(
                    move || cancel_ref.node(),
                    move |m: &Measurement, _: Size<Points>| {
                        if recording_output.get_untracked() {
                            ctx_layout.set_cancel_button_layout(clip_bounds_to_viewport(
                                Bounds::new(m.page, m.frame.size),
                                viewport_out.get(),
                            ));
                        }
                    },
                );

                view().w_full().child(
                    Button::secondary()
                        .element_ref(&cancel_ref)
                        .test_id("mapping-cancel-output")
                        .full_width()
                        .selected(true)
                        .label(cancel_label)
                        .optional_accessibility_label(move || Some(cancel_label.get()))
                        .on_press(move || {
                            ctx_press.dispatch(UiCommand::Mapping("cancel-capture", String::new()));
                        })
                        .with_style(|b| b.focusable(false)),
                )
            })
            .otherwise(move || {
                let ctx_lbl = ctx_record_branch.clone();
                let record_label =
                    computed(move || SharedString::from(ctx_lbl.tr("mappings.record_output")));
                let ctx_press = ctx_record_branch.clone();

                Button::secondary()
                    .element_ref(&record_ref)
                    .test_id("mapping-record-output")
                    .full_width()
                    .disabled(busy)
                    .label(record_label)
                    .optional_accessibility_label(move || Some(record_label.get()))
                    .on_press(move || {
                        ctx_press.dispatch(UiCommand::Mapping("capture-output", String::new()));
                    })
            }),
        )
        .into_element()
}

fn render_output_searchable_select(ctx: &UiContext, busy: Memo<bool>) -> AnyElement {
    let ui = ctx.ui;
    let options = computed(move || {
        ui.with(|p| {
            p.mapping
                .output_options
                .iter()
                .map(|opt| {
                    SearchableOption::new(opt.value.clone(), opt.label.clone())
                        .category(opt.category.clone())
                        .icon(if opt.is_mouse {
                            IconName::Mouse
                        } else {
                            IconName::Keyboard
                        })
                })
                .collect::<Vec<_>>()
        })
    });
    let selected = computed(move || {
        ui.with(|p| {
            (!p.mapping.selected_output.value.is_empty())
                .then(|| SharedString::from(p.mapping.selected_output.value.clone()))
        })
    });
    let selected_label = computed(move || ui.with(|p| p.mapping.selected_output.label.clone()));

    let ctx_ph = ctx.clone();
    let ctx_sph = ctx.clone();
    let ctx_empty = ctx.clone();
    let ctx_a11y = ctx.clone();
    let ctx_change = ctx.clone();

    SearchableSelect::new(options, selected)
        .placeholder(move || SharedString::from(ctx_ph.tr("mappings.select_output")))
        .search_placeholder(move || SharedString::from(ctx_sph.tr("mappings.search_output")))
        .empty_message(move || SharedString::from(ctx_empty.tr("mappings.no_output_matches")))
        .accessibility_label(move || {
            SharedString::from(ctx_a11y.tr_object("a11y.output", &selected_label.get()))
        })
        .menu_width(rems(20.0))
        .disabled(busy)
        .test_id("mapping-output-choice")
        .search_test_id("mapping-output-search")
        .on_change(move |val: &SharedString| {
            ctx_change.dispatch(UiCommand::Mapping("select-output", val.to_string()));
        })
        .into_element()
}

fn render_output_modifiers(ctx: &UiContext, busy: Memo<bool>) -> AnyElement {
    let ui = ctx.ui;
    let ctrl = computed(move || ui.with(|p| p.mapping.ctrl));
    let shift = computed(move || ui.with(|p| p.mapping.shift));
    let alt = computed(move || ui.with(|p| p.mapping.alt));
    let meta = computed(move || ui.with(|p| p.mapping.meta));

    let mut row = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(rems(0.5))
        .flex_shrink_0();
    let labels = modifier_labels(ModifierSet {
        ctrl: true,
        shift: true,
        alt: true,
        win: true,
    });
    for (idx, (label, checked_memo)) in labels.into_iter().zip([ctrl, shift, alt, meta]).enumerate()
    {
        let ctx_mod = ctx.clone();
        row = row.child(
            checkbox()
                .test_id(&format!("output-modifier-{idx}"))
                .checked(checked_memo)
                .disabled(busy)
                .accessibility_label(label.clone())
                .on_change(move |next: &bool| {
                    ctx_mod.set_mapping_modifier(idx, *next);
                })
                .flex_row()
                .items_center()
                .gap(rems(0.25))
                .rounded(px(RADIUS_SM_PT))
                .select_none()
                .focus_visible(|s| {
                    s.ring(px(2.0))
                        .ring_color(adaptive_color(|p| p.ring))
                        .ring_offset(px(1.0))
                        .ring_offset_color(adaptive_color(|p| p.background))
                })
                .disabled_style(|s| s.opacity(0.5))
                .indicator_style(|s| {
                    s.size(rems(1.0))
                        .items_center()
                        .justify_center()
                        .rounded(px(RADIUS_SM_PT))
                        .bg(adaptive_color(|p| p.group_box))
                        .border_1()
                        .border_color(adaptive_color(|p| p.input))
                        .checked(|c| {
                            c.bg(adaptive_color(|p| p.primary))
                                .border_color(adaptive_color(|p| p.primary))
                        })
                        .transition_colors()
                        .duration(120.0)
                })
                .indicator(when(checked_memo, || {
                    icon(IconName::Check)
                        .xsmall()
                        .color(adaptive_color(|p| p.primary_foreground))
                }))
                .child(
                    text(label)
                        .text_size(CONTROL)
                        .text_color(adaptive_color(|p| p.foreground)),
                ),
        );
    }
    row.into_element()
}

fn field_title(label: impl IntoReactive<SharedString>) -> Text {
    text(label)
        .text_size(BODY_SMALL)
        .text_color(adaptive_color(|p| p.foreground))
}

fn field_block(label: impl IntoReactive<SharedString>, control: impl IntoElement) -> View {
    view()
        .w_full()
        .gap(rems(0.5))
        .child(field_title(label))
        .child(control)
}
