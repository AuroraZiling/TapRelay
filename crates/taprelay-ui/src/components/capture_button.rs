use std::rc::Rc;

use nsh_base::button;
use nsh_core::{Checked, prelude::*};

use crate::{
    components::button::{reactive_tooltip, styled_tooltip},
    icons::{Icon, IconName, icon},
    theme::{Palette, RADIUS_LG_PT, RADIUS_MD_PT, RADIUS_SM_PT, adaptive_color},
    typography::{BODY, CONTROL_LINE_HEIGHT, CONTROL_SMALL, DESCRIPTION_COMPACT, TITLE_SMALL},
};

pub fn keycaps(keys: Vec<String>) -> View {
    let compact = keys.len() <= 3 && keys.iter().all(|key| key.chars().count() <= 5);
    view()
        .flex_row()
        .when(!compact, |row| row.flex_wrap())
        .items_center()
        .max_w_full()
        .gap(rems(0.25))
        .children(keys.into_iter().map(|key| {
            view()
                .min_w(rems(1.5))
                .h(rems(1.5))
                .px(rems(0.4375))
                .items_center()
                .justify_center()
                .rounded(px(RADIUS_SM_PT))
                .border_1()
                .border_b(px(2.0))
                .border_color(adaptive_color(Palette::keycap_border))
                .bg(adaptive_color(Palette::keycap_bg))
                .child(
                    text(key)
                        .text_size(CONTROL_SMALL)
                        .line_height(CONTROL_LINE_HEIGHT)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(adaptive_color(|p| p.foreground))
                        .truncate(),
                )
        }))
}

pub fn output_keycaps(keys: Vec<String>) -> View {
    view()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap(rems(0.25))
        .children(keys.into_iter().map(|key| {
            view()
                .min_w(rems(1.375))
                .h(rems(1.375))
                .px(rems(0.4375))
                .items_center()
                .justify_center()
                .rounded(px(RADIUS_SM_PT))
                .border_1()
                .border_color(adaptive_color(|p| {
                    p.primary.opacity(if p.is_dark { 0.30 } else { 0.24 })
                }))
                .bg(adaptive_color(Palette::selected_tint_bg))
                .child(
                    text(key)
                        .text_size(DESCRIPTION_COMPACT)
                        .line_height(CONTROL_LINE_HEIGHT)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(adaptive_color(|p| p.primary))
                        .truncate(),
                )
        }))
}

fn inline_keycaps(keys: &[String], accent: bool) -> View {
    view()
        .flex_row()
        .when(keys.len() > 2, |row| row.flex_wrap())
        .items_center()
        .max_w_full()
        .gap(rems(0.25))
        .children(keys.iter().cloned().map(|key| {
            view()
                .min_w(rems(1.375))
                .h(rems(1.375))
                .px(rems(0.375))
                .items_center()
                .justify_center()
                .rounded(px(RADIUS_SM_PT))
                .border_1()
                .border_b(px(1.5))
                .border_color(if accent {
                    adaptive_color(|p| p.primary.opacity(0.45))
                } else {
                    adaptive_color(Palette::keycap_border)
                })
                .bg(if accent {
                    adaptive_color(Palette::selected_tint_bg)
                } else {
                    adaptive_color(Palette::keycap_bg)
                })
                .child(
                    text(key)
                        .text_size(DESCRIPTION_COMPACT)
                        .line_height(CONTROL_LINE_HEIGHT)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if accent {
                            adaptive_color(|p| p.primary)
                        } else {
                            adaptive_color(|p| p.foreground)
                        })
                        .truncate(),
                )
        }))
}

struct EditorKeycaps {
    output: bool,
    primary_icon: Box<dyn Fn() -> Option<Icon>>,
}

