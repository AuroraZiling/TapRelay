use std::rc::Rc;

use nsh_base::button;
use nsh_core::{Checked, prelude::*};

use crate::{
    components::button::styled_tooltip,
    icons::{IconName, icon},
    theme::{Palette, RADIUS_MD_PT, RADIUS_SM_PT, adaptive_color},
    typography::CONTROL_SMALL,
};

type KeyHandler = Rc<dyn Fn(&KeyEvent)>;
type CancelLayoutHandler = Rc<dyn Fn(Option<Bounds<Points>>)>;

pub struct CaptureButton {
    label: Reactive<SharedString>,
    recording: Reactive<bool>,
    empty: Reactive<bool>,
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
    pub fn new(label: impl IntoReactive<SharedString>) -> Self {
        Self {
            label: label.into_reactive(),
            recording: Reactive::Static(false),
            empty: Reactive::Static(false),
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

    pub fn recording(mut self, recording: impl IntoReactive<bool>) -> Self {
        self.recording = recording.into_reactive();
        self
    }

    pub fn empty(mut self, empty: impl IntoReactive<bool>) -> Self {
        self.empty = empty.into_reactive();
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
        let empty = computed(move || self.empty.get());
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
            } else if empty.get() {
                adaptive_color(|p| p.muted_foreground)
            } else {
                adaptive_color(|p| p.foreground)
            }
        };

        let pill_bg = move || {
            if recording.get() {
                adaptive_color(Palette::selected_tint_bg)
            } else {
                adaptive_color(|p| p.secondary)
            }
        };

        let pill_border = move || {
            if recording.get() {
                adaptive_color(|p| p.primary)
            } else {
                adaptive_color(|p| p.border)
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

        let mut main_btn = button()
            .disabled(move || effective_disabled.get())
            .selected(move || recording.get())
            .accessibility_label(move || {
                let text_val = label.get();
                Some(match a11y_label {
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
            .max_w_full()
            .h(rems(2.0))
            .pl(rems(0.625))
            .pr(move || {
                if show_action.get() {
                    rems(1.875)
                } else {
                    rems(0.625)
                }
            })
            .min_w(move || {
                if show_action.get() {
                    rems(3.5)
                } else {
                    rems(0.0)
                }
            })
            .flex_row()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS_MD_PT))
            .bg(pill_bg)
            .border_1()
            .border_color(pill_border)
            .cursor_pointer()
            .select_none()
            .transition_colors()
            .duration(120.0)
            .hover(move |s| {
                s.bg(move || {
                    if recording.get() {
                        adaptive_color(Palette::selected_tint_hover_bg)
                    } else {
                        adaptive_color(|p| p.secondary_hover)
                    }
                })
            })
            .focus_visible(|s| s.ring(px(2.0)).ring_color(adaptive_color(|p| p.ring)))
            .disabled_style(|s| s.opacity(0.5))
            .child(
                text(move || label.get())
                    .min_w(px(0.0))
                    .text_size(CONTROL_SMALL)
                    .text_color(pill_fg)
                    .truncate(),
            );

        main_btn = main_btn.element_ref(&main_ref);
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

            if let Some(cleanup_cb) = on_cancel_layout.clone() {
                cleanup(move || cleanup_cb(None));
            }

            dynamic(move || {
                let is_cancel = action_mode.get().unwrap_or(false);
                let btn_key = if is_cancel {
                    "capture-cancel"
                } else {
                    "capture-clear"
                };
                let label_memo = if is_cancel { cancel_a11y } else { clear_a11y };
                let mut x_btn = button()
                    .key(btn_key)
                    .element_ref(&cancel_ref)
                    .accessibility_label(move || label_memo.map(|l| l.get()))
                    .size(rems(1.25))
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .rounded(px(RADIUS_SM_PT))
                    .cursor_pointer()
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

                let mut holder = view()
                    .key(btn_key)
                    .absolute()
                    .right(rems(0.25))
                    .top_0()
                    .bottom_0()
                    .flex_row()
                    .items_center()
                    .child(x_btn);
                if let Some(layout_cb) = on_cancel_layout.clone() {
                    holder = holder.on_layout(move |_: &Bounds<Points>| {
                        let cb = layout_cb.clone();
                        spawn(async move {
                            let root_bounds = cancel_ref
                                .measure()
                                .await
                                .map(|m| Bounds::new(m.page, m.frame.size));
                            cb(root_bounds);
                        });
                    });
                }
                holder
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
