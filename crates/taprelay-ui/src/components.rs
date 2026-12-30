pub mod alert;
pub mod button;
pub mod capture_button;
pub mod card;
pub mod fields;
pub mod layout;
pub mod modal;
pub mod preferences;
pub mod scope_picker;
pub mod searchable_select;
pub mod segmented;
pub mod status;
pub mod switch;
pub mod tag;
pub mod toasts;

use std::{collections::BTreeSet, rc::Rc};

use nsh_core::prelude::{Memo, Point, Points, Reactive, ReadSignal, Signal};

pub use self::{
    alert::{ActionAlert, AlertTone},
    button::{Button, ButtonSize, ButtonVariant, TooltipGroup, reactive_tooltip, styled_tooltip},
    capture_button::{CaptureButton, keycaps, output_keycaps},
    card::Card,
    fields::{checkbox_row, text_field},
    layout::{
        BreadcrumbItem, Breadcrumbs, PageHeader, PageScroll, empty_state, taprelay_scrollbar_theme,
    },
    modal::ModalCard,
    preferences::{preference_card, preference_group, preference_select},
    scope_picker::{
        ALL_APPS_SCOPE_ID, ScopeOption, ScopePicker, normalize_scope_selection,
        toggle_scope_selection,
    },
    searchable_select::{
        SearchableOption, SearchableSelect, filter_searchable_options, matches_search_query,
    },
    segmented::{SegmentOption, SegmentedControl},
    status::{
        MAX_RIPPLE_RINGS, RIPPLE_DURATION_MS, RIPPLE_PEAK_OPACITY, RIPPLE_START_DIAMETER_PT,
        RippleCanvas, RippleController, RippleRingSpec, ShimmerText, StatusCard, StatusIndicator,
        StatusTone, ripple_ring_spec,
    },
    switch::{preference_switch, toggle_switch},
    tag::{Tag, TagTone},
    toasts::{
        DEFAULT_FEEDBACK_TIMEOUT, FeedbackToast, ProgressToast, ToastController, ToastEntry,
        ToastHost, ToastKey, ToastTone, VisibleToast,
    },
};

pub trait IntoCollectionProp<T> {
    fn into_collection_reactive(self) -> Reactive<T>;
}

impl<T> IntoCollectionProp<T> for Reactive<T> {
    fn into_collection_reactive(self) -> Reactive<T> {
        self
    }
}

impl<T: Clone + 'static> IntoCollectionProp<T> for Signal<T> {
    fn into_collection_reactive(self) -> Reactive<T> {
        Reactive::Bound(Rc::new(move || self.get()))
    }
}

impl<T: Clone + 'static> IntoCollectionProp<T> for Memo<T> {
    fn into_collection_reactive(self) -> Reactive<T> {
        Reactive::Bound(Rc::new(move || self.get()))
    }
}

impl<T: Clone + 'static> IntoCollectionProp<T> for ReadSignal<T> {
    fn into_collection_reactive(self) -> Reactive<T> {
        Reactive::Bound(Rc::new(move || self.get()))
    }
}

impl<T: 'static, F: Fn() -> T + 'static> IntoCollectionProp<T> for F {
    fn into_collection_reactive(self) -> Reactive<T> {
        Reactive::Bound(Rc::new(self))
    }
}

impl IntoCollectionProp<Vec<ScopeOption>> for Vec<ScopeOption> {
    fn into_collection_reactive(self) -> Reactive<Vec<ScopeOption>> {
        Reactive::Static(self)
    }
}

impl IntoCollectionProp<BTreeSet<String>> for BTreeSet<String> {
    fn into_collection_reactive(self) -> Reactive<BTreeSet<String>> {
        Reactive::Static(self)
    }
}

impl IntoCollectionProp<Vec<SearchableOption>> for Vec<SearchableOption> {
    fn into_collection_reactive(self) -> Reactive<Vec<SearchableOption>> {
        Reactive::Static(self)
    }
}

pub trait IntoSelectionProp<V> {
    fn into_selection_reactive(self) -> Reactive<V>;
}

impl<V> IntoSelectionProp<V> for Reactive<V> {
    fn into_selection_reactive(self) -> Reactive<V> {
        self
    }
}

impl<V: Clone + 'static> IntoSelectionProp<V> for Signal<V> {
    fn into_selection_reactive(self) -> Reactive<V> {
        Reactive::Bound(Rc::new(move || self.get()))
    }
}

impl<V: Clone + 'static> IntoSelectionProp<V> for Memo<V> {
    fn into_selection_reactive(self) -> Reactive<V> {
        Reactive::Bound(Rc::new(move || self.get()))
    }
}

impl<V: Clone + 'static> IntoSelectionProp<V> for ReadSignal<V> {
    fn into_selection_reactive(self) -> Reactive<V> {
        Reactive::Bound(Rc::new(move || self.get()))
    }
}

impl<V: 'static, F: Fn() -> V + 'static> IntoSelectionProp<V> for F {
    fn into_selection_reactive(self) -> Reactive<V> {
        Reactive::Bound(Rc::new(self))
    }
}

pub trait IntoPointProp {
    fn into_point_reactive(self) -> Reactive<Point<Points>>;
}

impl IntoPointProp for Point<Points> {
    fn into_point_reactive(self) -> Reactive<Point<Points>> {
        Reactive::Static(self)
    }
}

impl IntoPointProp for Reactive<Point<Points>> {
    fn into_point_reactive(self) -> Reactive<Point<Points>> {
        self
    }
}

impl IntoPointProp for Signal<Point<Points>> {
    fn into_point_reactive(self) -> Reactive<Point<Points>> {
        Reactive::Bound(Rc::new(move || self.get()))
    }
}

impl IntoPointProp for Memo<Point<Points>> {
    fn into_point_reactive(self) -> Reactive<Point<Points>> {
        Reactive::Bound(Rc::new(move || self.get()))
    }
}

impl IntoPointProp for ReadSignal<Point<Points>> {
    fn into_point_reactive(self) -> Reactive<Point<Points>> {
        Reactive::Bound(Rc::new(move || self.get()))
    }
}

impl<F: Fn() -> Point<Points> + 'static> IntoPointProp for F {
    fn into_point_reactive(self) -> Reactive<Point<Points>> {
        Reactive::Bound(Rc::new(self))
    }
}
