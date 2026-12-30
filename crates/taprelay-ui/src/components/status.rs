use std::{f32::consts::TAU, rc::Rc};

use nsh_core::{LiveRegion, prelude::*};

use crate::{
    components::{IntoPointProp, card::Card},
    theme::adaptive_color,
    typography::{BODY_SMALL, DESCRIPTION, DESCRIPTION_SMALL, TITLE_SMALL},
};

pub const MAX_RIPPLE_RINGS: usize = 16;
pub const RIPPLE_DURATION_MS: f32 = 800.0;
pub const RIPPLE_START_DIAMETER_PT: f32 = 10.0;
pub const RIPPLE_PEAK_OPACITY: f32 = 0.45;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatusTone {
    Connected,
    Connecting,
    #[default]
    Disconnected,
    Warning,
    Error,
    Neutral,
}

nsh_core::static_reactive!(StatusTone: StatusTone);

impl StatusTone {
    pub fn color(self) -> AdaptiveColor {
        match self {
            Self::Connected => adaptive_color(|p| p.success),
            Self::Connecting => adaptive_color(|p| p.primary),
            Self::Disconnected | Self::Neutral => adaptive_color(|p| p.muted_foreground),
            Self::Warning => adaptive_color(|p| p.warning_signal),
            Self::Error => adaptive_color(|p| p.danger),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RippleRingSpec {
    pub diameter: Points,
    pub radius: Points,
    pub opacity: f32,
}

pub fn ripple_ring_spec(progress: f32, container: Size<Points>) -> RippleRingSpec {
    let p = progress.clamp(0.0, 1.0);
    let max_diameter = 2.0 * container.width.0.hypot(container.height.0);
    let span = (max_diameter - RIPPLE_START_DIAMETER_PT).max(0.0);
    let diameter = RIPPLE_START_DIAMETER_PT + span * p;
    let opacity = RIPPLE_PEAK_OPACITY * (1.0 - p);
    RippleRingSpec {
        diameter: px(diameter),
        radius: px(diameter * 0.5),
        opacity,
    }
}

#[derive(Clone, Copy)]
pub struct RippleController {
    rings: [AnimatedValue; MAX_RIPPLE_RINGS],
    cursor: Stored<usize>,
}

impl Default for RippleController {
    fn default() -> Self {
        Self::new()
    }
}

impl RippleController {
    pub fn new() -> Self {
        Self {
            rings: std::array::from_fn(|_| animated_value(1.0)),
            cursor: stored(0usize),
        }
    }

    pub fn pulse(self) {
        if untracked(reduce_motion) {
            return;
        }
        let idx = self.cursor.with(|c| {
            let current = *c % MAX_RIPPLE_RINGS;
            *c = c.wrapping_add(1);
            current
        });
        let ring = self.rings[idx];
        ring.set(0.0);
        let _ = ring.timing(1.0, RIPPLE_DURATION_MS, Easing::EaseOut);
    }

    pub fn clear(self) {
        for ring in self.rings {
            ring.set(1.0);
        }
    }
}

pub struct RippleCanvas {
    controller: RippleController,
    center: Reactive<Point<Points>>,
    tone: Reactive<StatusTone>,
    test_id: Option<SharedString>,
}

impl RippleCanvas {
    pub fn new(controller: RippleController) -> Self {
        Self {
            controller,
            center: Reactive::Static(point(px(24.0), px(24.0))),
            tone: Reactive::Static(StatusTone::Connected),
            test_id: None,
        }
    }

    pub fn center(mut self, center: impl IntoPointProp) -> Self {
        self.center = center.into_point_reactive();
        self
    }

    pub fn tone(mut self, tone: impl IntoReactive<StatusTone>) -> Self {
        self.tone = tone.into_reactive();
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }
}

impl IntoElement for RippleCanvas {
    fn into_element(self) -> AnyElement {
        let controller = self.controller;
        let center_prop = self.center;
        let tone_prop = self.tone;
        let canvas_size = signal(size(px(320.0), px(120.0)));

        let mut el = canvas(move || {
            if reduce_motion() {
                return Painter::new();
            }
            let sz = canvas_size.get();
            let center = center_prop.get();
            let end_spec = ripple_ring_spec(1.0, sz);
            let start_radius = RIPPLE_START_DIAMETER_PT * 0.5;
            let end_radius = end_spec.radius.0.max(start_radius + 1.0);
            let base = tone_prop.get().color();
            let peak_color = base.opacity(RIPPLE_PEAK_OPACITY);
            let zero_color = base.opacity(0.0);

            let mut painter = Painter::new().line_width(1.5);
            for ring in &controller.rings {
                let radius = ring.interpolate(&[0.0, 1.0], &[start_radius, end_radius]);
                let stroke_paint = ring
                    .interpolate_colors(&[0.0, 0.999, 1.0], &[peak_color, zero_color, zero_color]);
                painter = painter
                    .begin_path()
                    .stroke_style(&stroke_paint)
                    .arc(center.x, center.y, &radius, 0.0, TAU)
                    .stroke();
            }
            painter
        })
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::None)
        .on_layout(move |b: &Bounds<Points>| canvas_size.set(b.size));

        if let Some(id) = self.test_id {
            el = el.test_id(&id);
        }

        el.into_element()
    }
}

pub struct StatusIndicator {
    tone: Reactive<StatusTone>,
    label: Reactive<SharedString>,
    on_dot_layout: Option<Rc<dyn Fn(Bounds<Points>)>>,
    test_id: Option<SharedString>,
}

impl StatusIndicator {
    pub fn new(
        tone: impl IntoReactive<StatusTone>,
        label: impl IntoReactive<SharedString>,
    ) -> Self {
        Self {
            tone: tone.into_reactive(),
            label: label.into_reactive(),
            on_dot_layout: None,
            test_id: None,
        }
    }

    pub fn on_dot_layout(mut self, handler: impl Fn(Bounds<Points>) + 'static) -> Self {
        self.on_dot_layout = Some(Rc::new(handler));
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }
}

impl IntoElement for StatusIndicator {
    fn into_element(self) -> AnyElement {
        let tone = computed(move || self.tone.get());
        let label = computed(move || self.label.get());

        let mut dot = view()
            .size(rems(0.5))
            .rounded_full()
            .transition_colors()
            .duration(120.0)
            .flex_shrink_0()
            .bg(move || tone.get().color());

        if let Some(cb) = self.on_dot_layout {
            dot = dot.on_layout(move |b: &Bounds<Points>| cb(*b));
        }

        let mut row = view()
            .flex_row()
            .items_center()
            .gap(rems(0.5))
            .role(AccessibilityRole::Status)
            .accessibility_live_region(|| LiveRegion::Polite)
            .label(move || label.get())
            .child(dot)
            .child(
                text(move || label.get())
                    .text_size(BODY_SMALL)
                    .text_color(move || {
                        if matches!(tone.get(), StatusTone::Disconnected | StatusTone::Neutral) {
                            adaptive_color(|p| p.muted_foreground)
                        } else {
                            adaptive_color(|p| p.foreground)
                        }
                    }),
            );

        if let Some(id) = self.test_id {
            row = row.test_id(&id);
        }

        row.into_element()
    }
}

pub struct StatusCard {
    leading: Option<AnyElement>,
    caption: Option<Reactive<SharedString>>,
    heading: Reactive<SharedString>,
    tone: Reactive<StatusTone>,
    status_label: Reactive<SharedString>,
    ripples: Option<RippleController>,
    actions: Option<AnyElement>,
    extra: Option<AnyElement>,
    test_id: Option<SharedString>,
}

impl StatusCard {
    pub fn new(
        heading: impl IntoReactive<SharedString>,
        tone: impl IntoReactive<StatusTone>,
        status_label: impl IntoReactive<SharedString>,
    ) -> Self {
        Self {
            leading: None,
            caption: None,
            heading: heading.into_reactive(),
            tone: tone.into_reactive(),
            status_label: status_label.into_reactive(),
            ripples: None,
            actions: None,
            extra: None,
            test_id: None,
        }
    }

    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_element());
        self
    }

