use crate::{
    config::Geometry,
    presenter::{action::Action, presentation::WindowCommand},
};
use nsh_core::{
    desktop::{
        Backdrop, Display, DisplayId, TitleBarControls, TitleBarOptions, TitleBarStyle,
        WindowAttributes, WindowMode, WindowPosition, WindowState,
    },
    element::desktop::{WindowRef, current_window, displays, quit, window},
    prelude::*,
};

use super::{
    context::{UiCommand, UiContext},
    shell,
};

const TITLE_STRIP_PT: f32 = 40.0;
const MIN_GRAB_WIDTH_PT: f32 = 100.0;
const MIN_GRAB_HEIGHT_PT: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct NativeMonitor {
    id: DisplayId,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    scale: f32,
    primary: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct GeometrySyncKey {
    minimized: bool,
    mode: WindowMode,
    bounds: Bounds<Points>,
    content_bounds: Bounds<Points>,
    scale_factor_bits: u32,
    display: Option<DisplayId>,
    displays: Vec<(DisplayId, Bounds<Points>, u32, bool)>,
}

impl GeometrySyncKey {
    fn from_state(state: &WindowState, screen_list: &[Display]) -> Self {
        Self {
            minimized: state.minimized,
            mode: state.mode,
            bounds: state.bounds,
            content_bounds: state.content_bounds,
            scale_factor_bits: valid_scale(state.scale_factor).to_bits(),
            display: state.display,
            displays: screen_list
                .iter()
                .map(|d| {
                    (
                        d.id,
                        d.bounds,
                        valid_scale(d.scale_factor).to_bits(),
                        d.primary,
                    )
                })
                .collect(),
        }
    }
}

#[derive(Default)]
pub(crate) struct GeometryTracker {
    last_key: Option<GeometrySyncKey>,
    last_geometry: Option<Geometry>,
    #[cfg(test)]
    monitor_queries: usize,
}

impl GeometryTracker {
    pub(crate) fn sync_state(&mut self, state: &WindowState, geometry: &mut Geometry) {
        if !state.visible {
            return;
        }
        let screen_list = untracked(displays);
        self.sync_with_displays(state, &screen_list, geometry, query_native_monitors);
    }

    fn sync_with_displays(
        &mut self,
        state: &WindowState,
        screen_list: &[Display],
        geometry: &mut Geometry,
        query_monitors: impl FnOnce() -> Vec<NativeMonitor>,
    ) {
        if !state.visible {
            return;
        }
        let key = GeometrySyncKey::from_state(state, screen_list);
        if self.last_key.as_ref() == Some(&key)
            && let Some(cached) = &self.last_geometry
        {
            *geometry = cached.clone();
            return;
        }
        apply_state_to_geometry_with(state, screen_list, geometry, || {
            #[cfg(test)]
            {
                self.monitor_queries += 1;
            }
            query_monitors()
        });
        self.last_key = Some(key);
        self.last_geometry = Some(geometry.clone());
    }

    #[cfg(test)]
    pub(crate) fn monitor_query_count(&self) -> usize {
        self.monitor_queries
    }
}

pub fn render_main_window(ctx: &UiContext, initial_geometry: &Geometry) -> AnyElement {
    let default_size = size(
        px(initial_geometry.width.max(Geometry::MIN_WIDTH)),
        px(initial_geometry.height.max(Geometry::MIN_HEIGHT)),
    );
    let default_mode = if initial_geometry.maximized {
        WindowMode::Maximized
    } else {
        WindowMode::Normal
    };
    let (position, display_id) = initial_placement(initial_geometry, default_size);

    let mica_active = ctx.mica_active;
    let ctx_close = ctx.clone();
    let ctx_content = ctx.clone();

    let mut win = window()
        .id("main")
        .restore_bounds(false)
        .default_size(default_size)
        .default_mode(default_mode)
        .default_position(position)
        .attributes(move || window_attributes(mica_active.get()))
        .on_close_press(move |_| ctx_close.dispatch(UiCommand::App(Action::Close, String::new())));

    if let Some(id) = display_id {
        win = win.display(id);
    }

    win.content(move || {
        let win_ref = current_window();
        let start_hidden = ctx_content.attach_window(win_ref.clone());
        if start_hidden && !ctx_content.is_headless() {
            win_ref.hide();
        }

        let ctx_fx = ctx_content.clone();
        let win_fx = win_ref.clone();
        effect(move || {
            let Some(state) = win_fx.state() else {
                return;
            };
            let _displays = displays();
            untracked(|| {
                if state.content_bounds.size.width.0 > 0.0 {
                    ctx_fx.viewport_width.set(state.content_bounds.size.width.0);
                }
                let next_geometry = if state.visible && !ctx_fx.is_hidden() {
                    Some(ctx_fx.sync_geometry_from_state(&state))
                } else {
                    None
                };
                ctx_fx.update_window_metrics(
                    (
                        state.content_bounds.origin.x.0,
                        state.content_bounds.origin.y.0,
                    ),
                    state.scale_factor,
                    state.visible,
                    next_geometry,
                );
            });
        });

        shell::render_shell(&ctx_content)
    })
    .into_element()
}

pub(crate) fn sync_geometry_from_window(
    win_ref: &WindowRef,
    tracker: &mut GeometryTracker,
    geometry: &mut Geometry,
) {
    let Some(state) = untracked(|| win_ref.state()) else {
        return;
    };
    tracker.sync_state(&state, geometry);
}

pub(crate) fn execute_window_command(
    ctx: &UiContext,
    win_ref: Option<&WindowRef>,
    command: WindowCommand,
) {
    match command {
        WindowCommand::Show => {
            if let Some(win) = win_ref {
                win.show();
                win.focus();
            }
        }
        WindowCommand::Hide => {
            if let Some(win) = win_ref {
                win.hide();
            }
        }
        WindowCommand::Quit => {
            shutdown_and_quit(ctx);
        }
    }
}

pub(crate) fn shutdown_and_quit(ctx: &UiContext) {
    let Some(shutdown) = ctx.begin_shutdown() else {
        return;
    };
    spawn(async move {
        let _ = run_on_main_thread(move || {
            crate::platform::desktop::cleanup_ui_thread();
            if let Some((message, reporter)) = shutdown.fatal_error {
                if let Some(report) = reporter {
                    report(&message);
                } else {
                    crate::platform::desktop::show_error(&message);
                }
            }
        })
        .await;
        quit();
    });
}

fn apply_state_to_geometry_with(
    state: &WindowState,
    screen_list: &[Display],
    geometry: &mut Geometry,
    query_monitors: impl FnOnce() -> Vec<NativeMonitor>,
) {
    geometry.maximized = state.mode == WindowMode::Maximized;
    if state.mode == WindowMode::Normal && !state.minimized {
        let width = state.content_bounds.size.width.0;
        let height = state.content_bounds.size.height.0;
        if width >= Geometry::MIN_WIDTH && height >= Geometry::MIN_HEIGHT {
            geometry.width = width;
            geometry.height = height;
            let monitors = query_monitors();
            let (raw_x, raw_y) = logical_to_saved_origin(state, screen_list, &monitors);
            geometry.x = Some(raw_x);
            geometry.y = Some(raw_y);
        }
    }
}

fn window_attributes(mica_active: bool) -> WindowAttributes {
    let mut attrs = WindowAttributes::default();
    attrs.title = Some("TapRelay".to_owned());
    attrs.min_size = Some(Some(size(
        px(Geometry::MIN_WIDTH),
        px(Geometry::MIN_HEIGHT),
    )));
    attrs.close_on_press = Some(false);
    attrs.title_bar = Some(title_bar_options());

    #[cfg(windows)]
    {
        attrs.backdrop = Some(if mica_active {
            Backdrop::Sidebar
        } else {
            Backdrop::None
        });
    }
    #[cfg(not(windows))]
    {
        let _ = mica_active;
        attrs.backdrop = Some(Backdrop::None);
    }

    attrs
}

fn title_bar_options() -> TitleBarOptions {
    let mut opts = TitleBarOptions::default();
    opts.style = TitleBarStyle::Hidden;
    opts.height = Some(px(44.0));
    #[cfg(windows)]
    {
        opts.controls = TitleBarControls::App;
    }
    #[cfg(not(windows))]
    {
        opts.controls = TitleBarControls::System;
        opts.controls_offset = Some(point(px(12.0), px(15.0)));
    }
    opts
}

fn initial_placement(
    geometry: &Geometry,
    win_size: Size<Points>,
) -> (WindowPosition, Option<DisplayId>) {
    let (Some(raw_x), Some(raw_y)) = (geometry.x, geometry.y) else {
        return (WindowPosition::Center, None);
    };
    let screen_list = untracked(displays);
    let monitors = query_native_monitors();
    resolve_placement(raw_x, raw_y, win_size, &screen_list, &monitors)
}

fn resolve_placement(
    raw_x: i32,
    raw_y: i32,
    win_size: Size<Points>,
    screen_list: &[Display],
    monitors: &[NativeMonitor],
) -> (WindowPosition, Option<DisplayId>) {
    let Some(origin) = saved_to_logical_origin(raw_x, raw_y, win_size, screen_list, monitors)
    else {
        return (WindowPosition::Center, None);
    };

    if !screen_list.is_empty() {
        let matched = screen_list
            .iter()
            .find(|d| strip_grabbable(origin, win_size, d.visible_bounds));
        match matched {
            Some(display) => (WindowPosition::At(origin), Some(display.id)),
            None => (WindowPosition::Center, None),
        }
    } else {
        (WindowPosition::At(origin), None)
    }
}

fn valid_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

fn logical_to_saved_origin(
    state: &WindowState,
    displays: &[Display],
    monitors: &[NativeMonitor],
) -> (i32, i32) {
    if !monitors.is_empty()
        && let Some(display) = best_logical_display(state, displays)
        && let Some(mon) = monitors.iter().find(|m| m.id == display.id)
    {
        let scale = valid_scale(mon.scale);
        let phys_x = mon.left
            + ((state.bounds.origin.x.0 - display.bounds.origin.x.0) * scale).round() as i32;
        let phys_y = mon.top
            + ((state.bounds.origin.y.0 - display.bounds.origin.y.0) * scale).round() as i32;
        return (phys_x, phys_y);
    }
    if cfg!(windows) {
        let scale = valid_scale(state.scale_factor);
        (
            (state.bounds.origin.x.0 * scale).round() as i32,
            (state.bounds.origin.y.0 * scale).round() as i32,
        )
    } else {
        (
            state.bounds.origin.x.0.round() as i32,
            state.bounds.origin.y.0.round() as i32,
        )
    }
}

fn saved_to_logical_origin(
    raw_x: i32,
    raw_y: i32,
    win_size: Size<Points>,
    displays: &[Display],
    monitors: &[NativeMonitor],
) -> Option<Point<Points>> {
    if !monitors.is_empty() && !displays.is_empty() {
        let mon = best_native_monitor(raw_x, raw_y, win_size, monitors)?;
        let display = displays.iter().find(|d| d.id == mon.id)?;
        let scale = valid_scale(mon.scale);
        let pt_x = display.bounds.origin.x.0 + (raw_x - mon.left) as f32 / scale;
        let pt_y = display.bounds.origin.y.0 + (raw_y - mon.top) as f32 / scale;
        return Some(point(px(pt_x), px(pt_y)));
    }
    if !cfg!(windows) {
        return Some(point(px(raw_x as f32), px(raw_y as f32)));
    }
    if displays.is_empty() {
        return Some(point(px(raw_x as f32), px(raw_y as f32)));
    }
    displays
        .iter()
        .find(|d| d.primary)
        .or_else(|| displays.first())
        .map(|d| {
            let scale = valid_scale(d.scale_factor);
            point(px(raw_x as f32 / scale), px(raw_y as f32 / scale))
        })
}

fn best_logical_display<'a>(state: &WindowState, displays: &'a [Display]) -> Option<&'a Display> {
    if let Some(id) = state.display
        && let Some(found) = displays.iter().find(|d| d.id == id)
    {
        return Some(found);
    }
    let bounds = state.bounds;
    let score = |d: &Display| {
        let area = d.bounds;
        let overlap = bounds.intersect(&area);
        let visible = overlap.size.width.0.max(0.0) * overlap.size.height.0.max(0.0);
        let dx = (area.origin.x.0 - bounds.origin.x.0)
            .max(0.0)
            .max(bounds.origin.x.0 - (area.origin.x + area.size.width).0);
        let dy = (area.origin.y.0 - bounds.origin.y.0)
            .max(0.0)
            .max(bounds.origin.y.0 - (area.origin.y + area.size.height).0);
        (visible, -(dx * dx + dy * dy), d.primary)
    };
    displays.iter().max_by(|a, b| {
        let (aa, ad, ap) = score(a);
        let (ba, bd, bp) = score(b);
        aa.total_cmp(&ba).then(ad.total_cmp(&bd)).then(ap.cmp(&bp))
    })
}

