use std::process::ExitCode;

use crate::{
    config::{Geometry, Theme},
    platform::desktop,
    presenter,
};
use nsh_core::platform::Appearance;

#[cfg(windows)]
const UNREGISTER_ARG: Option<&'static str> =
    Some(nsh_core::notifications::windows_registry::UNREGISTER_ARG);
#[cfg(not(windows))]
const UNREGISTER_ARG: Option<&'static str> = None;

pub fn run() -> ExitCode {
    presenter::dispatch_worker_and_hooks_with_unregister(UNREGISTER_ARG);

    #[cfg(windows)]
    if std::env::args_os()
        .skip(1)
        .any(|arg| arg == nsh_core::notifications::windows_registry::UNREGISTER_ARG)
    {
        return nsh_platform_windows::run_app(
            nsh_platform_windows::AppSource::Rust(nsh_core::element::Root::of::<
                super::app::EmptyRoot,
            >()),
            windows_options((900, 500), Appearance::System),
        );
    }

    crate::logging::install_panic_handler();

    let pre = match presenter::pre_gui() {
        Ok(Some(pre)) => pre,
        Ok(None) => return ExitCode::SUCCESS,
        Err(error) => {
            desktop::show_error(&format!("{error:#}"));
            return ExitCode::FAILURE;
        }
    };

    if let Err(error) = desktop::init_main_thread_prerequisites() {
        desktop::show_error(&format!("{error:#}"));
        return ExitCode::FAILURE;
    }

    let size = (
        pre.config.window.width.max(Geometry::MIN_WIDTH).round() as i32,
        pre.config.window.height.max(Geometry::MIN_HEIGHT).round() as i32,
    );
    let appearance = match pre.config.options.theme {
        Theme::Light => Appearance::Light,
        Theme::Dark => Appearance::Dark,
        Theme::System => Appearance::System,
    };
    let root = super::app::production_root(pre);

    #[cfg(windows)]
    {
        nsh_platform_windows::run_app(
            nsh_platform_windows::AppSource::Rust(root),
            windows_options(size, appearance),
        )
    }

    #[cfg(target_os = "macos")]
    {
        nsh_platform_macos::run_app(
            nsh_platform_macos::AppSource::Rust(root),
            macos_options(size, appearance),
        )
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (size, appearance, root);
        ExitCode::FAILURE
    }
}

#[cfg(windows)]
fn windows_options(size: (i32, i32), appearance: Appearance) -> nsh_platform_windows::AppOptions {
    nsh_platform_windows::AppOptions {
        app_id: "TapRelay".to_owned(),
        title: "TapRelay".to_owned(),
        size,
        appearance,
        single_instance: false,
        ..Default::default()
    }
}

#[cfg(target_os = "macos")]
fn macos_options(size: (i32, i32), appearance: Appearance) -> nsh_platform_macos::AppOptions {
    nsh_platform_macos::AppOptions {
        app_id: "TapRelay".to_owned(),
        title: "TapRelay".to_owned(),
        size,
        appearance,
        keep_alive_on_close: true,
        ..Default::default()
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn update_macos_menu(_ctx: &super::context::UiContext, locale: &str) {
    use crate::i18n;
    use nsh_core::{
        desktop::MenuRole,
        element::desktop::{MenuItem, set_application_menu},
    };

    let label = |key: &str| i18n::tr(locale, key);
    set_application_menu(vec![
        MenuItem::submenu(
            "TapRelay",
            [
                MenuItem::new(label("tray.open")).on_select(desktop::request_show),
                MenuItem::new(label("nav.settings"))
                    .shortcut("mod+,")
                    .on_select(desktop::request_settings),
                MenuItem::separator(),
                MenuItem::role(MenuRole::Hide).label(label("menu.mac.hide")),
                MenuItem::role(MenuRole::HideOthers).label(label("menu.mac.hide_others")),
                MenuItem::role(MenuRole::ShowAll).label(label("menu.mac.show_all")),
                MenuItem::separator(),
                MenuItem::role(MenuRole::Quit).label(label("common.quit")),
            ],
        ),
        MenuItem::submenu(
            label("common.edit"),
            [
                MenuItem::role(MenuRole::Undo).label(label("menu.mac.undo")),
                MenuItem::role(MenuRole::Redo).label(label("menu.mac.redo")),
                MenuItem::separator(),
                MenuItem::role(MenuRole::Cut).label(label("menu.mac.cut")),
                MenuItem::role(MenuRole::Copy).label(label("menu.mac.copy")),
                MenuItem::role(MenuRole::Paste).label(label("menu.mac.paste")),
                MenuItem::role(MenuRole::SelectAll).label(label("menu.mac.select_all")),
            ],
        ),
        MenuItem::submenu(
            label("menu.mac.window"),
            [
                MenuItem::role(MenuRole::Minimize).label(label("menu.mac.minimize")),
                MenuItem::new(label("menu.mac.close"))
                    .shortcut("mod+w")
                    .on_select(desktop::request_close),
                MenuItem::new(label("tray.open")).on_select(desktop::request_show),
            ],
        ),
    ]);
}
