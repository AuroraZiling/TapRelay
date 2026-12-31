use std::{cell::Cell, rc::Rc};

use crate::presenter::presentation::{ForegroundAppScopeOption, input::modifier_labels};
use taprelay_core::{function::ModifierSet, input::InputCode};
use taprelay_ui::{
    ActionAlert, Button, CaptureButton, Card, IconName, PageScroll, Palette, RADIUS_LG_PT,
    RADIUS_SM_PT, SearchableOption, SearchableSelect, adaptive_color, checkbox_row, chevron_down,
    icon,
    nsh_base::{MenuPresentation, menu, menu_item},
    nsh_core::{FadingEdge, geometry::relative, prelude::*},
    text_field,
    typography::{BODY_SMALL, CONTROL_LINE_HEIGHT, CONTROL_SMALL, DESCRIPTION_COMPACT},
};

use crate::ui::{
    context::{UiCommand, UiContext},
    pages::bindings::clip_bounds_to_viewport,
};

type ScrollViewport = Rc<Cell<Option<Bounds<Points>>>>;

pub fn render_mapping_editor(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let recording_any = ctx.recording;
    let saving = computed(move || ui.with(|p| p.mapping.saving));
    let busy =
        computed(move || ui.with(|p| p.mapping.busy || p.mapping.saving) || recording_any.get());

    let scroll_ref = element_ref();
    let scroll_viewport: ScrollViewport = Rc::new(Cell::new(None));
    {
        let viewport = scroll_viewport.clone();
        nsh_core::element::watch_measure(
            move || scroll_ref.node(),
            move |m: &Measurement, _: Size<Points>| {
                viewport.set(Some(Bounds::new(m.page, m.frame.size)));
            },
        );
    }

    let card = render_mapping_card(ctx, busy, scroll_viewport);
    let settings = render_settings(ctx, busy);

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
    let retry_ref = element_ref();
    ctx.register_element("mapping-conflict", retry_ref);
    let conflict = when(has_conflict, move || {
        let ctx_lbl = ctx_conflict_lbl.clone();
        let ctx_press = ctx_conflict_press.clone();
        let label = computed(move || SharedString::from(ctx_lbl.tr("mappings.record_again")));
        view()
            .w_full()
            .flex_row()
            .items_center()
            .gap(rems(0.75))
            .child(
                view().flex_1().min_w(px(0.0)).child(
                    ActionAlert::error(move || SharedString::from(input_error.get()))
                        .test_id("mapping-input-error"),
                ),
            )
            .child(
                Button::secondary()
                    .test_id("mapping-conflict")
                    .element_ref(&retry_ref)
                    .label(label)
                    .optional_accessibility_label(move || Some(label.get()))
                    .disabled(busy)
                    .on_press(move || {
                        if let Some(slot) = conflict_slot.get_untracked() {
                            ctx_press
                                .dispatch(UiCommand::Mapping("capture-input", slot.to_string()));
                        }
                    }),
            )
    });

    let ctx_cancel_lbl = ctx.clone();
    let ctx_cancel = ctx.clone();
    let cancel_label = computed(move || SharedString::from(ctx_cancel_lbl.tr("common.cancel")));
    let cancel_btn = Button::secondary()
        .test_id("mapping-cancel")
        .label(cancel_label)
        .optional_accessibility_label(move || Some(cancel_label.get()))
        .disabled(busy)
        .on_press(move || ctx_cancel.dispatch(UiCommand::Mapping("back", String::new())))
        .with_style(|b| b.min_w(rems(4.75)));

    let ctx_save_lbl = ctx.clone();
    let save_label = computed(move || {
        SharedString::from(ctx_save_lbl.tr(if saving.get() {
            "common.saving"
        } else {
            "common.save"
        }))
    });
    let ctx_save = ctx.clone();
    let ctx_shortcut = ctx.clone();
    let dialog = ctx.active_dialog;
    let save_shortcut = when(
        move || !busy.get() && dialog.get() == 0,
        move || {
            let ctx = ctx_shortcut.clone();
            on_key_with(
                if cfg!(target_os = "macos") {
                    "cmd+s"
                } else {
                    "ctrl+s"
                },
                KeyOptions {
                    when: nsh_core::keymap::When::Always,
                    ..KeyOptions::default()
                },
                move |_| ctx.dispatch(UiCommand::Mapping("save", String::new())),
            );
            view().hidden()
        },
    );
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
        .px(rems(1.5))
        .pb(rems(1.0))
        .gap(rems(0.75))
        .flex_shrink_0()
        .child(save_shortcut)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .child(when(has_form_error, move || {
                    ActionAlert::error(move || SharedString::from(form_error.get()))
                        .test_id("mapping-form-error")
                })),
        )
        .child(cancel_btn)
        .child(save_btn);

    view()
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .gap(rems(0.5))
        .child(
            PageScroll::new()
                .padding(px(0.0))
                .gap(px(0.0))
                .fading_edge(FadingEdge {
                    start: px(0.0),
                    end: px(12.0),
                })
                .element_ref(&scroll_ref)
                .test_id("mapping-editor")
                .child(
                    view()
                        .w_full()
                        .px(rems(1.5))
                        .pt(rems(1.25))
                        .pb(rems(0.5))
                        .gap(rems(1.0))
                        .child(card)
                        .child(when(has_capture_error, move || {
                            ActionAlert::error(move || SharedString::from(capture_error.get()))
                                .test_id("mapping-capture-error")
                        }))
                        .child(conflict)
                        .child(settings),
                ),
        )
        .child(footer)
        .into_element()
}