impl EditorKeycaps {
    fn render(&self, keys: Vec<String>, recording: bool) -> View {
        let count = keys.len();
        let compact = count >= 3 || keys.iter().any(|key| key.chars().count() > 8);
        let gap = if compact { rems(0.25) } else { rems(0.5) };
        view()
            .max_w_full()
            .flex_row()
            .when(count >= 3, |row| row.flex_wrap())
            .items_center()
            .justify_center()
            .gap(gap)
            .children(keys.into_iter().enumerate().map(|(index, key)| {
                let last = index + 1 == count;
                let accent = last && self.output && !recording;
                let foreground = if accent {
                    adaptive_color(|p| p.primary)
                } else {
                    adaptive_color(|p| p.foreground)
                };
                let cap = view()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .min_w(if compact { rems(2.25) } else { rems(3.25) })
                    .h(if compact { rems(2.5) } else { rems(3.125) })
                    .px(if compact { rems(0.5) } else { rems(0.9375) })
                    .gap(rems(0.375))
                    .rounded(px(RADIUS_LG_PT))
                    .border_1()
                    .border_b(px(4.0))
                    .border_color(if accent {
                        adaptive_color(|p| p.primary.opacity(0.52))
                    } else {
                        adaptive_color(Palette::keycap_border)
                    })
                    .bg(if accent {
                        adaptive_color(Palette::selected_tint_bg)
                    } else {
                        adaptive_color(Palette::keycap_bg)
                    })
                    .when(last && !recording, |cap| {
                        if let Some(glyph) = (self.primary_icon)() {
                            cap.child(glyph.small().color(foreground))
                        } else {
                            cap
                        }
                    })
                    .child(
                        text(key)
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(if compact { BODY } else { TITLE_SMALL })
                            .text_color(foreground)
                            .truncate(),
                    );
                view()
                    .flex_row()
                    .items_center()
                    .max_w_full()
                    .gap(gap)
                    .when(index > 0, |group| {
                        group.child(
                            icon(IconName::Plus)
                                .xsmall()
                                .color(adaptive_color(|p| p.muted_foreground)),
                        )
                    })
                    .child(cap)
            }))
    }
}

type KeyHandler = Rc<dyn Fn(&KeyEvent)>;
type CancelLayoutHandler = Rc<dyn Fn(Option<Bounds<Points>>)>;

const KEY_INSET: Rems = rems(0.5);

pub struct CaptureButton {
    label: Reactive<SharedString>,
    keys: Option<Rc<dyn Fn() -> Vec<String>>>,
    editor: Option<EditorKeycaps>,
    recording: Reactive<bool>,
    empty: Reactive<bool>,
    compact_add: Reactive<bool>,
    muted: Reactive<bool>,
    disabled: Reactive<bool>,
    clearable: Reactive<bool>,
    accessibility_label: Option<Reactive<SharedString>>,
    clear_accessibility_label: Option<Reactive<SharedString>>,
    cancel_accessibility_label: Option<Reactive<SharedString>>,
    clear_tooltip: Option<SharedString>,
    cancel_tooltip: Option<SharedString>,
    element_ref: Option<ElementRef>,
    cancel_element_ref: Option<ElementRef>,
    width: Option<Length>,
    test_id: Option<SharedString>,
    clear_test_id: Option<SharedString>,
    cancel_test_id: Option<SharedString>,
    on_press: Option<Rc<dyn Fn()>>,
    on_clear: Option<Rc<dyn Fn()>>,
    on_cancel: Option<Rc<dyn Fn()>>,
    on_key_down: Option<KeyHandler>,
    on_key_up: Option<KeyHandler>,
    on_cancel_layout: Option<CancelLayoutHandler>,
}

impl CaptureButton {
    pub fn read_only(keys: &[String]) -> View {
        keycaps(keys.to_vec())
    }

    pub fn new(label: impl IntoReactive<SharedString>) -> Self {
        Self {
            label: label.into_reactive(),
            keys: None,
            editor: None,
            recording: Reactive::Static(false),
            empty: Reactive::Static(false),
            compact_add: Reactive::Static(false),
            muted: Reactive::Static(false),
            disabled: Reactive::Static(false),
            clearable: Reactive::Static(false),
            accessibility_label: None,
            clear_accessibility_label: None,
            cancel_accessibility_label: None,
            clear_tooltip: None,
            cancel_tooltip: None,
            element_ref: None,
            cancel_element_ref: None,
            width: None,
            test_id: None,
            clear_test_id: None,
            cancel_test_id: None,
            on_press: None,
            on_clear: None,
            on_cancel: None,
            on_key_down: None,
            on_key_up: None,
            on_cancel_layout: None,
        }
    }

