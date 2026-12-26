use std::{cell::Cell, collections::BTreeSet, rc::Rc};

use crate::{
    presenter::presentation::{FunctionBindingRow, GestureAction, ShortcutItem},
    runtime::commands::{BindingCommand, CaptureTarget},
};
use taprelay_core::function::FunctionId;
use taprelay_ui::{
    ActionAlert, CaptureButton, Card, IconName, PageScroll, ScopeOption, ScopePicker, Tag,
    adaptive_color, icon, nsh_base::switch, nsh_core::prelude::*, typography::DESCRIPTION,
};

use crate::ui::context::{UiCommand, UiContext};

const WIDE_BREAKPOINT_PT: f32 = 1100.0;

pub(crate) fn clip_bounds_to_viewport(
    rect: Bounds<Points>,
    viewport: Option<Bounds<Points>>,
) -> Option<(f32, f32, f32, f32)> {
    let clipped = match viewport {
        Some(clip) => rect.intersect(&clip),
        None => rect,
    };
    let width = clipped.size.width.0;
    let height = clipped.size.height.0;
    (width > 0.0 && height > 0.0).then_some((clipped.origin.x.0, clipped.origin.y.0, width, height))
}

pub fn render_bindings(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let wide = computed({
        let vw = ctx.viewport_width;
        move || vw.get() >= WIDE_BREAKPOINT_PT
    });
    let scope_col_width = move || -> Length {
        if wide.get() {
            rems(16.0).into()
        } else {
            rems(10.0).into()
        }
    };

    let groups_error = computed(move || ui.with(|p| p.groups.error.clone()));
    let has_groups_error = computed(move || !groups_error.with(String::is_empty));

    let ctx_h1 = ctx.clone();
    let ctx_h2 = ctx.clone();
    let ctx_h3 = ctx.clone();
    let ctx_h4 = ctx.clone();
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
            caption(move || SharedString::from(ctx_h2.tr("common.shortcut")))
                .flex_1()
                .min_w(px(0.0)),
        )
        .child(
            caption(move || SharedString::from(ctx_h3.tr("common.function")))
                .w(rems(15.0))
                .flex_shrink_0(),
        )
        .child(
            caption(move || SharedString::from(ctx_h4.tr("common.effective_scope")))
                .w(scope_col_width)
                .flex_shrink_0(),
        );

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

    let rows_memo = computed(move || ui.with(|p| p.binding.rows.clone()));
    let ctx_rows = ctx.clone();
    let viewport_rows = scroll_viewport.clone();
    let rows = view().w_full().gap(rems(0.5)).child(each(
        rows_memo,
        |row: &FunctionBindingRow| row.id.clone(),
        move |row_sig, _index| render_binding_row(&ctx_rows, row_sig, wide, viewport_rows.clone()),
    ));

    view()
        .flex_1()
        .w_full()
        .min_h(px(0.0))
        .gap(rems(1.5))
        .child(when(has_groups_error, move || {
            ActionAlert::error(move || SharedString::from(groups_error.get()))
                .test_id("bindings-error")
        }))
        .child(
            PageScroll::new()
                .always_show_scrollbar(true)
                .padding(px(0.0))
                .gap(rems(0.5))
                .element_ref(&scroll_ref)
                .test_id("bindings")
                .child(
                    view()
                        .w_full()
                        .pr(rems(0.75))
                        .gap(rems(0.5))
                        .child(header)
                        .child(rows),
                ),
        )
        .into_element()
}

