use std::rc::Rc;

use nsh_base::{ScrollbarLook, ScrollbarMode, ScrollbarMotion, ScrollbarTheme, button};
use nsh_core::{AccessibilityCurrent, FadingEdge, prelude::*};

use crate::{
    icons::{IconName, icon},
    theme::{RADIUS_SM_PT, adaptive_color},
    typography::{DESCRIPTION, TITLE},
};

pub struct BreadcrumbItem {
    pub label: SharedString,
    pub on_press: Option<Rc<dyn Fn()>>,
    pub test_id: Option<SharedString>,
}

impl BreadcrumbItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            on_press: None,
            test_id: None,
        }
    }

    pub fn on_press(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_press = Some(Rc::new(handler));
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }
}

pub struct Breadcrumbs {
    items: Vec<BreadcrumbItem>,
    accessibility_label: Option<SharedString>,
    test_id: Option<SharedString>,
}

impl Breadcrumbs {
    pub fn new(items: impl IntoIterator<Item = BreadcrumbItem>) -> Self {
        Self {
            items: items.into_iter().collect(),
            accessibility_label: None,
            test_id: None,
        }
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }
}

impl IntoElement for Breadcrumbs {
    fn into_element(self) -> AnyElement {
        let total = self.items.len();
        let mut nav = view()
            .flex_row()
            .items_center()
            .gap(rems(0.375))
            .role(AccessibilityRole::Navigation);

        if let Some(lbl) = self.accessibility_label {
            nav = nav.label(lbl);
        }
        if let Some(id) = self.test_id {
            nav = nav.test_id(&id);
        }

        for (idx, item) in self.items.into_iter().enumerate() {
            let is_last = idx + 1 == total;
            if idx > 0 {
                nav = nav.child(
                    icon(IconName::ChevronRight)
                        .small()
                        .color(adaptive_color(|p| p.muted_foreground)),
                );
            }

            if !is_last && let Some(on_press) = item.on_press {
                let mut crumb_btn = button()
                    .px(rems(0.25))
                    .py(rems(0.125))
                    .rounded(px(RADIUS_SM_PT))
                    .cursor_pointer()
                    .bg(AdaptiveColor::TRANSPARENT)
                    .hover(|s| s.bg(adaptive_color(|p| p.button_hover)))
                    .focus_visible(|s| s.ring(px(2.0)).ring_color(adaptive_color(|p| p.ring)))
                    .on_press(move || on_press())
                    .child(
                        text(item.label)
                            .text_size(TITLE)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(adaptive_color(|p| p.muted_foreground)),
                    );
                if let Some(id) = item.test_id {
                    crumb_btn = crumb_btn.test_id(&id);
                }
                nav = nav.child(crumb_btn);
            } else {
                let mut heading = text(item.label)
                    .role(AccessibilityRole::Header)
                    .accessibility_level(1u32)
                    .accessibility_state(AccessibilityState {
                        current: is_last.then_some(AccessibilityCurrent::Page),
                        ..AccessibilityState::default()
                    })
                    .text_size(TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(adaptive_color(|p| p.foreground));
                if let Some(id) = item.test_id {
                    heading = heading.test_id(&id);
                }
                nav = nav.child(heading);
            }
        }

        nav.into_element()
    }
}

pub struct PageHeader {
    title: Option<Reactive<SharedString>>,
    breadcrumbs: Option<Breadcrumbs>,
    badge: Option<AnyElement>,
    description: Option<Reactive<SharedString>>,
    status_row: Option<AnyElement>,
    actions: Vec<AnyElement>,
    test_id: Option<SharedString>,
}

impl Default for PageHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl PageHeader {
    pub fn new() -> Self {
        Self {
            title: None,
            breadcrumbs: None,
            badge: None,
            description: None,
            status_row: None,
            actions: Vec::new(),
            test_id: None,
        }
    }

    pub fn title(mut self, title: impl IntoReactive<SharedString>) -> Self {
        self.title = Some(title.into_reactive());
        self
    }

    pub fn breadcrumbs(mut self, breadcrumbs: Breadcrumbs) -> Self {
        self.breadcrumbs = Some(breadcrumbs);
        self
    }

    pub fn badge(mut self, badge: impl IntoElement) -> Self {
        self.badge = Some(badge.into_element());
        self
    }

    pub fn description(mut self, description: impl IntoReactive<SharedString>) -> Self {
        self.description = Some(description.into_reactive());
        self
    }

    pub fn status_row(mut self, row: impl IntoElement) -> Self {
        self.status_row = Some(row.into_element());
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_element());
        self
    }

    pub fn actions(mut self, items: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.actions
            .extend(items.into_iter().map(IntoElement::into_element));
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }
}