    pub fn keys(mut self, keys: impl Fn() -> Vec<String> + 'static) -> Self {
        self.keys = Some(Rc::new(keys));
        self
    }

    pub fn editor_keycaps(
        mut self,
        output: bool,
        primary_icon: impl Fn() -> Option<Icon> + 'static,
    ) -> Self {
        self.editor = Some(EditorKeycaps {
            output,
            primary_icon: Box::new(primary_icon),
        });
        self
    }

    pub fn recording(mut self, recording: impl IntoReactive<bool>) -> Self {
        self.recording = recording.into_reactive();
        self
    }

    pub fn empty(mut self, empty: impl IntoReactive<bool>) -> Self {
        self.empty = empty.into_reactive();
        self
    }

    pub fn compact_add(mut self, compact: impl IntoReactive<bool>) -> Self {
        self.compact_add = compact.into_reactive();
        self
    }

    pub fn muted(mut self, muted: impl IntoReactive<bool>) -> Self {
        self.muted = muted.into_reactive();
        self
    }

    pub fn disabled(mut self, disabled: impl IntoReactive<bool>) -> Self {
        self.disabled = disabled.into_reactive();
        self
    }

    pub fn clearable(mut self, clearable: impl IntoReactive<bool>) -> Self {
        self.clearable = clearable.into_reactive();
        self
    }

    pub fn accessibility_label(mut self, label: impl IntoReactive<SharedString>) -> Self {
        self.accessibility_label = Some(label.into_reactive());
        self
    }

    pub fn clear_accessibility_label(mut self, label: impl IntoReactive<SharedString>) -> Self {
        self.clear_accessibility_label = Some(label.into_reactive());
        self
    }

    pub fn cancel_accessibility_label(mut self, label: impl IntoReactive<SharedString>) -> Self {
        self.cancel_accessibility_label = Some(label.into_reactive());
        self
    }

    pub fn clear_tooltip(mut self, tip: impl Into<SharedString>) -> Self {
        self.clear_tooltip = Some(tip.into());
        self
    }

    pub fn cancel_tooltip(mut self, tip: impl Into<SharedString>) -> Self {
        self.cancel_tooltip = Some(tip.into());
        self
    }

    pub fn element_ref(mut self, handle: &ElementRef) -> Self {
        self.element_ref = Some(*handle);
        self
    }

    pub fn cancel_element_ref(mut self, handle: &ElementRef) -> Self {
        self.cancel_element_ref = Some(*handle);
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }

    pub fn clear_test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.clear_test_id = Some(id.into());
        self
    }

    pub fn cancel_test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.cancel_test_id = Some(id.into());
        self
    }

    pub fn on_press(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_press = Some(Rc::new(handler));
        self
    }

    pub fn on_clear(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_clear = Some(Rc::new(handler));
        self
    }

    pub fn on_cancel(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }

    pub fn on_key_down(mut self, handler: impl Fn(&KeyEvent) + 'static) -> Self {
        self.on_key_down = Some(Rc::new(handler));
        self
    }

    pub fn on_key_up(mut self, handler: impl Fn(&KeyEvent) + 'static) -> Self {
        self.on_key_up = Some(Rc::new(handler));
        self
    }

    pub fn on_cancel_layout(mut self, handler: impl Fn(Option<Bounds<Points>>) + 'static) -> Self {
        self.on_cancel_layout = Some(Rc::new(handler));
        self
    }
}

