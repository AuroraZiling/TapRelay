//! Nonactivating AppKit status panel
use block2::RcBlock;
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSPanel, NSScreen, NSStatusWindowLevel, NSTextAlignment,
    NSTextField, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, NSTimer};
use std::{
    cell::RefCell,
    ptr::NonNull,
    rc::Rc,
    time::{Duration, Instant},
};

const FADE: Duration = Duration::from_millis(150);
const FRAME_INTERVAL_SECS: f64 = 0.016;

struct State {
    main_thread: MainThreadMarker,
    panel: Retained<NSPanel>,
    label: Retained<NSTextField>,
    entered: Option<Instant>,
    until: Option<Instant>,
    visible: bool,
    timer: Option<Retained<NSTimer>>,
}

impl State {
    fn disarm_timer(&mut self) {
        if let Some(timer) = self.timer.take() {
            timer.invalidate();
        }
    }

    fn hide(&mut self) {
        self.disarm_timer();
        self.panel.orderOut(None);
        self.visible = false;
        self.entered = None;
        self.until = None;
    }

    fn alpha(&self, now: Instant) -> Option<f64> {
        let until = self.until?;
        if now >= until + FADE {
            return None;
        }
        let entered = self.entered.unwrap_or(now);
        let entrance =
            (now.saturating_duration_since(entered).as_secs_f64() / FADE.as_secs_f64()).min(1.0);
        let entrance = 1.0 - (1.0 - entrance).powi(3);
        let exit = if now > until {
            1.0 - now.duration_since(until).as_secs_f64() / FADE.as_secs_f64()
        } else {
            1.0
        };
        Some((entrance * exit).clamp(0.0, 1.0))
    }

    fn tick(&mut self) {
        if !self.visible {
            self.disarm_timer();
            return;
        }
        match self.alpha(Instant::now()) {
            Some(alpha) => self.panel.setAlphaValue(alpha),
            None => self.hide(),
        }
    }
}

pub struct Overlay {
    state: Rc<RefCell<State>>,
}
impl Overlay {
    pub fn new() -> std::io::Result<Self> {
        let main_thread = MainThreadMarker::new()
            .ok_or_else(|| std::io::Error::other("Overlay requires app main thread"))?;
        let frame = NSRect::new(NSPoint::new(0., 0.), NSSize::new(600., 48.));
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(main_thread),
            frame,
            NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        panel.setLevel(NSStatusWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        panel.setIgnoresMouseEvents(true);
        panel.setHidesOnDeactivate(false);
        // Retained owns the panel
        unsafe {
            panel.setReleasedWhenClosed(false);
        }
        let label = NSTextField::labelWithString(&NSString::from_str(""), main_thread);
        label.setFrame(NSRect::new(NSPoint::new(16., 14.), NSSize::new(568., 24.)));
        label.setAlignment(NSTextAlignment::Center);
        panel
            .contentView()
            .ok_or_else(|| std::io::Error::other("Overlay has no content view"))?
            .addSubview(&label);
        Ok(Self {
            state: Rc::new(RefCell::new(State {
                main_thread,
                panel,
                label,
                entered: None,
                until: None,
                visible: false,
                timer: None,
            })),
        })
    }
    pub fn update(
        &mut self,
        _locale: &str,
        (prefix, device, suffix): (&str, &str, &str),
        background: [u8; 3],
        foreground: [u8; 3],
        duration: Option<Duration>,
    ) -> std::io::Result<()> {
        let now = Instant::now();
        let needs_timer = {
            let mut state = self.state.borrow_mut();
            if duration.is_none() && !state.visible {
                return Ok(());
            }
            state
                .label
                .setStringValue(&NSString::from_str(&format!("{prefix}{device}{suffix}")));
            state.panel.setBackgroundColor(Some(&color(background)));
            state.label.setTextColor(Some(&color(foreground)));
            if !state.visible
                && let Some(screen) = NSScreen::mainScreen(state.main_thread)
            {
                let frame = screen.visibleFrame();
                state.panel.setFrameOrigin(NSPoint::new(
                    frame.origin.x + (frame.size.width - 600.) / 2.,
                    frame.origin.y + 36.,
                ));
            }
            if let Some(duration) = duration {
                if !state.visible || state.until.is_none_or(|until| now >= until + FADE) {
                    state.entered = Some(now);
                }
                state.until = Some(now + duration);
            }
            state.visible = true;
            if let Some(alpha) = state.alpha(now) {
                state.panel.setAlphaValue(alpha);
            }
            state.panel.orderFrontRegardless();
            state.timer.is_none()
        };
        if needs_timer {
            let weak = Rc::downgrade(&self.state);
            let block = RcBlock::new(move |timer: NonNull<NSTimer>| {
                if let Some(state) = weak.upgrade() {
                    if let Ok(mut state) = state.try_borrow_mut() {
                        state.tick();
                    }
                } else {
                    // SAFETY: NSTimer passes a valid non-null reference to itself for the duration of the block.
                    unsafe { timer.as_ref() }.invalidate();
                }
            });
            // SAFETY: Overlay is confined to the main thread (`MainThreadMarker`), so the run-loop timer only executes this block on the main thread.
            let timer = unsafe {
                NSTimer::scheduledTimerWithTimeInterval_repeats_block(
                    FRAME_INTERVAL_SECS,
                    true,
                    &block,
                )
            };
            self.state.borrow_mut().timer = Some(timer);
        }
        Ok(())
    }
    pub fn hide(&mut self) {
        self.state.borrow_mut().hide();
    }
    pub fn is_visible(&self) -> bool {
        self.state.borrow().visible
    }
    pub fn tick(&mut self) -> std::io::Result<()> {
        self.state.borrow_mut().tick();
        Ok(())
    }
}
fn color(rgb: [u8; 3]) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(
        rgb[0] as f64 / 255.,
        rgb[1] as f64 / 255.,
        rgb[2] as f64 / 255.,
        1.,
    )
}
impl Drop for Overlay {
    fn drop(&mut self) {
        let mut state = self.state.borrow_mut();
        state.hide();
        state.panel.close();
    }
}
