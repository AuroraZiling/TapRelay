use nsh_core::prelude::rgb;
use taprelay_ui::{
    Palette, alert_tinted_background, composite_over, contrast_ratio, overlay_background_rgb,
    overlay_foreground_rgb,
};

use super::support::open;

#[test]
fn app_theme_text_boundaries_and_focus_meet_contrast_thresholds() {
    let mut session = open();
    session.app.press("id:nav-3").unwrap();

    for (choice, dark, palette, backings) in [
        (
            1,
            false,
            Palette::latte(),
            [
                rgb(0xFFFFFF).to_hsla(),
                rgb(0xB8B8B8).to_hsla(),
                rgb(0xF3F3F3).to_hsla(),
                rgb(0xF7F9FC).to_hsla(),
            ],
        ),
        (
            2,
            true,
            Palette::macchiato(),
            [
                rgb(0x000000).to_hsla(),
                rgb(0x484848).to_hsla(),
                rgb(0x202020).to_hsla(),
                rgb(0x24273A).to_hsla(),
            ],
        ),
    ] {
        session.app.press(&format!("id:theme-{choice}")).unwrap();
        let (ui_dark, overlay_bg, overlay_fg) = session
            .handle
            .read(|_, ui| (ui.dark, ui.overlay_background, ui.overlay_foreground));
        assert_eq!(ui_dark, dark);
        assert_eq!(overlay_bg, overlay_background_rgb(dark));
        assert_eq!(overlay_fg, overlay_foreground_rgb(dark));
        assert_eq!(session.handle.with(|_| nsh_core::prelude::dark()), dark);

        let overlay_bg_hsla = rgb(((overlay_bg[0] as u32) << 16)
            | ((overlay_bg[1] as u32) << 8)
            | (overlay_bg[2] as u32))
        .to_hsla();
        let overlay_fg_hsla = rgb(((overlay_fg[0] as u32) << 16)
            | ((overlay_fg[1] as u32) << 8)
            | (overlay_fg[2] as u32))
        .to_hsla();
        assert!(contrast_ratio(overlay_fg_hsla, overlay_bg_hsla) >= 4.5);

        for surface in [
            palette.background,
            palette.group_box,
            palette.sidebar,
            palette.popover,
        ] {
            for (name, color) in [
                ("foreground", palette.foreground),
                ("muted", palette.muted_foreground),
                ("danger", palette.danger),
                ("success", palette.success),
                ("warning", palette.warning),
                ("info", palette.info),
            ] {
                assert!(
                    contrast_ratio(color, surface) >= 4.5,
                    "dark={dark} {name}: {}",
                    contrast_ratio(color, surface)
                );
                let tinted = alert_tinted_background(color, surface);
                assert!(
                    contrast_ratio(color, tinted) >= 4.5,
                    "dark={dark} alert {name}: {}",
                    contrast_ratio(color, tinted)
                );
            }
            for (name, color) in [("focus", palette.ring), ("switch", palette.switch)] {
                assert!(
                    contrast_ratio(color, surface) >= 3.0,
                    "dark={dark} {name}: {}",
                    contrast_ratio(color, surface)
                );
            }
        }

        for (name, color) in [
            ("foreground", palette.foreground),
            ("muted", palette.muted_foreground),
        ] {
            assert!(
                contrast_ratio(color, palette.star_banner_bg) >= 4.5,
                "dark={dark} star_banner {name}: {}",
                contrast_ratio(color, palette.star_banner_bg)
            );
        }

        let hover_tint = if dark {
            palette.accent.opacity(0.5)
        } else {
            palette.accent
        };
        for color in palette.about_link_colors {
            for surface in [
                palette.group_box,
                palette.group_box.blend(hover_tint),
                palette.group_box.blend(palette.button_active),
            ] {
                assert!(
                    contrast_ratio(color, surface) >= 3.0,
                    "dark={dark} about link: {}",
                    contrast_ratio(color, surface)
                );
            }
        }

        assert!(
            contrast_ratio(palette.star_link_foreground, palette.star_banner_bg) >= 4.5,
            "dark={dark} star_link: {}",
            contrast_ratio(palette.star_link_foreground, palette.star_banner_bg)
        );
        assert!(
            contrast_ratio(palette.star_icon, palette.star_banner_bg) >= 3.0,
            "dark={dark} star_icon: {}",
            contrast_ratio(palette.star_icon, palette.star_banner_bg)
        );
        assert!(
            contrast_ratio(palette.ring, palette.star_banner_bg) >= 3.0,
            "dark={dark} star_banner focus: {}",
            contrast_ratio(palette.ring, palette.star_banner_bg)
        );
        assert!(
            contrast_ratio(palette.secondary_foreground, palette.secondary) >= 4.5,
            "dark={dark} secondary: {}",
            contrast_ratio(palette.secondary_foreground, palette.secondary)
        );
        assert!(
            contrast_ratio(palette.foreground, palette.secondary) >= 4.5,
            "dark={dark} secondary foreground: {}",
            contrast_ratio(palette.foreground, palette.secondary)
        );
        assert!(contrast_ratio(palette.primary_foreground, palette.primary) >= 4.5);

        let wash = palette.shell_wash();
        for backing in backings {
            let shell_bg = composite_over(wash, backing);
            let nav_active_bg = composite_over(palette.shell_nav_active_bg(), shell_bg);
            assert!(contrast_ratio(palette.sidebar_foreground, shell_bg) >= 4.5);
            assert!(contrast_ratio(palette.muted_foreground, shell_bg) >= 4.5);
            assert!(contrast_ratio(palette.sidebar_accent_foreground, nav_active_bg) >= 4.5);
            assert!(contrast_ratio(palette.ring, shell_bg) >= 3.0);
        }
    }
}