impl IntoElement for PageHeader {
    fn into_element(self) -> AnyElement {
        let mut left = view().flex_row().items_center().gap(rems(0.5));
        if let Some(crumbs) = self.breadcrumbs {
            left = left.child(crumbs);
        } else if let Some(title) = self.title {
            left = left.child(
                text(move || title.get())
                    .role(AccessibilityRole::Header)
                    .accessibility_level(1u32)
                    .text_size(TITLE)
                    .text_color(adaptive_color(|p| p.foreground)),
            );
        }
        if let Some(badge) = self.badge {
            left = left.child(badge);
        }

        let mut top_row = view()
            .w_full()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(rems(0.75))
            .child(left);

        if !self.actions.is_empty() {
            let mut actions_row = view().flex_row().items_center().gap(rems(0.5));
            for action in self.actions {
                actions_row = actions_row.child(action);
            }
            top_row = top_row.child(actions_row);
        }

        let mut root = view().w_full().gap(rems(0.375)).child(top_row);
        if let Some(desc) = self.description {
            root = root.child(
                text(move || desc.get())
                    .text_size(DESCRIPTION)
                    .text_color(adaptive_color(|p| p.muted_foreground)),
            );
        }
        if let Some(status_row) = self.status_row {
            root = root.child(status_row);
        }
        if let Some(id) = self.test_id {
            root = root.test_id(&id);
        }

        root.into_element()
    }
}

pub fn taprelay_scrollbar_theme(always_show: bool) -> ScrollbarTheme {
    let mut look = ScrollbarLook::default();
    look.class = Some("w-3 p-0.5".into());
    look.thumb_class = Some(
        "w-full rounded-full bg-scrollbar-thumb hover:bg-scrollbar-thumb-hover active:bg-scrollbar-thumb-hover transition-colors"
            .into(),
    );

    let mut horiz_look = ScrollbarLook::default();
    horiz_look.class = Some("h-3 p-0.5".into());
    horiz_look.thumb_class = Some(
        "h-full rounded-full bg-scrollbar-thumb hover:bg-scrollbar-thumb-hover active:bg-scrollbar-thumb-hover transition-colors"
            .into(),
    );

    let mut theme = ScrollbarTheme::default();
    theme.mode = if always_show {
        ScrollbarMode::Always
    } else {
        ScrollbarMode::Hover
    };
    let mut motion = ScrollbarMotion::default();
    motion.idle = 1500.0;
    motion.enter = 120.0;
    motion.exit = 180.0;
    theme.motion = motion;
    theme.min_thumb_length = px(40.0);
    theme.vertical = Some(look);
    theme.horizontal = Some(horiz_look);
    theme
}

pub fn empty_state() -> View {
    view()
        .w_full()
        .flex_grow(1.0)
        .items_center()
        .justify_center()
        .text_center()
        .gap(rems(0.5))
}

pub struct PageScroll {
    always_show_scrollbar: bool,
    padding: Length,
    gap: Length,
    fading_edge: FadingEdge,
    element_ref: Option<ElementRef>,
    test_id: Option<SharedString>,
    children: Vec<AnyElement>,
}

impl Default for PageScroll {
    fn default() -> Self {
        Self::new()
    }
}

impl PageScroll {
    pub fn new() -> Self {
        Self {
            always_show_scrollbar: false,
            padding: rems(1.5).into(),
            gap: rems(1.0).into(),
            fading_edge: FadingEdge::both(px(12.0)),
            element_ref: None,
            test_id: None,
            children: Vec::new(),
        }
    }

    pub fn always_show_scrollbar(mut self, always: bool) -> Self {
        self.always_show_scrollbar = always;
        self
    }

    pub fn padding(mut self, padding: impl Into<Length>) -> Self {
        self.padding = padding.into();
        self
    }

    pub fn gap(mut self, gap: impl Into<Length>) -> Self {
        self.gap = gap.into();
        self
    }

    pub fn fading_edge(mut self, edge: FadingEdge) -> Self {
        self.fading_edge = edge;
        self
    }

    pub fn element_ref(mut self, handle: &ElementRef) -> Self {
        self.element_ref = Some(*handle);
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }

    pub fn children(mut self, items: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.children
            .extend(items.into_iter().map(IntoElement::into_element));
        self
    }
}

impl IntoElement for PageScroll {
    fn into_element(self) -> AnyElement {
        let mut content = view().w_full().flex_grow(1.0).p(self.padding).gap(self.gap);
        for child in self.children {
            content = content.child(child);
        }

        let fading_edge = self.fading_edge;
        let mut sc = scroll()
            .flex_1()
            .w_full()
            .fading_edge_length(move || fading_edge)
            .scrollbar(taprelay_scrollbar_theme(self.always_show_scrollbar))
            .child(content);

        if let Some(handle) = &self.element_ref {
            sc = sc.element_ref(handle);
        }
        if let Some(id) = self.test_id {
            sc = sc.test_id(&id);
        }

        sc.into_element()
    }
}
