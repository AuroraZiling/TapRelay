use crate::presenter::feedback::FeedbackKind;
use nsh_core::prelude::*;
use taprelay_ui::{ProgressToast, ToastController, ToastHost};

use super::context::UiContext;

pub fn push_feedback(toasts: ToastController, kind: FeedbackKind, message: String) {
    if message.is_empty() {
        return;
    }
    match kind {
        FeedbackKind::Info => toasts.info(message),
        FeedbackKind::Success => toasts.success(message),
        FeedbackKind::Warning => toasts.warning(message),
        FeedbackKind::Error => toasts.error(message),
    }
}

pub fn set_progress(toasts: ToastController, message: String) {
    if message.is_empty() {
        toasts.clear_progress();
    } else {
        toasts.set_progress(Some(ProgressToast::new(message)));
    }
}

pub fn render_toast_host(ctx: &UiContext) -> AnyElement {
    let label = ctx.clone();
    let toasts = ctx.toasts;
    let dismiss = computed(move || label.tr("common.dismiss"));
    dynamic(move || {
        ToastHost::new(toasts)
            .bottom_offset(rems(4.5))
            .close_accessibility_label(dismiss.get())
            .test_id("toast-host")
    })
    .into_element()
}
