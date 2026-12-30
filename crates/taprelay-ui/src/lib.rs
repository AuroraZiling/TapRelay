pub use nsh_base;
pub use nsh_core;

pub mod components;
pub mod contrast;
pub mod icons;
pub mod theme;
pub mod typography;

pub use crate::{
    components::{
        ALL_APPS_SCOPE_ID, ActionAlert, AlertTone, BreadcrumbItem, Breadcrumbs, Button, ButtonSize,
        ButtonVariant, CaptureButton, Card, DEFAULT_FEEDBACK_TIMEOUT, FeedbackToast,
        IntoCollectionProp, IntoPointProp, IntoSelectionProp, MAX_RIPPLE_RINGS, ModalCard,
        PageHeader, PageScroll, ProgressToast, RIPPLE_DURATION_MS, RIPPLE_PEAK_OPACITY,
        RIPPLE_START_DIAMETER_PT, RippleCanvas, RippleController, RippleRingSpec, ScopeOption,
        ScopePicker, SearchableOption, SearchableSelect, SegmentOption, SegmentedControl,
        ShimmerText, StatusCard, StatusIndicator, StatusTone, Tag, TagTone, ToastController,
        ToastEntry, ToastHost, ToastKey, ToastTone, TooltipGroup, VisibleToast, checkbox_row,
        empty_state, filter_searchable_options, keycaps, matches_search_query,
        normalize_scope_selection, output_keycaps, preference_card, preference_group,
        preference_select, preference_switch, reactive_tooltip, ripple_ring_spec, styled_tooltip,
        taprelay_scrollbar_theme, text_field, toggle_scope_selection, toggle_switch,
    },
    contrast::{alert_tinted_background, composite_over, contrast_ratio},
    icons::{
        AppIconSize, Icon, IconName, app_icon, app_icon_src, chevron_down, icon,
        raster_image_from_rgba, raster_image_from_rgba_sized,
    },
    theme::{
        LATTE_SHELL_ALPHA, MACCHIATO_SHELL_ALPHA, Palette, RADIUS_LG_PT, RADIUS_MD_PT,
        RADIUS_SM_PT, RADIUS_XL_PT, adaptive_color, current_palette, hsla_to_rgb_bytes,
        install_theme, nsh_theme, overlay_background_rgb, overlay_foreground_rgb,
        shell_nav_active_bg, shell_nav_hover_bg, shell_solid, shell_surface, shell_wash,
        theme_tokens,
    },
};

#[cfg(test)]
mod tests;