    pub fn caption(mut self, caption: impl IntoReactive<SharedString>) -> Self {
        self.caption = Some(caption.into_reactive());
        self
    }

    pub fn ripples(mut self, controller: RippleController) -> Self {
        self.ripples = Some(controller);
        self
    }

    pub fn actions(mut self, actions: impl IntoElement) -> Self {
        self.actions = Some(actions.into_element());
        self
    }

    pub fn extra(mut self, extra: impl IntoElement) -> Self {
        self.extra = Some(extra.into_element());
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }
}

impl IntoElement for StatusCard {
    fn into_element(self) -> AnyElement {
        let heading = self.heading;
        let tone = computed(move || self.tone.get());
        let status_label = self.status_label;
        let content_origin = signal(point(px(20.0), px(16.0)));
        let left_col_origin = signal(point(px(0.0), px(0.0)));
        let status_row_origin = signal(point(px(0.0), px(44.0)));
        let dot_center_local = signal(point(px(5.0), px(10.0)));
        let ripple_center = computed(move || {
            let co = content_origin.get();
            let lo = left_col_origin.get();
            let ro = status_row_origin.get();
            let dc = dot_center_local.get();
            point(co.x + lo.x + ro.x + dc.x, co.y + lo.y + ro.y + dc.y)
        });

        let mut left_col = view()
            .flex_1()
            .min_w(px(0.0))
            .gap(rems(0.3125))
            .on_layout(move |b: &Bounds<Points>| left_col_origin.set(b.origin));
        if let Some(caption) = self.caption {
            left_col = left_col.child(
                text(move || caption.get())
                    .text_size(DESCRIPTION)
                    .text_color(adaptive_color(|p| p.muted_foreground)),
            );
        }
        left_col = left_col
            .child(
                text(move || heading.get())
                    .role(AccessibilityRole::Header)
                    .accessibility_level(2u32)
                    .text_size(TITLE_SMALL)
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .text_color(adaptive_color(|p| p.foreground)),
            )
            .child(
                view()
                    .on_layout(move |b: &Bounds<Points>| status_row_origin.set(b.origin))
                    .child(
                        StatusIndicator::new(move || tone.get(), status_label).on_dot_layout(
                            move |b: Bounds<Points>| {
                                dot_center_local.set(b.center());
                            },
                        ),
                    ),
            );

        if let Some(extra) = self.extra {
            left_col = left_col.child(extra);
        }

        let mut content_row = view()
            .w_full()
            .flex_row()
            .items_center()
            .justify_between()
            .px(rems(1.25))
            .py(rems(1.0))
            .gap(rems(1.0))
            .on_layout(move |b: &Bounds<Points>| content_origin.set(b.origin));
        if let Some(leading) = self.leading {
            content_row = content_row.child(leading);
        }
        content_row = content_row.child(left_col);

        if let Some(actions) = self.actions {
            content_row = content_row.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.5))
                    .child(actions),
            );
        }

        let mut card = Card::new()
            .padding(px(0.0))
            .gap(px(0.0))
            .overflow_hidden()
            .with_style(|v| v.relative());

        if let Some(ripples) = self.ripples {
            card = card.child(
                RippleCanvas::new(ripples)
                    .center(ripple_center)
                    .tone(move || tone.get()),
            );
        }

        card = card.child(content_row);

        if let Some(id) = self.test_id {
            card = card.test_id(id);
        }

        card.into_element()
    }
}

