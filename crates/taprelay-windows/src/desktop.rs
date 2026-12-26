//! Windows shell integration, isolated from the UI and application state model.
mod shell_features;
use super::native::{OwnedRegistryKey, OwnedWindow};
use std::{
    collections::VecDeque,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            Registry::*,
            SystemInformation::OSVERSIONINFOW,
            Threading::*,
        },
        UI::{Input::KeyboardAndMouse::GetAsyncKeyState, Shell::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, s, w},
};
static EVENTS: Mutex<VecDeque<DesktopEvent>> = Mutex::new(VecDeque::new());
static SETTING_GENERATION: AtomicU64 = AtomicU64::new(0);
static MICA: MicaState = MicaState(Mutex::new(None));
const ACTIVATE: u32 = WM_APP + 71;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesktopEvent {
    Show,
    Toggle,
    Quit,
    Resume,
}
fn emit(e: DesktopEvent) {
    if let Ok(mut q) = EVENTS.lock() {
        q.push_back(e);
    }
}
pub fn events() -> Vec<DesktopEvent> {
    for event in TrayIconEvent::receiver().try_iter() {
        if let Some(event) = tray_event(&event) {
            emit(event);
        }
    }
    for event in MenuEvent::receiver().try_iter() {
        if let Some(event) = menu_event(event.id.as_ref()) {
            emit(event);
        }
    }
    EVENTS
        .lock()
        .map(|mut q| q.drain(..).collect())
        .unwrap_or_default()
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn any_input_held() -> bool {
    unsafe {
        (1..=254)
            .filter(|k| !matches!(k, 3 | 7))
            .any(|k| GetAsyncKeyState(k) < 0)
    }
}
pub fn virtual_key_for_character(ch: char) -> Option<u8> {
    let ch = u16::try_from(ch as u32).ok()?;
    let key = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::VkKeyScanW(ch) };
    (key != -1).then_some((key & 0xff) as u8)
}
pub fn ui_input_is_injected() -> bool {
    use windows::Win32::UI::Input::*;
    let mut source = INPUT_MESSAGE_SOURCE::default();
    unsafe { GetCurrentInputMessageSource(&mut source).is_ok() && source.originId == IMO_INJECTED }
}
pub fn activate_existing() -> bool {
    unsafe {
        if let Ok(hwnd) = FindWindowW(w!("TapRelay.Desktop.v2"), None) {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
            return PostMessageW(Some(hwnd), ACTIVATE, WPARAM(0), LPARAM(0)).is_ok();
        }
    }
    false
}
fn is_resume(wp: WPARAM) -> bool {
    wp.0 == PBT_APMRESUMEAUTOMATIC as usize || wp.0 == PBT_APMRESUMESUSPEND as usize
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    MICA.on_message(msg, wp, probe_mica);
    unsafe {
        match msg {
            ACTIVATE => emit(DesktopEvent::Show),
            WM_POWERBROADCAST if is_resume(wp) => emit(DesktopEvent::Resume),
            WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => {
                SETTING_GENERATION.fetch_add(1, Ordering::Release);
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        LRESULT(0)
    }
}

const TRAY_ID: &str = "taprelay";
const SHOW_ID: &str = "taprelay.show";
const TOGGLE_ID: &str = "taprelay.toggle";
const QUIT_ID: &str = "taprelay.quit";

fn menu_event(id: &str) -> Option<DesktopEvent> {
    match id {
        SHOW_ID => Some(DesktopEvent::Show),
        TOGGLE_ID => Some(DesktopEvent::Toggle),
        QUIT_ID => Some(DesktopEvent::Quit),
        _ => None,
    }
}

fn tray_event(event: &TrayIconEvent) -> Option<DesktopEvent> {
    match event {
        TrayIconEvent::Click {
            id,
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } if id.as_ref() == TRAY_ID => Some(DesktopEvent::Show),
        _ => None,
    }
}

fn tray_error(error: impl std::fmt::Display) -> windows::core::Error {
    windows::core::Error::new(E_FAIL, error.to_string())
}

fn tray_guid(path: &std::path::Path) -> u128 {
    // Unsigned portable executables must not share a GUID across different paths.
    // A name UUID keeps the identity stable for subsequent launches at this path.
    use std::os::windows::ffi::OsStrExt;
    let path: Vec<_> = path
        .as_os_str()
        .encode_wide()
        .flat_map(u16::to_le_bytes)
        .collect();
    uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, &path).as_u128()
}

pub struct Desktop {
    _window: OwnedWindow,
    tray: TrayIcon,
    show: MenuItem,
    toggle: MenuItem,
    quit: MenuItem,
    shell: shell_features::ShellFeatures,
    state: u8,
    shell_failed: bool,
}
impl Desktop {
    pub fn new(labels: [String; 4]) -> windows::core::Result<Self> {
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance.into(),
                lpszClassName: w!("TapRelay.Desktop.v2"),
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(windows::core::Error::from_thread());
            }
            let window = OwnedWindow(CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                w!("TapRelay"),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )?);
            // The activation host remains separate from the library-owned tray window.
            ChangeWindowMessageFilterEx(window.0, ACTIVATE, MSGFLT_ALLOW, None)?;
            let show = MenuItem::with_id(SHOW_ID, &labels[0], true, None);
            let toggle = MenuItem::with_id(TOGGLE_ID, &labels[1], true, None);
            let quit = MenuItem::with_id(QUIT_ID, &labels[3], true, None);
            let menu = Menu::with_items(&[&show, &toggle, &quit]).map_err(tray_error)?;
            let guid = tray_guid(&std::env::current_exe().map_err(tray_error)?);
            let tray = TrayIconBuilder::new()
                .with_id(TRAY_ID)
                .with_guid(guid)
                .with_icon(Icon::from_rgba(icon_rgba(1), 32, 32).map_err(tray_error)?)
                .with_tooltip("TapRelay")
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .build()
                .map_err(tray_error)?;
            let shell = shell_features::ShellFeatures::new(&tray, guid)?;
            Ok(Self {
                _window: window,
                tray,
                show,
                toggle,
                quit,
                shell,
                state: 1,
                shell_failed: false,
            })
        }
    }

    pub fn update(&mut self, state: u8, tip: &str, listening: bool, labels: [String; 4]) {
        self.show.set_text(&labels[0]);
        self.toggle.set_text(&labels[if listening { 2 } else { 1 }]);
        self.quit.set_text(&labels[3]);
        let update = || -> windows::core::Result<()> {
            if self.state != state || self.shell_failed {
                self.tray
                    .set_icon(Some(
                        Icon::from_rgba(icon_rgba(state), 32, 32).map_err(tray_error)?,
                    ))
                    .map_err(tray_error)?;
            }
            self.shell.set_tooltip(tip)
        };
        match update() {
            Ok(()) => {
                if self.shell_failed {
                    tracing::info!("Tray icon restored");
                }
                self.state = state;
                self.shell_failed = false;
            }
            Err(error) => {
                if !self.shell_failed {
                    tracing::warn!(%error, "Tray update failed; attempting recovery");
                }
                self.shell_failed = true;
                // Let tray-icon re-register its own icon, menu, visibility and callback state.
                unsafe {
                    let message = RegisterWindowMessageW(w!("TaskbarCreated"));
                    if message != 0 {
                        let _ = PostMessageW(
                            Some(HWND(self.tray.window_handle())),
                            message,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
            }
        }
    }

    pub fn notify(&self, title: &str, body: &str) {
        self.shell.notify(title, body);
    }
}

fn truncate_utf16(value: &str, units: usize) -> String {
    let mut used = 0;
    value
        .chars()
        .take_while(|ch| {
            used += ch.len_utf16();
            used <= units
        })
        .collect()
}

/// App artwork, plus lower-right state dot. Colors: green/gray/amber/red.
pub fn icon_rgba(state: u8) -> Vec<u8> {
    let mut rgba = include_bytes!("../../../resources/taprelay-32.rgba").to_vec();
    let dot = match state {
        0 => [46, 180, 112, 255],
        1 => [139, 145, 154, 255],
        2 => [232, 174, 54, 255],
        _ => [230, 79, 85, 255],
    };
    for y in 0i32..32 {
        for x in 0i32..32 {
            let i = ((y * 32 + x) * 4) as usize;
            if state < 4 && (x - 25).pow(2) + (y - 25).pow(2) <= 49 {
                rgba[i..i + 4].copy_from_slice(&[38, 47, 65, 255]);
            }
            if state < 4 && (x - 25).pow(2) + (y - 25).pow(2) <= 25 {
                rgba[i..i + 4].copy_from_slice(&dot);
            }
        }
    }
    rgba
}
pub fn open(target: &str) -> windows::core::Result<()> {
    unsafe {
        let value = wide(target);
        let result = ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(value.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
        if result.0 as isize <= 32 {
            Err(windows::core::Error::from_thread())
        } else {
            Ok(())
        }
    }
}
pub fn system_dark() -> bool {
    unsafe {
        let mut value = 1u32;
        let mut size = 4;
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        );
        value == 0
    }
}

pub fn setting_generation() -> u64 {
    SETTING_GENERATION.load(Ordering::Acquire)
}

fn os_build() -> u32 {
    static BUILD: OnceLock<u32> = OnceLock::new();
    *BUILD.get_or_init(|| {
        type RtlGetVersion = unsafe extern "system" fn(*mut OSVERSIONINFOW) -> i32;
        // SAFETY: ntdll.dll is loaded in every Win32 process and RtlGetVersion fills OSVERSIONINFOW.
        unsafe {
            let Ok(ntdll) = GetModuleHandleW(w!("ntdll.dll")) else {
                return 0;
            };
            let Some(proc) = GetProcAddress(ntdll, s!("RtlGetVersion")) else {
                return 0;
            };
            let get: RtlGetVersion = std::mem::transmute(proc);
            let mut info = OSVERSIONINFOW {
                dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
                ..Default::default()
            };
            if get(&mut info) == 0 {
                info.dwBuildNumber
            } else {
                0
            }
        }
    })
}

fn transparency_enabled() -> bool {
    unsafe {
        let mut value = 1u32;
        let mut size = 4u32;
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        );
        value != 0
    }
}

fn high_contrast_enabled() -> bool {
    #[repr(C)]
    struct HighContrastW {
        cb_size: u32,
        dw_flags: u32,
        default_scheme: *mut u16,
    }
    const HCF_HIGHCONTRASTON: u32 = 1;
    let mut info = HighContrastW {
        cb_size: std::mem::size_of::<HighContrastW>() as u32,
        dw_flags: 0,
        default_scheme: std::ptr::null_mut(),
    };
    // SAFETY: HighContrastW matches Win32 HIGHCONTRASTW ABI and cb_size is initialized.
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            info.cb_size,
            Some((&mut info as *mut HighContrastW).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
            && (info.dw_flags & HCF_HIGHCONTRASTON) != 0
    }
}

fn mica_active_for(build: u32, transparency: bool, high_contrast: bool) -> bool {
    build >= 22621 && transparency && !high_contrast
}

struct MicaState(Mutex<Option<bool>>);

impl MicaState {
    fn on_message(&self, msg: u32, wp: WPARAM, probe: impl FnOnce() -> bool) {
        let next = match msg {
            WM_CREATE | WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED => Some(probe()),
            WM_POWERBROADCAST if is_resume(wp) => Some(probe()),
            WM_NCDESTROY => None,
            _ => return,
        };
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = next;
    }

    fn active(&self, probe: impl FnOnce() -> bool) -> bool {
        let active = *self.0.lock().unwrap_or_else(|e| e.into_inner());
        active.unwrap_or_else(probe)
    }
}

fn probe_mica() -> bool {
    mica_active_for(os_build(), transparency_enabled(), high_contrast_enabled())
}

pub fn mica_active() -> bool {
    MICA.active(probe_mica)
}

pub fn system_locale_id() -> Option<String> {
    unsafe {
        // LOCALE_NAME_MAX_LENGTH, which GetUserDefaultLocaleName never exceeds.
        let mut locale = [0u16; 85];
        let len = windows::Win32::Globalization::GetUserDefaultLocaleName(&mut locale);
        if len <= 1 {
            return None;
        }
        Some(String::from_utf16_lossy(
            &locale[..len.saturating_sub(1) as usize],
        ))
    }
}
pub fn set_autostart(enabled: bool) -> windows::core::Result<()> {
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .ok()?;
        let key = OwnedRegistryKey(key);
        if enabled {
            let exe = std::env::current_exe().map_err(|_| windows::core::Error::from_thread())?;
            let command = wide(&format!("\"{}\"", exe.display()));
            let bytes =
                std::slice::from_raw_parts(command.as_ptr().cast::<u8>(), command.len() * 2);
            RegSetValueExW(key.0, w!("TapRelay"), None, REG_SZ, Some(bytes)).ok()
        } else {
            let r = RegDeleteValueW(key.0, w!("TapRelay"));
            if r == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                r.ok()
            }
        }
    }
}
pub fn autostart_enabled() -> bool {
    unsafe {
        let mut text = [0u16; 32768];
        let mut size = (text.len() * 2) as u32;
        let ok = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            w!("TapRelay"),
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .is_ok();
        let len = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        ok && std::env::current_exe().is_ok_and(|p| {
            String::from_utf16_lossy(&text[..len]).to_lowercase()
                == format!("\"{}\"", p.display()).to_lowercase()
        })
    }
}
pub fn foreground_is_ours() -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        pid == GetCurrentProcessId()
    }
}
pub fn visible_position(x: i32, y: i32) -> bool {
    unsafe { !MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL).is_invalid() }
}
pub fn show_error(text: &str) {
    unsafe {
        let text = wide(text);
        let _ = MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            w!("TapRelay"),
            MB_OK | MB_ICONERROR,
        );
    }
}
pub fn foreground_app() {
    unsafe {
        // The UI owns the visible window; the shell host stays hidden.
        unsafe extern "system" fn find(hwnd: HWND, _: LPARAM) -> windows::core::BOOL {
            unsafe {
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid == GetCurrentProcessId() && IsWindowVisible(hwnd).as_bool() {
                    let _ = SetForegroundWindow(hwnd);
                    return false.into();
                }
                true.into()
            }
        }
        let _ = EnumWindows(Some(find), LPARAM(0));
    }
}