fn best_native_monitor(
    raw_x: i32,
    raw_y: i32,
    win_size: Size<Points>,
    monitors: &[NativeMonitor],
) -> Option<&NativeMonitor> {
    let strip_h_pt = win_size.height.0.clamp(1.0, TITLE_STRIP_PT);
    let score = |m: &NativeMonitor| {
        let scale = valid_scale(m.scale);
        let strip_w = ((win_size.width.0 * scale).round() as i64).max(1);
        let strip_h = ((strip_h_pt * scale).round() as i64).max(1);
        let rx0 = i64::from(raw_x);
        let ry0 = i64::from(raw_y);
        let rx1 = rx0 + strip_w;
        let ry1 = ry0 + strip_h;

        let mx0 = i64::from(m.left);
        let my0 = i64::from(m.top);
        let mx1 = i64::from(m.right);
        let my1 = i64::from(m.bottom);

        let ox = (rx1.min(mx1) - rx0.max(mx0)).max(0);
        let oy = (ry1.min(my1) - ry0.max(my0)).max(0);
        let overlap = ox * oy;

        let dx = (mx0 - rx1).max(0).max(rx0 - mx1);
        let dy = (my0 - ry1).max(0).max(ry0 - my1);
        let neg_dist_sq = -(dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy)));
        (overlap, neg_dist_sq, m.primary)
    };
    monitors.iter().max_by_key(|m| score(m))
}