pub struct ShimmerText {
    content: Reactive<SharedString>,
    active: Reactive<bool>,
    font_size: Length,
    test_id: Option<SharedString>,
}

impl ShimmerText {
    pub fn new(content: impl IntoReactive<SharedString>) -> Self {
        Self {
            content: content.into_reactive(),
            active: Reactive::Static(true),
            font_size: DESCRIPTION_SMALL.into(),
            test_id: None,
        }
    }

    pub fn active(mut self, active: impl IntoReactive<bool>) -> Self {
        self.active = active.into_reactive();
        self
    }

    pub fn text_size(mut self, size: impl Into<Length>) -> Self {
        self.font_size = size.into();
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        self.test_id = Some(id.into());
        self
    }
}

impl IntoElement for ShimmerText {
    fn into_element(self) -> AnyElement {
        let content = computed(move || self.content.get());
        let active = self.active;
        let animating = computed(move || active.get() && !reduce_motion());
        let font_size = self.font_size;
        let test_id = self.test_id;

        dynamic(move || {
            let mut el = text(move || content.get())
                .text_size(font_size)
                .text_color(adaptive_color(|p| p.muted_foreground));
            if animating.get() {
                el = el.animate_pulse();
            }
            if let Some(id) = test_id.clone() {
                el = el.test_id(&id);
            }
            el
        })
        .into_element()
    }
}