fn render_mapping_card(ctx: &UiContext, busy: Memo<bool>, viewport: ScrollViewport) -> Card {
    let column = |id: &'static str, glyph, title: &'static str| {
        let ctx = ctx.clone();
        view()
            .test_id(id)
            .flex_1()
            .min_w(px(0.0))
            .items_center()
            .gap(rems(0.75))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.5))
                    .child(
                        icon(glyph)
                            .small()
                            .color(adaptive_color(|p| p.muted_foreground)),
                    )
                    .child(
                        text(move || SharedString::from(ctx.tr(title)))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(BODY_SMALL)
                            .text_color(adaptive_color(|p| p.foreground)),
                    ),
            )
    };
    let input = column("mapping-input-column", IconName::Monitor, "mappings.input")
        .child(render_input_shortcuts(ctx, busy, viewport.clone()));
    let output = column("mapping-output-column", IconName::Tablet, "mappings.output").child(
        view()
            .test_id("mapping-output-controls")
            .w_full()
            .flex_grow(1.0)
            .items_center()
            .gap(rems(0.75))
            .child(
                view()
                    .test_id("mapping-output-preview")
                    .w_full()
                    .flex_grow(1.0)
                    .justify_center()
                    .items_center()
                    .child(render_capture(ctx, CaptureSlot::Output, busy, viewport)),
            )
            .child(render_output_searchable_select(ctx, busy)),
    );
    let line = || {
        view()
            .w(px(1.0))
            .flex_1()
            .bg(adaptive_color(Palette::divider))
    };
    let arrow = view()
        .items_center()
        .gap(rems(0.875))
        .child(line())
        .child(
            icon(IconName::ArrowRight)
                .size(rems(1.5))
                .color(adaptive_color(|p| p.primary)),
        )
        .child(line());

    Card::new().always_bordered(true).padding(rems(1.0)).child(
        view()
            .w_full()
            .min_h(rems(9.5))
            .flex_row()
            .items_stretch()
            .gap(rems(0.75))
            .child(input)
            .child(arrow)
            .child(output),
    )
}

fn render_settings(ctx: &UiContext, busy: Memo<bool>) -> View {
    let ui = ctx.ui;
    let show_modifiers = computed(move || ui.with(|p| !p.mapping.selected_output.is_mouse()));
    let ctx_mods = ctx.clone();
    let ctx_optional = ctx.clone();
    let name_ref = element_ref();
    ctx.register_element("mapping-name-input", name_ref);
    ctx.register_element("mapping-name", name_ref);

    let draft_name = computed(move || ui.with(|p| p.mapping.name.clone()));
    let ctx_input_a11y = ctx.clone();
    let ctx_placeholder = ctx.clone();
    let ctx_change = ctx.clone();
    let name_input = text_field()
        .element_ref(&name_ref)
        .test_id("mapping-name")
        .value(move || draft_name.get())
        .placeholder(move || ctx_placeholder.tr("mappings.name_example"))
        .label(move || SharedString::from(ctx_input_a11y.tr("common.description")))
        .disabled(busy)
        .on_change(move |val: &str| {
            ctx_change.dispatch(UiCommand::SetMappingDraftName(val.to_owned()));
        });

    view()
        .w_full()
        .child(when(show_modifiers, move || {
            setting_row(
                setting_label(&ctx_mods, IconName::Keyboard, "mappings.modifiers"),
                render_output_modifiers(&ctx_mods, busy),
            )
            .border_b(px(1.0))
            .border_color(adaptive_color(Palette::divider))
        }))
        .child(
            setting_row(
                setting_label(ctx, IconName::AppWindow, "common.effective_scope"),
                render_scope_dropdown(ctx, busy),
            )
            .border_b(px(1.0))
            .border_color(adaptive_color(Palette::divider)),
        )
        .child(setting_row(
            setting_label(ctx, IconName::FileText, "common.description").child(
                text(move || SharedString::from(ctx_optional.tr("mappings.optional")))
                    .text_size(DESCRIPTION_COMPACT)
                    .text_color(adaptive_color(|p| p.muted_foreground)),
            ),
            name_input,
        ))
}