impl IntoElement for CaptureButton {
    fn into_element(self) -> AnyElement {
        let label = computed(move || self.label.get());
        let recording = computed(move || self.recording.get());
        let editor = self.editor;
        let is_editor = editor.is_some();
        let empty = computed(move || self.empty.get());
        let compact_add = computed(move || self.compact_add.get());
        let add_icon =
            computed(move || !is_editor && empty.get() && !recording.get() && compact_add.get());
        let prompt =
            computed(move || is_editor && empty.get() && !compact_add.get() && !recording.get());
        let muted = computed(move || self.muted.get());
        let disabled = computed(move || self.disabled.get());
        let clearable = computed(move || self.clearable.get());
        let effective_disabled = computed(move || disabled.get() && !recording.get());
        let a11y_label = self
            .accessibility_label
            .map(|lbl| computed(move || lbl.get()));
        let clear_a11y = self
            .clear_accessibility_label
            .map(|lbl| computed(move || lbl.get()));
        let cancel_a11y = self
            .cancel_accessibility_label
            .map(|lbl| computed(move || lbl.get()))
            .or(clear_a11y);

        let main_ref = self.element_ref.unwrap_or_else(element_ref);
        let was_recording = std::cell::Cell::new(false);
        // Suspend app-level shortcuts while recording so keystrokes reach capture intact.
        effect(move || {
            let on = recording.get();
            let prev = was_recording.replace(on);
            if on {
                nsh_core::element::suspend_shortcuts();
            }
            if on != prev {
                main_ref.focus();
            }
        });

        let pill_fg = move || {
            if recording.get() {
                adaptive_color(|p| p.primary)
            } else if empty.get() && !is_editor {
                adaptive_color(|p| p.muted_foreground)
            } else {
                adaptive_color(|p| p.foreground)
            }
        };

        // `Some(true)` = Cancel active capture; `Some(false)` = Clear saved binding; `None` = hidden.
        let action_mode = computed(move || {
            if recording.get() {
                Some(true)
            } else if clearable.get() && !disabled.get() {
                Some(false)
            } else {
                None
            }
        });
        let show_action = computed(move || action_mode.get().is_some());
        let is_saved = computed(move || !empty.get() && !recording.get());
        let key_labels = computed(move || {
            if empty.get() && !recording.get() {
                Vec::new()
            } else {
                self.keys.as_ref().map(|keys| keys()).unwrap_or_default()
            }
        });
        let pad_left = move || {
            if add_icon.get() {
                rems(0.0)
            } else if is_saved.get() {
                rems(0.25)
            } else {
                KEY_INSET
            }
        };
        let pad_right = move || {
            if show_action.get() {
                rems(1.625)
            } else if add_icon.get() {
                rems(0.0)
            } else if is_saved.get() {
                rems(0.25)
            } else {
                KEY_INSET
            }
        };

        let mut main_btn = button()
            .max_w_full()
            .min_h(move || {
                if is_editor && (!empty.get() || prompt.get()) {
                    rems(3.5)
                } else if is_editor {
                    rems(2.0)
                } else if empty.get() && !recording.get() {
                    rems(1.75)
                } else {
                    rems(1.875)
                }
            })
            .py(move || {
                if add_icon.get() {
                    rems(0.0)
                } else if is_saved.get() {
                    rems(0.1875)
                } else {
                    rems(0.25)
                }
            })
            .flex_row()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS_MD_PT))
            .bg(move || {
                if recording.get() {
                    adaptive_color(Palette::selected_tint_bg)
                } else if is_editor || empty.get() {
                    AdaptiveColor::TRANSPARENT
                } else {
                    adaptive_color(|p| p.muted)
                }
            })
            .border_1()
            .border_color(move || {
                if recording.get() {
                    adaptive_color(|p| p.primary)
                } else if is_editor {
                    AdaptiveColor::TRANSPARENT
                } else if empty.get() {
                    adaptive_color(Palette::divider)
                } else {
                    adaptive_color(Palette::card_border)
                }
            })
            .opacity(move || {
                if recording.get() || !muted.get() {
                    1.0_f32
                } else if empty.get() {
                    0.75_f32
                } else {
                    0.6_f32
                }
            })
            .select_none()
            .disabled(move || effective_disabled.get())
            .selected(move || recording.get())
            .accessibility_label(move || {
                let text_val = label.get();
                Some(match a11y_label {
                    Some(prefix) if empty.get() && !recording.get() => prefix.get(),
                    Some(prefix) => SharedString::from(format!("{}: {text_val}", prefix.get())),
                    None => text_val,
                })
            })
            .accessibility_state(move || AccessibilityState {
                pressed: Some(if recording.get() {
                    Checked::True
                } else {
                    Checked::False
                }),
                ..AccessibilityState::default()
            })
            .w_full()
            .pl(pad_left)
            .pr(pad_right)
            .min_w(move || {
                if show_action.get() {
                    rems(3.25)
                } else if add_icon.get() {
                    rems(1.75)
                } else {
                    rems(0.0)
                }
            })
            .transition_colors()
            .duration(|| if reduce_motion() { 0.0_f32 } else { 120.0 })
            .hover(move |s| {
                s.opacity(1.0)
                    .bg(move || {
                        if recording.get() {
                            adaptive_color(Palette::selected_tint_hover_bg)
                        } else if is_editor || empty.get() {
                            adaptive_color(Palette::row_hover_bg)
                        } else {
                            adaptive_color(|p| p.secondary)
                        }
                    })
                    .border_color(move || {
                        if recording.get() {
                            adaptive_color(|p| p.primary)
                        } else {
                            adaptive_color(Palette::card_border)
                        }
                    })
            })
            .active(move |s| {
                s.opacity(1.0).bg(move || {
                    if recording.get() {
                        adaptive_color(Palette::selected_tint_active_bg)
                    } else if is_editor || empty.get() {
                        adaptive_color(Palette::row_active_bg)
                    } else {
                        adaptive_color(|p| p.secondary_active)
                    }
                })
            })
            .focus_visible(|s| {
                s.opacity(1.0)
                    .ring(px(2.0))
                    .ring_color(adaptive_color(|p| p.ring))
            })
            .disabled_style(|s| s.opacity(0.5))
            .child(dynamic(move || {
                let is_rec = recording.get();
                if add_icon.get() {
                    return icon(IconName::Plus).small().color(pill_fg).into_element();
                }
                let keys = key_labels.get();
                if keys.is_empty() {
                    if prompt.get() {
                        view()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .min_w(rems(8.0))
                            .h(rems(2.875))
                            .px(rems(0.875))
                            .gap(rems(0.5))
                            .rounded(px(RADIUS_LG_PT))
                            .border_1()
                            .border_dashed()
                            .border_color(adaptive_color(|p| p.input))
                            .child(icon(IconName::Keyboard).small().color(pill_fg))
                            .child(text(label).text_size(CONTROL_SMALL).text_color(pill_fg))
                            .into_element()
                    } else if empty.get() && !is_rec {
                        view()
                            .flex_row()
                            .items_center()
                            .gap(rems(0.375))
                            .child(icon(IconName::Plus).xsmall().color(pill_fg))
                            .child(
                                text(move || label.get())
                                    .min_w(px(0.0))
                                    .text_size(CONTROL_SMALL)
                                    .line_height(CONTROL_LINE_HEIGHT)
                                    .text_color(pill_fg)
                                    .truncate(),
                            )
                            .into_element()
                    } else {
                        text(move || label.get())
                            .min_w(px(0.0))
                            .text_size(CONTROL_SMALL)
                            .line_height(CONTROL_LINE_HEIGHT)
                            .text_color(pill_fg)
                            .truncate()
                            .into_element()
                    }
                } else if let Some(style) = &editor {
                    style.render(keys, is_rec).into_element()
                } else {
                    inline_keycaps(&keys, is_rec).into_element()
                }
            }));

        main_btn = main_btn.element_ref(&main_ref);
        if is_editor && let Some(action) = a11y_label {
            main_btn = main_btn.tooltip(
                reactive_tooltip(action).disabled(move || !is_saved.get() || disabled.get()),
            );
        }
        if let Some(id) = self.test_id {
            main_btn = main_btn.test_id(&id);
        }
        if let Some(on_press) = self.on_press {
            main_btn = main_btn.on_press(move || {
                if !recording.get_untracked() && !disabled.get_untracked() {
                    on_press();
                }
            });
        }

        let stretch = self.width != Some(Length::Auto);
        let mut main_holder = view()
            .max_w_full()
            .when(stretch, |v| v.flex_1().min_w(px(0.0)))
            .capture_keys(move || {
                if recording.get() {
                    KeyCapture::All
                } else {
                    KeyCapture::None
                }
            })
            .child(main_btn);
        if let Some(on_kd) = self.on_key_down {
            main_holder = main_holder.on_key_down(move |ev: &KeyEvent| on_kd(ev));
        }
        if let Some(on_ku) = self.on_key_up {
            main_holder = main_holder.on_key_up(move |ev: &KeyEvent| on_ku(ev));
        }

        let on_clear = self.on_clear;
        let on_cancel = self.on_cancel;
        let on_cancel_layout = self.on_cancel_layout;
        let cancel_ref = self.cancel_element_ref.unwrap_or_else(element_ref);
        let clear_tip = self.clear_tooltip;
        let cancel_tip = self.cancel_tooltip.or_else(|| clear_tip.clone());
        let clear_tid = self.clear_test_id;
        let cancel_tid = self.cancel_test_id.or_else(|| clear_tid.clone());

        // Separate keyed Cancel vs Clear sibling buttons prevent D7-B mouse-down hook cancellation
        // from letting mouse-up accidentally fire `on_clear` and delete a saved shortcut.
        let clear_slot = when(show_action, move || {
            let on_clear = on_clear.clone();
            let on_cancel = on_cancel.clone();
            let on_cancel_layout = on_cancel_layout.clone();
            let clear_tip = clear_tip.clone();
            let cancel_tip = cancel_tip.clone();
            let clear_tid = clear_tid.clone();
            let cancel_tid = cancel_tid.clone();

            dynamic(move || {
                let is_cancel = action_mode.get().unwrap_or(false);
                let active_ref = if is_cancel { cancel_ref } else { element_ref() };
                let btn_key = if is_cancel {
                    "capture-cancel"
                } else {
                    "capture-clear"
                };
                let label_memo = if is_cancel { cancel_a11y } else { clear_a11y };
                let mut x_btn = button()
                    .key(btn_key)
                    .element_ref(&active_ref)
                    .accessibility_label(move || label_memo.map(|l| l.get()))
                    .size(rems(1.25))
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .rounded(px(RADIUS_SM_PT))
                    .bg(AdaptiveColor::TRANSPARENT)
                    .hover(|s| s.bg(adaptive_color(|p| p.button_hover)))
                    .active(|s| s.bg(adaptive_color(|p| p.button_active)))
                    .focus_visible(|s| s.ring(px(2.0)).ring_color(adaptive_color(|p| p.ring)))
                    .child(
                        icon(IconName::X)
                            .xsmall()
                            .color(adaptive_color(|p| p.muted_foreground)),
                    );

                let tid = if is_cancel {
                    cancel_tid.clone()
                } else {
                    clear_tid.clone()
                };
                if let Some(id) = tid {
                    x_btn = x_btn.test_id(&id);
                }

                let tip = if is_cancel {
                    cancel_tip.clone()
                } else {
                    clear_tip.clone()
                };
                if let Some(tip_text) = tip {
                    x_btn = x_btn.tooltip(styled_tooltip(tip_text));
                }

                if is_cancel {
                    if let Some(cb) = on_cancel.clone() {
                        x_btn = x_btn.on_press(move || cb());
                    }
                } else if let Some(cb) = on_clear.clone() {
                    x_btn = x_btn.on_press(move || cb());
                }

                if let Some(layout_cb) = on_cancel_layout.clone() {
                    let cleanup_cb = layout_cb.clone();
                    cleanup(move || cleanup_cb(None));
                    nsh_core::element::watch_measure(
                        move || active_ref.node(),
                        move |measurement: &Measurement, _: Size<Points>| {
                            layout_cb(Some(Bounds::new(measurement.page, measurement.frame.size)));
                        },
                    );
                }

                view()
                    .key(btn_key)
                    .absolute()
                    .right(rems(0.2))
                    .top_0()
                    .bottom_0()
                    .flex_row()
                    .items_center()
                    .child(x_btn)
            })
        });

        let mut row = view()
            .relative()
            .flex_row()
            .items_center()
            .max_w_full()
            .child(main_holder)
            .child(clear_slot);

        if let Some(w) = self.width {
            row = row.w(w);
        } else {
            row = row.w_full();
        }

        row.into_element()
    }
}