fn strip_grabbable(origin: Point<Points>, win_size: Size<Points>, area: Bounds<Points>) -> bool {
    let strip = Bounds::new(
        origin,
        size(win_size.width, px(win_size.height.0.min(TITLE_STRIP_PT))),
    );
    if !strip.intersects(&area) {
        return false;
    }
    let overlap = strip.intersect(&area);
    overlap.size.width.0 >= MIN_GRAB_WIDTH_PT.min(strip.size.width.0)
        && overlap.size.height.0 >= MIN_GRAB_HEIGHT_PT.min(strip.size.height.0)
}

#[cfg(windows)]
fn query_native_monitors() -> Vec<NativeMonitor> {
    use nsh_platform_windows::windows::{
        Win32::{
            Foundation::{LPARAM, RECT},
            Graphics::Gdi::{
                DISPLAY_DEVICEW, EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, HDC,
                HMONITOR, MONITORINFO, MONITORINFOEXW,
            },
            UI::{
                HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
                WindowsAndMessaging::{EDD_GET_DEVICE_INTERFACE_NAME, MONITORINFOF_PRIMARY},
            },
        },
        core::{BOOL, PCWSTR},
    };

    fn wide_to_string(units: &[u16]) -> String {
        let end = units.iter().position(|c| *c == 0).unwrap_or(units.len());
        String::from_utf16_lossy(&units[..end])
    }

    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        // SAFETY: `info` sets `cbSize` to `MONITORINFOEXW`, and `data` points to `out` on this stack frame.
        unsafe {
            if !GetMonitorInfoW(monitor, (&raw mut info).cast::<MONITORINFO>()).as_bool() {
                return true.into();
            }
            let native = info.monitorInfo.rcMonitor;
            if native.right <= native.left || native.bottom <= native.top {
                return true.into();
            }
            let (mut dpi_x, mut dpi_y) = (96u32, 96u32);
            let scale = if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y)
                .is_ok()
                && dpi_x > 0
            {
                dpi_x as f32 / 96.0
            } else {
                1.0
            };
            let device_name = PCWSTR(info.szDevice.as_ptr());
            let mut device = DISPLAY_DEVICEW {
                cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            let stable =
                if EnumDisplayDevicesW(device_name, 0, &mut device, EDD_GET_DEVICE_INTERFACE_NAME)
                    .as_bool()
                    && device.DeviceID[0] != 0
                {
                    wide_to_string(&device.DeviceID)
                } else {
                    wide_to_string(&info.szDevice)
                };
            let out = &mut *(data.0 as *mut Vec<NativeMonitor>);
            out.push(NativeMonitor {
                id: DisplayId::from_name(stable.as_bytes()),
                left: native.left,
                top: native.top,
                right: native.right,
                bottom: native.bottom,
                scale,
                primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
            true.into()
        }
    }

    let mut out = Vec::new();
    // SAFETY: `collect` only accesses `out` synchronously during `EnumDisplayMonitors`.
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(collect), LPARAM((&raw mut out) as isize));
    }
    out
}

