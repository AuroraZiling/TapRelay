use std::{sync::Arc, time::Duration};

use nsh_base::{
    Anchor, ToastManager, ToastMotion, ToastOptions, ToastStackState, ToastTransitionStatus, toast,
    toast_stack,
};
use nsh_core::{AccessibilityValue, LiveRegion, prelude::*, time::now};

use crate::{
    components::button::Button,
    icons::{IconName, icon},
    theme::{RADIUS_LG_PT, adaptive_color},
    typography::{BODY_SMALL, DESCRIPTION_SMALL},
};

pub const DEFAULT_FEEDBACK_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToastTone {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

impl ToastTone {
    pub const fn icon(self) -> IconName {
        match self {
            Self::Info => IconName::Info,
            Self::Success => IconName::CircleCheck,
            Self::Warning => IconName::TriangleAlert,
            Self::Error => IconName::CircleX,
        }
    }

    pub fn color(self) -> AdaptiveColor {
        match self {
            Self::Info => adaptive_color(|p| p.info),
            Self::Success => adaptive_color(|p| p.success),
            Self::Warning => adaptive_color(|p| p.warning),
            Self::Error => adaptive_color(|p| p.danger),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackToast {
    pub tone: ToastTone,
    pub title: Option<SharedString>,
    pub message: SharedString,
    pub dedup_key: Option<SharedString>,
    pub timeout: Duration,
}

impl FeedbackToast {
    pub fn new(tone: ToastTone, message: impl Into<SharedString>) -> Self {
        Self {
            tone,
            title: None,
            message: message.into(),
            dedup_key: None,
            timeout: DEFAULT_FEEDBACK_TIMEOUT,
        }
    }

    pub fn info(message: impl Into<SharedString>) -> Self {
        Self::new(ToastTone::Info, message)
    }

    pub fn success(message: impl Into<SharedString>) -> Self {
        Self::new(ToastTone::Success, message)
    }

    pub fn warning(message: impl Into<SharedString>) -> Self {
        Self::new(ToastTone::Warning, message)
    }

    pub fn error(message: impl Into<SharedString>) -> Self {
        Self::new(ToastTone::Error, message)
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn dedup_key(mut self, key: impl Into<SharedString>) -> Self {
        self.dedup_key = Some(key.into());
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn effective_key(&self) -> SharedString {
        self.dedup_key
            .clone()
            .unwrap_or_else(|| self.message.clone())
    }

    pub fn accessible_summary(&self) -> SharedString {
        match &self.title {
            Some(title) if !title.is_empty() => format!("{title}: {}", self.message).into(),
            _ => self.message.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressToast {
    pub title: Option<SharedString>,
    pub message: SharedString,
}

impl ProgressToast {
    pub fn new(message: impl Into<SharedString>) -> Self {
        Self {
            title: None,
            message: message.into(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn accessible_summary(&self) -> SharedString {
        match &self.title {
            Some(title) if !title.is_empty() => format!("{title}: {}", self.message).into(),
            _ => self.message.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ToastKey {
    Feedback(SharedString),
    Progress,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToastEntry {
    Feedback(FeedbackToast),
    Progress(ProgressToast),
}

impl ToastEntry {
    pub fn accessible_summary(&self) -> SharedString {
        match self {
            Self::Feedback(f) => f.accessible_summary(),
            Self::Progress(p) => p.accessible_summary(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleToast {
    pub key: ToastKey,
    pub entry: ToastEntry,
    pub status: ToastTransitionStatus,
}

#[derive(Clone, Copy)]
pub struct ToastController {
    manager: Stored<ToastManager<ToastKey, ToastEntry>>,
    shown: Signal<Vec<VisibleToast>>,
    stack_state: ToastStackState,
}

impl Default for ToastController {
    fn default() -> Self {
        Self::new()
    }
}

impl ToastController {
    pub fn new() -> Self {
        Self {
            manager: stored(ToastManager::new(ToastMotion::sonner())),
            shown: signal(Vec::new()),
            stack_state: ToastStackState::new(),
        }
    }

    fn sync(self) {
        let next = self.manager.with(|m| {
            m.visible(5)
                .map(|(k, v, status)| VisibleToast {
                    key: k.clone(),
                    entry: v.clone(),
                    status,
                })
                .collect::<Vec<_>>()
        });
        self.shown.set(next);
    }

    pub fn push_feedback(self, feedback: FeedbackToast) {
        let key = ToastKey::Feedback(feedback.effective_key());
        let timeout = feedback.timeout;
        self.manager.with(|m| {
            m.push(
                key,
                ToastEntry::Feedback(feedback),
                ToastOptions::timeout(Some(timeout)),
                now(),
            );
        });
        self.sync();
    }

    pub fn info(self, message: impl Into<SharedString>) {
        self.push_feedback(FeedbackToast::info(message));
    }

    pub fn success(self, message: impl Into<SharedString>) {
        self.push_feedback(FeedbackToast::success(message));
    }

    pub fn warning(self, message: impl Into<SharedString>) {
        self.push_feedback(FeedbackToast::warning(message));
    }

    pub fn error(self, message: impl Into<SharedString>) {
        self.push_feedback(FeedbackToast::error(message));
    }

    pub fn set_progress(self, progress: Option<ProgressToast>) {
        let changed = self.manager.with(|m| match progress {
            Some(toast_value) => {
                m.push(
                    ToastKey::Progress,
                    ToastEntry::Progress(toast_value),
                    ToastOptions::timeout(None),
                    now(),
                );
                true
            }
            None => m.dismiss(&ToastKey::Progress, now()),
        });
        if changed {
            self.sync();
        }
    }

    pub fn show_progress(self, message: impl Into<SharedString>) {
        self.set_progress(Some(ProgressToast::new(message)));
    }

    pub fn clear_progress(self) {
        self.set_progress(None);
    }

    pub fn dismiss(self, key: &ToastKey) {
        if self.manager.with(|m| m.dismiss(key, now())) {
            self.sync();
        }
    }

    pub fn dismiss_all(self) {
        let dismissed = self.manager.with(|m| m.dismiss_all(now()));
        if !dismissed.is_empty() {
            self.sync();
        }
    }

    pub fn advance(self) {
        let paused = untracked(|| self.stack_state.is_expanded());
        if self.manager.with(|m| m.advance(now(), paused).changed) {
            self.sync();
        }
    }

    pub fn visible(self) -> Vec<VisibleToast> {
        self.shown.get()
    }
}

pub struct ToastHost {
    controller: ToastController,
    placement: Anchor,
    bottom_offset: Option<Length>,
    close_accessibility_label: Option<SharedString>,
    test_id: Option<SharedString>,
}

impl ToastHost {
    pub fn new(controller: ToastController) -> Self {
        Self {
            controller,
            placement: Anchor::BottomRight,
            bottom_offset: None,
            close_accessibility_label: None,
            test_id: None,
        }
    }

    pub fn placement(mut self, placement: Anchor) -> Self {
        self.placement = placement;
        self
    }

    pub fn bottom_offset(mut self, offset: impl Into<Length>) -> Self {
        self.bottom_offset = Some(offset.into());
        self
    }

    pub fn close_accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_accessibility_label = Some(label.into());
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }
}

impl IntoElement for ToastHost {
    fn into_element(self) -> AnyElement {
        let controller = self.controller;
        let shown = controller.shown;
        let has_toasts = computed(move || !shown.with(Vec::is_empty));
        let close_label = self.close_accessibility_label;
        let placement = self.placement;
        let bottom_offset = self.bottom_offset;
        let test_id = self.test_id;

        when(has_toasts, move || {
            let close_label = close_label.clone();
            set_interval(Duration::from_millis(50), move || {
                controller.advance();
            });

            let mut stack = toast_stack()
                .placement(placement)
                .state(controller.stack_state)
                .w(rems(21.0))
                .max_w_full()
                .child(each(
                    shown,
                    |item| item.key.clone(),
                    move |item, _| {
                        let close_label = close_label.clone();
                        let summary = computed(move || item.get().entry.accessible_summary());
                        let hovered = signal(false);

                        toast()
                            .role(Some(AccessibilityRole::None))
                            .transition_status(move || item.get().status)
                            .on_dismiss_request(move || {
                                let key = item.get_untracked().key;
                                controller.dismiss(&key);
                            })
                            .child(
                                view()
                                    .w_full()
                                    .flex_row()
                                    .items_center()
                                    .gap(rems(0.625))
                                    .px(rems(0.875))
                                    .py(rems(0.75))
                                    .rounded(px(RADIUS_LG_PT))
                                    .bg(adaptive_color(|p| p.popover))
                                    .border_1()
                                    .border_color(adaptive_color(|p| p.border))
                                    .shadow_lg()
                                    .role(AccessibilityRole::Status)
                                    .accessibility_live_region(|| LiveRegion::Polite)
                                    .label(move || summary.get())
                                    .accessibility_value(move || {
                                        Some(AccessibilityValue {
                                            text: Some(Arc::<str>::from(summary.get().as_ref())),
                                            ..AccessibilityValue::default()
                                        })
                                    })
                                    .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
                                    .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
                                    .child(dynamic(move || {
                                        let current = item.get();
                                        match current.entry {
                                            ToastEntry::Feedback(feedback) => {
                                                let tone_fg = feedback.tone.color();
                                                let key = current.key;
                                                let mut text_col = view().flex_1().gap(rems(0.125));
                                                if let Some(title) = feedback.title {
                                                    text_col = text_col.child(
                                                        text(title)
                                                            .text_size(BODY_SMALL)
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(adaptive_color(|p| {
                                                                p.popover_foreground
                                                            })),
                                                    );
                                                }
                                                text_col = text_col.child(
                                                    text(feedback.message)
                                                        .text_size(DESCRIPTION_SMALL)
                                                        .text_color(adaptive_color(|p| {
                                                            p.popover_foreground
                                                        })),
                                                );

                                                let mut close_btn = Button::ghost()
                                                    .xsmall()
                                                    .icon(IconName::Close)
                                                    .on_press(move || controller.dismiss(&key));
                                                if let Some(lbl) = close_label.clone() {
                                                    close_btn = close_btn.accessibility_label(lbl);
                                                }

                                                view()
                                                    .w_full()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rems(0.625))
                                                    .child(
                                                        icon(feedback.tone.icon())
                                                            .size(rems(1.0))
                                                            .color(tone_fg),
                                                    )
                                                    .child(text_col)
                                                    .child(
                                                        view()
                                                            .opacity(move || {
                                                                if hovered.get() {
                                                                    1.0_f32
                                                                } else {
                                                                    0.6_f32
                                                                }
                                                            })
                                                            .transition_opacity()
                                                            .duration(120.0)
                                                            .child(close_btn),
                                                    )
                                                    .into_element()
                                            }
                                            ToastEntry::Progress(progress) => {
                                                let spin = !reduce_motion();
                                                let mut text_col = view().flex_1().gap(rems(0.125));
                                                if let Some(title) = progress.title {
                                                    text_col = text_col.child(
                                                        text(title)
                                                            .text_size(BODY_SMALL)
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(adaptive_color(|p| {
                                                                p.popover_foreground
                                                            })),
                                                    );
                                                }
                                                text_col = text_col.child(
                                                    text(progress.message)
                                                        .text_size(DESCRIPTION_SMALL)
                                                        .text_color(adaptive_color(|p| {
                                                            p.popover_foreground
                                                        })),
                                                );

                                                view()
                                                    .w_full()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(rems(0.625))
                                                    .child(
                                                        icon(IconName::Loader)
                                                            .size(rems(1.0))
                                                            .color(adaptive_color(|p| p.primary))
                                                            .spin(spin),
                                                    )
                                                    .child(text_col)
                                                    .into_element()
                                            }
                                        }
                                    })),
                            )
                    },
                ));

            if let Some(id) = test_id.clone() {
                stack = stack.test_id(&id);
            }

            overlay()
                .absolute()
                .inset_0()
                .p(rems(1.0))
                .when(
                    bottom_offset.is_some()
                        && matches!(
                            placement,
                            Anchor::BottomRight | Anchor::BottomCenter | Anchor::BottomLeft
                        ),
                    |v| v.pb(bottom_offset.unwrap_or_else(|| rems(1.0).into())),
                )
                .pointer_events(PointerEvents::BoxNone)
                .when(
                    matches!(
                        placement,
                        Anchor::BottomRight | Anchor::BottomCenter | Anchor::BottomLeft
                    ),
                    |v| v.justify_end(),
                )
                .when(
                    matches!(
                        placement,
                        Anchor::BottomRight | Anchor::TopRight | Anchor::RightCenter
                    ),
                    |v| v.items_end(),
                )
                .when(
                    matches!(placement, Anchor::BottomCenter | Anchor::TopCenter),
                    |v| v.items_center(),
                )
                .child(stack)
        })
        .into_element()
    }
}