fn render_binding_row(
    ctx: &UiContext,
    row_sig: ReadSignal<FunctionBindingRow>,
    wide: Memo<bool>,
    scroll_viewport: Rc<Cell<Option<Bounds<Points>>>>,
) -> AnyElement {
    let stable_id = row_sig.with_untracked(|r| r.id.clone());
    let Some(func_id) = FunctionId::from_stable_id(&stable_id) else {
        return view().into_element();
    };

    let ui = ctx.ui;
    let recording_any = ctx.recording;
    let groups_busy = computed(move || ui.with(|p| p.groups.busy));

    let row_label = computed(move || row_sig.with(|r| r.label.clone()));
    let row_enabled = computed(move || row_sig.with(|r| r.enabled));
    let row_pending = computed(move || row_sig.with(|r| r.pending));
    let row_scope_editable = row_sig.with_untracked(|r| r.scope_editable);
    let row_scope_label = computed(move || row_sig.with(|r| r.scope_label.clone()));
    let row_gestures = computed(move || row_sig.with(|r| r.gestures.clone()));
    let row_shortcuts = computed(move || row_sig.with(|r| r.shortcuts.clone()));
    let shortcuts_len = computed(move || row_shortcuts.with(Vec::len));

    let row_busy = computed(move || recording_any.get() || groups_busy.get() || row_pending.get());

    let id_for_cap = stable_id.clone();
    let capturing_row = computed(move || ui.with(|p| p.binding.capture.function_id == id_for_cap));
    let capture_slot = computed(move || ui.with(|p| p.binding.capture.slot));
    let capture_text = computed(move || ui.with(|p| p.binding.capture.text.clone()));
    let capture_error = computed(move || {
        if capturing_row.get() {
            ui.with(|p| p.binding.capture.error.clone())
        } else {
            String::new()
        }
    });
    let has_capture_error = computed(move || !capture_error.with(String::is_empty));

    let has_slot_0 = computed(move || shortcuts_len.get() >= 1);
    let has_slot_1 = computed(move || shortcuts_len.get() >= 2);
    let show_add_btn = computed(move || row_enabled.get() && shortcuts_len.get() < 2);
    let show_unset = computed(move || !row_enabled.get() && shortcuts_len.get() == 0);

    let ctx_s0 = ctx.clone();
    let id_s0 = stable_id.clone();
    let viewport_s0 = scroll_viewport.clone();
    let slot_0_view = when(has_slot_0, move || {
        render_existing_shortcut_chip(
            &ctx_s0,
            func_id,
            &id_s0,
            0,
            row_shortcuts,
            row_label,
            row_enabled,
            row_busy,
            capturing_row,
            capture_slot,
            capture_text,
            viewport_s0.clone(),
        )
    });

    let ctx_s1 = ctx.clone();
    let id_s1 = stable_id.clone();
    let viewport_s1 = scroll_viewport.clone();
    let slot_1_view = when(has_slot_1, move || {
        render_existing_shortcut_chip(
            &ctx_s1,
            func_id,
            &id_s1,
            1,
            row_shortcuts,
            row_label,
            row_enabled,
            row_busy,
            capturing_row,
            capture_slot,
            capture_text,
            viewport_s1.clone(),
        )
    });

    let ctx_add = ctx.clone();
    let id_add = stable_id.clone();
    let viewport_add = scroll_viewport.clone();
    let add_view = when(show_add_btn, move || {
        render_add_shortcut_chip(
            &ctx_add,
            func_id,
            &id_add,
            shortcuts_len,
            row_label,
            row_busy,
            capturing_row,
            capture_slot,
            capture_text,
            viewport_add.clone(),
        )
    });

    let ctx_unset = ctx.clone();
    let unset_view = when(show_unset, move || {
        let ctx_inner = ctx_unset.clone();
        caption(move || SharedString::from(ctx_inner.tr("shortcuts.unset"))).opacity(0.5)
    });

    let shortcuts_row = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(rems(0.5))
        .child(slot_0_view)
        .child(slot_1_view)
        .child(add_view)
        .child(unset_view);

    let shortcut_column = view()
        .test_id(&format!("binding-shortcuts-{stable_id}"))
        .flex_1()
        .min_w(px(0.0))
        .gap(rems(0.25))
        .child(shortcuts_row)
        .child(when(has_capture_error, move || {
            ActionAlert::error(move || SharedString::from(capture_error.get()))
                .test_id("binding-capture-error")
        }));

    let gestures_id = stable_id.clone();
    let gestures_column = view()
        .test_id(&format!("binding-function-{stable_id}"))
        .w(rems(15.0))
        .flex_shrink_0()
        .gap(rems(0.25))
        .style_when(move || !row_enabled.get(), |s| s.opacity(0.5))
        .child(dynamic(move || {
            let list = row_gestures.get();
            let mut col = view().w_full().gap(rems(0.25));
            for (idx, GestureAction { gesture, action }) in list.into_iter().enumerate() {
                col = col.child(
                    view()
                        .test_id(&format!("gesture-{gestures_id}-{idx}"))
                        .flex_row()
                        .items_center()
                        .min_h(rems(1.5))
                        .flex_shrink_0()
                        .gap(rems(0.5))
                        .child(
                            caption(SharedString::from(gesture))
                                .w(rems(2.5))
                                .flex_shrink_0(),
                        )
                        .child(
                            icon(IconName::ArrowRight)
                                .size(rems(1.0))
                                .color(adaptive_color(|p| p.muted_foreground)),
                        )
                        .child(
                            view()
                                .test_id(&format!("gesture-badge-{gestures_id}-{idx}"))
                                .min_w(px(0.0))
                                .max_w_full()
                                .child(
                                    Tag::new()
                                        .label(SharedString::from(action))
                                        .max_w(rems(11.0)),
                                ),
                        ),
                );
            }
            col
        }));

    let ctx_toggle = ctx.clone();
    let enabled_switch = view().w(rems(2.25)).flex_shrink_0().child(styled_switch(
        format!("binding-enabled-{stable_id}"),
        row_enabled,
        row_busy,
        move || Some(SharedString::from(row_label.get())),
        move |enabled| {
            ctx_toggle.dispatch(UiCommand::Binding(BindingCommand::SetFunctionEnabled {
                id: func_id,
                enabled,
            }));
        },
    ));

    let scope_col_width = move || -> Length {
        if wide.get() {
            rems(16.0).into()
        } else {
            rems(10.0).into()
        }
    };
    let scope_cell = render_scope_cell(
        ctx,
        func_id,
        &stable_id,
        row_scope_editable,
        row_label,
        row_scope_label,
        row_busy,
        wide,
    );

    view()
        .test_id(&format!("binding-row-{stable_id}"))
        .w_full()
        .child(
            Card::new()
                .test_id(format!("binding-{stable_id}"))
                .padding(rems(1.0))
                .gap(rems(1.0))
                .with_style(|v| {
                    v.flex_row()
                        .items_center()
                        .min_w(px(0.0))
                        .min_h(rems(4.0))
                        .py(rems(0.5))
                })
                .child(enabled_switch)
                .child(shortcut_column)
                .child(gestures_column)
                .child(
                    view()
                        .test_id(&format!("binding-scope-{stable_id}"))
                        .w(scope_col_width)
                        .flex_shrink_0()
                        .child(scope_cell),
                ),
        )
        .into_element()
}

