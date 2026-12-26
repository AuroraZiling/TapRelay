use nsh_core::prelude::*;
use taprelay_ui::{FeedbackToast, ProgressToast, ToastController, ToastHost};

use super::context::UiContext;

pub fn push_feedback(toasts: ToastController, message: String) {
    if !message.is_empty() {
        toasts.push_feedback(FeedbackToast::info(message));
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
    ToastHost::new(ctx.toasts)
        .bottom_offset(rems(4.5))
        .close_accessibility_label("Close")
        .test_id("toast-host")
        .into_element()
}