#[cfg(not(windows))]
fn query_native_monitors() -> Vec<NativeMonitor> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use nsh_core::desktop::WindowPlacement;

    use super::*;

    fn make_display(id: u64, x: f32, y: f32, w: f32, h: f32, scale: f32, primary: bool) -> Display {
        let rect = Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
        let mut d = Display::new(DisplayId(id), rect, rect, primary);
        d.scale_factor = scale;
        d
    }

    #[test]
    fn mixed_dpi_windows_coordinates_round_trip_across_secondary_and_negative_monitors() {
        let displays = vec![
            make_display(1, 0.0, 0.0, 1920.0, 1080.0, 1.0, true),
            make_display(2, 1920.0, 0.0, 1920.0, 1080.0, 1.5, false),
            make_display(3, -1920.0, 0.0, 1920.0, 1080.0, 1.25, false),
        ];
        let monitors = vec![
            NativeMonitor {
                id: DisplayId(1),
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
                scale: 1.0,
                primary: true,
            },
            NativeMonitor {
                id: DisplayId(2),
                left: 1920,
                top: 0,
                right: 4800,
                bottom: 1620,
                scale: 1.5,
                primary: false,
            },
            NativeMonitor {
                id: DisplayId(3),
                left: -2400,
                top: 0,
                right: 0,
                bottom: 1350,
                scale: 1.25,
                primary: false,
            },
        ];
        let win_size = size(px(950.0), px(550.0));

        for (expected_id, raw_x, raw_y) in [
            (DisplayId(1), 160, 120),
            (DisplayId(2), 2370, 180),
            (DisplayId(2), 1913, 40),
            (DisplayId(3), -2100, 150),
        ] {
            let (pos, matched_id) = resolve_placement(raw_x, raw_y, win_size, &displays, &monitors);
            assert_eq!(matched_id, Some(expected_id));
            let WindowPosition::At(origin) = pos else {
                panic!("expected WindowPosition::At for ({raw_x}, {raw_y})");
            };
            let bounds = Bounds::new(origin, win_size);
            let mut state =
                WindowState::new(bounds, WindowPlacement::new(WindowMode::Normal, bounds));
            state.display = matched_id;
            state.scale_factor = displays
                .iter()
                .find(|d| Some(d.id) == matched_id)
                .unwrap()
                .scale_factor;

            let (saved_x, saved_y) = logical_to_saved_origin(&state, &displays, &monitors);
            assert_eq!((saved_x, saved_y), (raw_x, raw_y));
        }

        let (offscreen_pos, offscreen_id) =
            resolve_placement(9000, 4000, win_size, &displays, &monitors);
        assert_eq!(offscreen_pos, WindowPosition::Center);
        assert_eq!(offscreen_id, None);
    }

    #[test]
    fn geometry_tracker_skips_monitor_queries_while_stationary_and_updates_on_every_change() {
        let displays = vec![
            make_display(1, 0.0, 0.0, 1920.0, 1080.0, 1.0, true),
            make_display(2, 1920.0, 0.0, 1920.0, 1080.0, 1.5, false),
            make_display(3, -1920.0, 0.0, 1920.0, 1080.0, 1.25, false),
        ];
        let monitors = vec![
            NativeMonitor {
                id: DisplayId(1),
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
                scale: 1.0,
                primary: true,
            },
            NativeMonitor {
                id: DisplayId(2),
                left: 1920,
                top: 0,
                right: 4800,
                bottom: 1620,
                scale: 1.5,
                primary: false,
            },
            NativeMonitor {
                id: DisplayId(3),
                left: -2400,
                top: 0,
                right: 0,
                bottom: 1350,
                scale: 1.25,
                primary: false,
            },
        ];
        let make_state =
            |x: f32, y: f32, w: f32, h: f32, scale: f32, display: u64, mode: WindowMode| {
                let bounds = Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
                let mut state = WindowState::new(bounds, WindowPlacement::new(mode, bounds));
                state.scale_factor = scale;
                state.display = Some(DisplayId(display));
                state.visible = true;
                state
            };

        let mut tracker = GeometryTracker::default();
        let mut geometry = Geometry::default();

        // 1. Initial sync queries monitors once; 20 subsequent stationary ticks do 0 queries.
        let initial = make_state(160.0, 120.0, 950.0, 550.0, 1.0, 1, WindowMode::Normal);
        tracker.sync_with_displays(&initial, &displays, &mut geometry, || monitors.clone());
        assert_eq!(tracker.monitor_query_count(), 1);
        assert_eq!((geometry.x, geometry.y), (Some(160), Some(120)));
        assert_eq!((geometry.width, geometry.height), (950.0, 550.0));
        assert!(!geometry.maximized);

        for _ in 0..20 {
            tracker.sync_with_displays(&initial, &displays, &mut geometry, || monitors.clone());
        }
        assert_eq!(
            tracker.monitor_query_count(),
            1,
            "stationary window must not re-enumerate monitors"
        );

        // 2. Moving the window triggers 1 query and updates saved coordinates.
        let moved = make_state(240.0, 180.0, 950.0, 550.0, 1.0, 1, WindowMode::Normal);
        tracker.sync_with_displays(&moved, &displays, &mut geometry, || monitors.clone());
        assert_eq!(tracker.monitor_query_count(), 2);
        assert_eq!((geometry.x, geometry.y), (Some(240), Some(180)));

        // 3. Resizing triggers 1 query and updates size.
        let resized = make_state(240.0, 180.0, 1100.0, 620.0, 1.0, 1, WindowMode::Normal);
        tracker.sync_with_displays(&resized, &displays, &mut geometry, || monitors.clone());
        assert_eq!(tracker.monitor_query_count(), 3);
        assert_eq!((geometry.width, geometry.height), (1100.0, 620.0));

        // 4. Moving across to secondary 150% DPI display updates physical origin accurately.
        let cross_screen = make_state(2220.0, 120.0, 1100.0, 620.0, 1.5, 2, WindowMode::Normal);
        tracker.sync_with_displays(&cross_screen, &displays, &mut geometry, || monitors.clone());
        assert_eq!(tracker.monitor_query_count(), 4);
        assert_eq!((geometry.x, geometry.y), (Some(2370), Some(180)));

        // 5. Maximizing preserves restored bounds and avoids unnecessary monitor enumeration.
        let maximized = make_state(1920.0, 0.0, 1920.0, 1080.0, 1.5, 2, WindowMode::Maximized);
        tracker.sync_with_displays(&maximized, &displays, &mut geometry, || monitors.clone());
        assert_eq!(tracker.monitor_query_count(), 4);
        assert!(geometry.maximized);
        assert_eq!((geometry.x, geometry.y), (Some(2370), Some(180)));
        assert_eq!((geometry.width, geometry.height), (1100.0, 620.0));

        // 6. Restoring onto negative-coordinate display queries once and updates coordinates.
        let restored = make_state(-1680.0, 120.0, 950.0, 550.0, 1.25, 3, WindowMode::Normal);
        tracker.sync_with_displays(&restored, &displays, &mut geometry, || monitors.clone());
        assert_eq!(tracker.monitor_query_count(), 5);
        assert!(!geometry.maximized);
        assert_eq!((geometry.x, geometry.y), (Some(-2100), Some(150)));
        assert_eq!((geometry.width, geometry.height), (950.0, 550.0));
    }
}