#[allow(clippy::too_many_arguments)]
fn render_existing_shortcut_chip(
    ctx: &UiContext,
    func_id: FunctionId,
    stable_id: &str,
    slot_idx: usize,
    row_shortcuts: Memo<Vec<ShortcutItem>>,
    row_label: Memo<String>,
    row_enabled: Memo<bool>,
    row_busy: Memo<bool>,
    capturing_row: Memo<bool>,
    capture_slot: Memo<i32>,
    capture_text: Memo<String>,
    scroll_viewport: Rc<Cell<Option<Bounds<Points>>>>,
) -> AnyElement {
    let slot_i32 = slot_idx as i32;
    let is_recording = computed(move || capturing_row.get() && capture_slot.get() == slot_i32);
    let saved_text = computed(move || {
        row_shortcuts.with(|list| {
            list.get(slot_idx)
                .map(|s| s.text.clone())
                .unwrap_or_default()
        })
    });
    let display_label = computed(move || {
        SharedString::from(if is_recording.get() {
            capture_text.get()
        } else {
            saved_text.get()
        })
    });
    let disabled = computed(move || !row_enabled.get() || row_busy.get());

    // Clear the hook cancel rect only when this active slot stops recording and no other capture started.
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

    let target = CaptureTarget {
        id: func_id,
        slot: slot_idx,
    };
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

    CaptureButton::new(display_label)
        .width(Length::Auto)
        .recording(is_recording)
        .empty(false)
        .disabled(disabled)
        .clearable(row_enabled)
        .accessibility_label(move || {
            SharedString::from(ctx_a11y.tr_object("a11y.record_shortcut", &row_label.get()))
        })
        .clear_accessibility_label(move || {
            SharedString::from(ctx_rm_a11y.tr_object(
                "a11y.remove_shortcut",
                &format!("{}: {}", row_label.get(), saved_text.get()),
            ))
        })
        .cancel_accessibility_label(move || {
            SharedString::from(ctx_cancel_a11y.tr("capture.cancel_shortcut"))
        })
        .cancel_tooltip(cancel_tip)
        .test_id(format!("binding-{stable_id}-{slot_idx}"))
        .clear_test_id(format!("remove-{stable_id}-{slot_idx}"))
        .cancel_test_id(format!("capture-cancel-{stable_id}"))
        .on_press(move || {
            ctx_press.dispatch(UiCommand::Binding(BindingCommand::BeginCapture(target)));
        })
        .on_clear(move || {
            ctx_clear.dispatch(UiCommand::Binding(BindingCommand::DeleteShortcut(target)));
        })
        .on_cancel(move || {
            ctx_cancel.dispatch(UiCommand::Binding(BindingCommand::CancelCapture));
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
            // Non-recording clear buttons share the same layout hook; ignore them so they cannot
            // overwrite the active recording slot's D7-B cancel rectangle.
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

#[allow(clippy::too_many_arguments)]
fn render_add_shortcut_chip(
    ctx: &UiContext,
    func_id: FunctionId,
    stable_id: &str,
    shortcuts_len: Memo<usize>,
    row_label: Memo<String>,
    row_busy: Memo<bool>,
    capturing_row: Memo<bool>,
    capture_slot: Memo<i32>,
    capture_text: Memo<String>,
    scroll_viewport: Rc<Cell<Option<Bounds<Points>>>>,
) -> AnyElement {
    let is_recording =
        computed(move || capturing_row.get() && capture_slot.get() == shortcuts_len.get() as i32);
    let ctx_lbl = ctx.clone();
    let display_label = computed(move || {
        SharedString::from(if is_recording.get() {
            capture_text.get()
        } else {
            ctx_lbl.tr("shortcuts.add")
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
    let ctx_cancel_a11y = ctx.clone();
    let ctx_press = ctx.clone();
    let ctx_cancel = ctx.clone();
    let ctx_kd = ctx.clone();
    let ctx_ku = ctx.clone();
    let ctx_layout = ctx.clone();
    let cancel_tip = SharedString::from(ctx.tr("capture.cancel_shortcut"));

    CaptureButton::new(display_label)
        .width(Length::Auto)
        .recording(is_recording)
        .empty(move || !is_recording.get())
        .disabled(row_busy)
        .clearable(false)
        .accessibility_label(move || {
            SharedString::from(ctx_a11y.tr_object("a11y.add_shortcut", &row_label.get()))
        })
        .cancel_accessibility_label(move || {
            SharedString::from(ctx_cancel_a11y.tr("capture.cancel_shortcut"))
        })
        .cancel_tooltip(cancel_tip)
        .test_id(format!("binding-add-{stable_id}"))
        .cancel_test_id(format!("capture-cancel-{stable_id}"))
        .on_press(move || {
            let slot = shortcuts_len.get_untracked();
            ctx_press.dispatch(UiCommand::Binding(BindingCommand::BeginCapture(
                CaptureTarget { id: func_id, slot },
            )));
        })
        .on_cancel(move || {
            ctx_cancel.dispatch(UiCommand::Binding(BindingCommand::CancelCapture));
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

#[allow(clippy::too_many_arguments)]
fn render_scope_cell(
    ctx: &UiContext,
    func_id: FunctionId,
    stable_id: &str,
    scope_editable: bool,
    row_label: Memo<String>,
    row_scope_label: Memo<String>,
    row_busy: Memo<bool>,
    wide: Memo<bool>,
) -> AnyElement {
    if !scope_editable {
        let ctx_all = ctx.clone();
        return caption(move || SharedString::from(ctx_all.tr("common.all_apps"))).into_element();
    }

    let ui = ctx.ui;
    let saving_scopes = ctx.saving_scopes;
    let scope_assignments = ctx.scope_assignments;
    let ctx_opts = ctx.clone();
    let options = computed(move || {
        let all_apps = ctx_opts.tr("common.all_apps");
        let mut opts = vec![ScopeOption::all_apps(all_apps)];
        ui.with(|p| {
            for g in &p.groups.groups {
                opts.push(ScopeOption::group(g.id.clone(), g.name.clone()));
            }
        });
        opts
    });
    let selected = computed(move || {
        scope_assignments.with(|map| map.get(&func_id).cloned().unwrap_or_default())
    });
    let disabled =
        computed(move || row_busy.get() || saving_scopes.with(|set| set.contains(&func_id)));

    let ctx_inner = ctx.clone();
    let stable_id = stable_id.to_owned();
    // `ScopePicker::visible_limit` is static, so rebuild only when crossing the 1100pt breakpoint.
    dynamic(move || {
        let visible_limit = if wide.get() { 2 } else { 1 };
        let ctx_a11y = ctx_inner.clone();
        let ctx_more = ctx_inner.clone();
        let ctx_change = ctx_inner.clone();
        let trigger_tid = format!("scope-{stable_id}");
        let group_tid = format!("scope-group-{stable_id}");
        untracked(move || {
            ScopePicker::new(options, selected)
                .visible_limit(visible_limit)
                .overflow_formatter(move |count| {
                    SharedString::from(ctx_more.tr_count("bindings.more_scopes", count))
                })
                .accessibility_label(move || {
                    SharedString::from(ctx_a11y.tr_object(
                        "a11y.scope",
                        &format!("{}: {}", row_label.get(), row_scope_label.get()),
                    ))
                })
                .disabled(disabled)
                .test_id(group_tid)
                .trigger_test_id(trigger_tid)
                .on_change(move |next: &BTreeSet<String>| {
                    if disabled.get_untracked() {
                        return;
                    }
                    let groups: BTreeSet<String> =
                        next.iter().filter(|id| !id.is_empty()).cloned().collect();
                    if selected.get_untracked() == groups {
                        return;
                    }
                    ctx_change.dispatch(UiCommand::Scope(func_id, groups));
                })
        })
    })
    .into_element()
}

pub(super) fn styled_switch(
    id: String,
    checked: Memo<bool>,
    disabled: Memo<bool>,
    accessibility_label: impl Fn() -> Option<SharedString> + 'static,
    on_change: impl Fn(bool) + 'static,
) -> AnyElement {
    switch()
        .checked(checked)
        .disabled(disabled)
        .accessibility_label(accessibility_label)
        .on_change(move |enabled: &bool| on_change(*enabled))
        .test_id(&id)
        .flex_row()
        .items_center()
        .rounded_full()
        .select_none()
        .focus_visible(|s| {
            s.ring(px(2.0))
                .ring_color(adaptive_color(|p| p.ring))
                .ring_offset(px(1.0))
                .ring_offset_color(adaptive_color(|p| p.group_box))
        })
        .disabled_style(|s| s.opacity(0.5))
        .track_style(|s| {
            s.w(rems(2.25))
                .h(rems(1.25))
                .p(px(2.0))
                .flex_row()
                .items_center()
                .rounded_full()
                .bg(adaptive_color(|p| p.switch))
                .checked(|c| c.bg(adaptive_color(|p| p.primary)))
                .transition_colors()
                .duration(150.0)
        })
        .thumb_style(|s| {
            s.size(rems(1.0))
                .rounded_full()
                .bg(adaptive_color(|p| p.primary_foreground))
                .shadow_sm()
                .checked(|c| c.translate_x(rems(1.0)))
                .transition_transform()
                .duration(150.0)
        })
        .into_element()
}

fn caption(label: impl IntoReactive<SharedString>) -> Text {
    text(label)
        .text_size(DESCRIPTION)
        .text_color(adaptive_color(|p| p.muted_foreground))
        .truncate()
}