pub fn set_window_visible(handle: isize, visible: bool) {
    let window = HWND(handle as *mut _);
    unsafe {
        let mode = if !visible {
            SW_HIDE
        } else if IsIconic(window).as_bool() {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        let _ = ShowWindow(window, mode);
        if visible {
            let _ = SetForegroundWindow(window);
        }
    }
}

pub fn window_client_origin_and_scale() -> Option<((i32, i32), f32)> {
    use windows::Win32::UI::HiDpi::GetDpiForWindow;

    fn inspect(hwnd: HWND) -> Option<((i32, i32), f32)> {
        unsafe {
            if hwnd.is_invalid() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return None;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != GetCurrentProcessId() {
                return None;
            }
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if (ex_style & (WS_EX_TOOLWINDOW.0 | WS_EX_TRANSPARENT.0)) != 0 {
                return None;
            }
            let mut client = RECT::default();
            if GetClientRect(hwnd, &mut client).is_err()
                || client.right <= client.left
                || client.bottom <= client.top
            {
                return None;
            }
            let mut origin = POINT::default();
            if !ClientToScreen(hwnd, &mut origin).as_bool() {
                return None;
            }
            let dpi = GetDpiForWindow(hwnd);
            let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
            Some(((origin.x, origin.y), scale))
        }
    }

    let foreground = unsafe { GetForegroundWindow() };
    if let Some(found) = inspect(foreground) {
        return Some(found);
    }
    let mut matched = HWND::default();
    unsafe extern "system" fn find(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
        if inspect(hwnd).is_some() {
            // SAFETY: `lparam` points to `matched` on the caller stack during EnumWindows.
            unsafe {
                *(lparam.0 as *mut HWND) = hwnd;
            }
            return false.into();
        }
        true.into()
    }
    // SAFETY: `matched` outlives synchronous EnumWindows enumeration.
    unsafe {
        let _ = EnumWindows(Some(find), LPARAM((&mut matched as *mut HWND) as isize));
    }
    inspect(matched)
}

pub fn display_at_position(x: i32, y: i32) -> Option<(u64, f32)> {
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    unsafe {
        let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL);
        if monitor.is_invalid() {
            return None;
        }
        let (mut dpi_x, mut dpi_y) = (0, 0);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).ok()?;
        (dpi_x > 0).then_some((monitor.0 as u64, dpi_x as f32 / 96.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_releasing_the_left_button_on_our_tray_icon_shows_the_window() {
        let click = |id: &str, button, button_state| {
            tray_event(&TrayIconEvent::Click {
                id: id.into(),
                position: Default::default(),
                rect: Default::default(),
                button,
                button_state,
            })
        };
        use MouseButton::{Left, Right};
        use MouseButtonState::{Down, Up};
        assert_eq!(click(TRAY_ID, Left, Up), Some(DesktopEvent::Show));
        assert_eq!(click(TRAY_ID, Left, Down), None);
        assert_eq!(click(TRAY_ID, Right, Up), None);
        assert_eq!(click("another-icon", Left, Up), None);
    }

    #[test]
    fn mica_tracks_system_changes_without_polling_while_the_desktop_is_alive() {
        let state = MicaState(Mutex::new(None));
        assert!(!state.active(|| false));
        state.on_message(WM_CREATE, WPARAM(0), || true);
        let unexpected_probe = || -> bool { panic!("idle reads must use the desktop snapshot") };
        for _ in 0..20 {
            state.on_message(WM_TIMER, WPARAM(0), unexpected_probe);
            assert!(state.active(unexpected_probe));
        }
        state.on_message(WM_SETTINGCHANGE, WPARAM(0), || false);
        assert!(!state.active(unexpected_probe));
        state.on_message(WM_SYSCOLORCHANGE, WPARAM(0), || true);
        assert!(state.active(unexpected_probe));
        state.on_message(WM_THEMECHANGED, WPARAM(0), || false);
        assert!(!state.active(unexpected_probe));
        state.on_message(
            WM_POWERBROADCAST,
            WPARAM(PBT_APMRESUMEAUTOMATIC as usize),
            || true,
        );
        assert!(state.active(unexpected_probe));
        state.on_message(WM_NCDESTROY, WPARAM(0), unexpected_probe);
        assert!(!state.active(|| false));
    }

    #[test]
    fn mica_requires_win11_22h2_transparency_and_no_high_contrast() {
        assert!(mica_active_for(22621, true, false));
        assert!(mica_active_for(26100, true, false));
        assert!(!mica_active_for(22000, true, false));
        assert!(!mica_active_for(19045, true, false));
        assert!(!mica_active_for(22621, false, false));
        assert!(!mica_active_for(22621, true, true));
        assert!(os_build() > 0);
        let _ = mica_active();
    }
}