fn setting_label(ctx: &UiContext, glyph: IconName, title: &'static str) -> View {
    let ctx = ctx.clone();
    view()
        .flex_row()
        .flex_1()
        .items_center()
        .gap(rems(0.625))
        .child(
            icon(glyph)
                .small()
                .color(adaptive_color(|p| p.muted_foreground)),
        )
        .child(
            text(move || SharedString::from(ctx.tr(title)))
                .text_size(BODY_SMALL)
                .text_color(adaptive_color(|p| p.foreground)),
        )
}

fn setting_row(label: View, control: impl IntoElement) -> View {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(rems(1.0))
        .py(rems(0.75))
        .px(rems(0.25))
        .child(label)
        .child(view().w(relative(0.61)).child(control))
}

fn render_scope_dropdown(ctx: &UiContext, busy: Memo<bool>) -> AnyElement {
    let ui = ctx.ui;
    let scope_label = computed(move || ui.with(|p| p.mapping.scope_label.clone()));
    let scopes_memo = computed(move || ui.with(|p| p.mapping.scopes.clone()));

    let ctx_a11y = ctx.clone();
    let trigger = Button::ghost()
        .test_id("mapping-scope-choice")
        .full_width()
        .justify_between()
        .with_style(|b| {
            b.bg(|| adaptive_color(|p| p.group_box))
                .border_1()
                .border_color(adaptive_color(|p| p.input))
        })
        .disabled(busy)
        .optional_accessibility_label(move || {
            Some(SharedString::from(
                ctx_a11y.tr_object("a11y.scope", &scope_label.get()),
            ))
        })
        .child(dynamic(move || {
            let all = scopes_memo.with(|items| items.first().is_some_and(|opt| opt.checked));
            icon(if all {
                IconName::Globe
            } else {
                IconName::Folder
            })
            .small()
            .color(adaptive_color(|p| p.muted_foreground))
        }))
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

fn render_input_shortcuts(ctx: &UiContext, busy: Memo<bool>, viewport: ScrollViewport) -> View {
    let ui = ctx.ui;
    let count = computed(move || ui.with(|p| p.mapping.inputs.len()));
    let show_alternative =
        computed(move || ui.with(|p| p.mapping.inputs.len() == 2 || p.mapping.capture_slot == 1));
    let add_ref = element_ref();
    let primary_ref = element_ref();
    let alternate_ref = element_ref();
    ctx.register_element("mapping-add-input", add_ref);
    ctx.register_element("mapping-input-0", primary_ref);
    let previous_count = Cell::new(count.get_untracked());
    effect(move || {
        let current = count.get();
        let target = match (previous_count.replace(current), current) {
            (1, 2) => alternate_ref,
            (2, 1) => primary_ref,
            (1, 0) => add_ref,
            _ => return,
        };
        after_answer(move || target.focus());
    });
    let ctx_primary = ctx.clone();
    let ctx_alternate = ctx.clone();
    let ctx_add = ctx.clone();
    let ctx_focus = ctx.clone();
    let primary_viewport = viewport.clone();
    let alternate_viewport = viewport.clone();
    view()
        .test_id("mapping-input-preview")
        .w_full()
        .flex_grow(1.0)
        .items_center()
        .justify_center()
        .pb(move || {
            if count.get() == 0 {
                rems(2.75)
            } else {
                rems(0.0)
            }
        })
        .gap(move || {
            if show_alternative.get() {
                rems(0.25)
            } else {
                rems(0.75)
            }
        })
        .on_layout(move |_: &Bounds<Points>| {
            if ctx_focus.take_pending_focus("mapping-add-input") {
                add_ref.focus();
            } else if ctx_focus.take_pending_focus("mapping-input-0") {
                primary_ref.focus();
            }
        })
        .child(when(
            move || count.get() > 0,
            move || {
                view()
                    .w_full()
                    .flex_grow(1.0)
                    .items_center()
                    .justify_center()
                    .child(
                        render_capture(
                            &ctx_primary,
                            CaptureSlot::Input(0),
                            busy,
                            primary_viewport.clone(),
                        )
                        .element_ref(&primary_ref),
                    )
            },
        ))
        .child(when(show_alternative, move || {
            let ctx_or = ctx_alternate.clone();
            text(move || SharedString::from(ctx_or.tr("mappings.or")))
                .text_size(DESCRIPTION_COMPACT)
                .text_color(adaptive_color(|p| p.muted_foreground))
        }))
        .child(when(move || count.get() == 2, {
            let ctx = ctx.clone();
            move || {
                render_capture(
                    &ctx,
                    CaptureSlot::Input(1),
                    busy,
                    alternate_viewport.clone(),
                )
                .element_ref(&alternate_ref)
            }
        }))
        .child(when(
            move || count.get() < 2,
            move || {
                view().w_full().items_center().child(render_capture(
                    &ctx_add,
                    CaptureSlot::Add(add_ref),
                    busy,
                    viewport.clone(),
                ))
            },
        ))
}

#[derive(Clone, Copy)]
enum CaptureSlot {
    Add(ElementRef),
    Input(usize),
    Output,
}

fn render_capture(
    ctx: &UiContext,
    slot: CaptureSlot,
    busy: Memo<bool>,
    viewport: ScrollViewport,
) -> CaptureButton {
    let ui = ctx.ui;
    let slot_index = computed(move || match slot {
        CaptureSlot::Add(_) => ui.with(|p| p.mapping.inputs.len()),
        CaptureSlot::Input(index) => index,
        CaptureSlot::Output => 2,
    });
    let recording =
        computed(move || ui.with(|p| p.mapping.capture_slot == slot_index.get() as i32));
    let is_output = matches!(slot, CaptureSlot::Output);
    let primary = computed(move || {
        ui.with(|p| match slot {
            CaptureSlot::Input(index) => p.mapping.inputs.get(index).map(|input| input.primary),
            CaptureSlot::Add(_) => None,
            CaptureSlot::Output => p.mapping.selected_output.primary,
        })
    });
    let keys = computed(move || {
        ui.with(|p| {
            let mapping = &p.mapping;
            match slot {
                CaptureSlot::Add(_) => Vec::new(),
                CaptureSlot::Input(index) => mapping
                    .inputs
                    .get(index)
                    .map(|input| input.keys.clone())
                    .unwrap_or_default(),
                CaptureSlot::Output if mapping.selected_output.value.is_empty() => Vec::new(),
                CaptureSlot::Output => {
                    let mut keys = if mapping.selected_output.is_mouse() {
                        Vec::new()
                    } else {
                        modifier_labels(ModifierSet {
                            ctrl: mapping.ctrl,
                            shift: mapping.shift,
                            alt: mapping.alt,
                            win: mapping.meta,
                        })
                    };
                    keys.push(mapping.selected_output.label.clone());
                    keys
                }
            }
        })
    });
    let ctx_action = ctx.clone();
    let action = computed(move || {
        SharedString::from(ctx_action.tr(match slot {
            CaptureSlot::Add(_) if slot_index.get() == 0 => "mappings.record_input",
            CaptureSlot::Add(_) => "mappings.add_alternative",
            CaptureSlot::Input(_) => "mappings.record_again",
            CaptureSlot::Output => "mappings.record_output",
        }))
    });
    let label = computed(move || {
        if recording.get() {
            ui.with(|p| SharedString::from(p.mapping.capture_text.clone()))
        } else if keys.with(Vec::is_empty) {
            action.get()
        } else {
            SharedString::from(keys.with(|keys| keys.join("+")))
        }
    });

    let ctx_cancel_a11y = ctx.clone();
    let ctx_press = ctx.clone();
    let ctx_cancel = ctx.clone();
    let ctx_kd = ctx.clone();
    let ctx_ku = ctx.clone();
    let ctx_layout = ctx.clone();
    let button = CaptureButton::new(label)
        .keys(move || {
            if recording.get() {
                ui.with(|p| p.capture_keys.clone())
            } else {
                keys.get()
            }
        })
        .editor_keycaps(is_output, move || match primary.get()? {
            InputCode::Mouse(_) => Some(icon(IconName::Mouse)),
            InputCode::Key(key @ 0x25..=0x28) => {
                let angle = (key as f32 - 0x27 as f32) * 90.0;
                Some(icon(IconName::ArrowRight).rotate(deg(angle)))
            }
            _ => None,
        })
        .compact_add(move || matches!(slot, CaptureSlot::Add(_)) && slot_index.get() > 0)
        .width(Length::Auto)
        .recording(recording)
        .empty(move || !recording.get() && keys.with(Vec::is_empty))
        .disabled(busy)
        .accessibility_label(action)
        .cancel_accessibility_label(move || {
            SharedString::from(ctx_cancel_a11y.tr("capture.cancel_shortcut"))
        })
        .cancel_tooltip(ctx.tr("capture.cancel_shortcut"))
        .cancel_test_id(if is_output {
            "mapping-cancel-output"
        } else {
            "mapping-cancel-capture"
        })
        .on_press(move || {
            ctx_press.dispatch(if is_output {
                UiCommand::Mapping("capture-output", String::new())
            } else {
                UiCommand::Mapping("capture-input", slot_index.get_untracked().to_string())
            });
        })
        .on_cancel(move || {
            ctx_cancel.dispatch(UiCommand::Mapping("cancel-capture", String::new()));
        })
        .on_key_down(move |ev: &KeyEvent| {
            if recording.get_untracked() {
                ctx_kd.handle_capture_key(&ev.key, true);
            }
        })
        .on_key_up(move |ev: &KeyEvent| {
            if recording.get_untracked() {
                ctx_ku.handle_capture_key(&ev.key, false);
            }
        })
        .on_cancel_layout(move |bounds| {
            if recording.get_untracked() {
                ctx_layout.set_cancel_button_layout(
                    bounds.and_then(|b| clip_bounds_to_viewport(b, viewport.get())),
                );
            } else if bounds.is_none() && !ctx_layout.recording.get_untracked() {
                ctx_layout.set_cancel_button_layout(None);
            }
        });

    match slot {
        CaptureSlot::Add(add_ref) => button.test_id("mapping-add-input").element_ref(&add_ref),
        CaptureSlot::Output => {
            let record_ref = element_ref();
            ctx.register_element("mapping-record-output", record_ref);
            button
                .test_id("mapping-record-output")
                .element_ref(&record_ref)
        }
        CaptureSlot::Input(index) => {
            let ctx_remove = ctx.clone();
            let ctx_label = ctx.clone();
            button
                .test_id(format!("mapping-input-{index}"))
                .clear_test_id(format!("mapping-remove-input-{index}"))
                .clearable(true)
                .clear_accessibility_label(move || {
                    SharedString::from(ctx_label.tr_object("a11y.remove_shortcut", &label.get()))
                })
                .on_clear(move || {
                    ctx_remove.dispatch(UiCommand::Mapping("remove-input", index.to_string()))
                })
        }
    }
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
                        .icon(if opt.is_mouse() {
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

    let ctx_ph = ctx.clone();
    let ctx_sph = ctx.clone();
    let ctx_empty = ctx.clone();
    let ctx_search_label = ctx.clone();
    let ctx_change = ctx.clone();

    SearchableSelect::new(options, selected)
        .action_label(move || SharedString::from(ctx_ph.tr("mappings.entry_manual")))
        .search_placeholder(move || SharedString::from(ctx_sph.tr("mappings.search_output")))
        .empty_message(move || SharedString::from(ctx_empty.tr("mappings.no_output_matches")))
        .search_accessibility_label(move || {
            SharedString::from(ctx_search_label.tr("mappings.search_output"))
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

    let mut row = view().flex_row().flex_wrap().items_center().gap(rems(0.5));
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
            checkbox_row(checked_memo)
                .test_id(&format!("output-modifier-{idx}"))
                .disabled(busy)
                .accessibility_label(label.clone())
                .on_change(move |next: &bool| {
                    ctx_mod.set_mapping_modifier(idx, *next);
                })
                .w(Length::Auto)
                .px(rems(0.375))
                .py(rems(0.5))
                .gap(rems(0.375))
                .rounded(px(RADIUS_SM_PT))
                .child(
                    text(label)
                        .text_size(BODY_SMALL)
                        .text_color(adaptive_color(|p| p.foreground)),
                ),
        );
    }
    row.into_element()
}
