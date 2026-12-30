use nsh_core::prelude::{Hsla, transparent_white};

pub fn contrast_ratio(a: Hsla, b: Hsla) -> f32 {
    let la = a.luminance();
    let lb = b.luminance();
    let (brighter, darker) = if la >= lb { (la, lb) } else { (lb, la) };
    (brighter + 0.05) / (darker + 0.05)
}

pub fn composite_over(foreground_wash: Hsla, backing: Hsla) -> Hsla {
    backing.blend(foreground_wash)
}

pub fn alert_tinted_background(alert_foreground: Hsla, surface: Hsla) -> Hsla {
    let tint = alert_foreground.mix_oklab(transparent_white(), 0.04);
    surface.blend(tint)
}

#[cfg(test)]
mod tests {
    use nsh_core::prelude::rgb;

    use super::*;
    use crate::theme::{
        LATTE_SHELL_ALPHA, MACCHIATO_SHELL_ALPHA, Palette, overlay_background_rgb,
        overlay_foreground_rgb, shell_surface,
    };

    fn assert_contrast(
        mode_name: &str,
        fg_name: &str,
        fg: Hsla,
        bg_name: &str,
        bg: Hsla,
        min: f32,
    ) {
        let ratio = contrast_ratio(fg, bg);
        assert!(
            ratio >= min,
            "[{mode_name}] {fg_name} on {bg_name} contrast {ratio:.2}:1 < {min:.1}:1"
        );
    }

    #[test]
    fn theme_colors_satisfy_wcag_aa_contrast_in_both_modes() {
        for (mode_name, palette) in [
            ("latte", Palette::latte()),
            ("macchiato", Palette::macchiato()),
        ] {
            assert!(palette.background.is_opaque());
            assert!(palette.group_box.is_opaque());
            assert!(palette.popover.is_opaque());
            assert!(palette.shell_solid.is_opaque());

            let surfaces = [
                ("background", palette.background),
                ("group_box", palette.group_box),
                ("sidebar_solid", palette.sidebar),
                ("popover", palette.popover),
            ];

            for (bg_name, bg) in surfaces {
                assert_contrast(
                    mode_name,
                    "foreground",
                    palette.foreground,
                    bg_name,
                    bg,
                    4.5,
                );
                assert_contrast(
                    mode_name,
                    "muted_foreground",
                    palette.muted_foreground,
                    bg_name,
                    bg,
                    4.5,
                );
                assert_contrast(mode_name, "danger", palette.danger, bg_name, bg, 4.5);
                assert_contrast(mode_name, "success", palette.success, bg_name, bg, 4.5);
                assert_contrast(mode_name, "warning", palette.warning, bg_name, bg, 4.5);
                assert_contrast(mode_name, "info", palette.info, bg_name, bg, 4.5);

                for (alert_name, alert_fg) in [
                    ("alert_danger", palette.danger),
                    ("alert_success", palette.success),
                    ("alert_warning", palette.warning),
                    ("alert_info", palette.info),
                ] {
                    let alert_bg = alert_tinted_background(alert_fg, bg);
                    assert_contrast(
                        mode_name,
                        alert_name,
                        alert_fg,
                        &format!("{alert_name}_bg_on_{bg_name}"),
                        alert_bg,
                        4.5,
                    );
                }

                assert_contrast(mode_name, "ring", palette.ring, bg_name, bg, 3.0);
                assert_contrast(mode_name, "switch", palette.switch, bg_name, bg, 3.0);
            }

            assert_contrast(
                mode_name,
                "foreground",
                palette.foreground,
                "star_banner_bg",
                palette.star_banner_bg,
                4.5,
            );
            assert_contrast(
                mode_name,
                "muted_foreground",
                palette.muted_foreground,
                "star_banner_bg",
                palette.star_banner_bg,
                4.5,
            );
            assert_contrast(
                mode_name,
                "star_link_foreground",
                palette.star_link_foreground,
                "star_banner_bg",
                palette.star_banner_bg,
                4.5,
            );
            assert_contrast(
                mode_name,
                "star_icon",
                palette.star_icon,
                "star_banner_bg",
                palette.star_banner_bg,
                3.0,
            );
            assert_contrast(
                mode_name,
                "ring",
                palette.ring,
                "star_banner_bg",
                palette.star_banner_bg,
                3.0,
            );

            let hover_tint = if palette.is_dark {
                palette.accent.opacity(0.5)
            } else {
                palette.accent
            };
            let about_hover_bg = palette.group_box.blend(hover_tint);
            let about_button_hover_bg = palette.group_box.blend(palette.button_hover);
            let about_active_bg = palette.group_box.blend(palette.button_active);
            for (idx, icon_color) in palette.about_link_colors.into_iter().enumerate() {
                let label = format!("about_link_icon_{}", idx + 1);
                assert_contrast(
                    mode_name,
                    &label,
                    icon_color,
                    "group_box",
                    palette.group_box,
                    3.0,
                );
                assert_contrast(
                    mode_name,
                    &label,
                    icon_color,
                    "about_row_hover",
                    about_hover_bg,
                    3.0,
                );
                assert_contrast(
                    mode_name,
                    &label,
                    icon_color,
                    "about_button_hover",
                    about_button_hover_bg,
                    3.0,
                );
                assert_contrast(
                    mode_name,
                    &label,
                    icon_color,
                    "about_row_active",
                    about_active_bg,
                    3.0,
                );
            }

            assert_contrast(
                mode_name,
                "secondary_foreground",
                palette.secondary_foreground,
                "secondary",
                palette.secondary,
                4.5,
            );
            assert_contrast(
                mode_name,
                "foreground",
                palette.foreground,
                "secondary",
                palette.secondary,
                4.5,
            );
            assert_contrast(
                mode_name,
                "secondary_foreground",
                palette.secondary_foreground,
                "secondary_hover",
                palette.secondary_hover,
                4.5,
            );
            assert_contrast(
                mode_name,
                "secondary_foreground",
                palette.secondary_foreground,
                "secondary_active",
                palette.secondary_active,
                4.5,
            );
            assert_contrast(
                mode_name,
                "primary_foreground",
                palette.primary_foreground,
                "primary",
                palette.primary,
                4.5,
            );
            assert_contrast(
                mode_name,
                "primary_foreground",
                palette.primary_foreground,
                "primary_hover",
                palette.primary_hover,
                4.5,
            );
            assert_contrast(
                mode_name,
                "danger_foreground",
                palette.danger_foreground,
                "danger",
                palette.danger,
                4.5,
            );
            assert_contrast(
                mode_name,
                "warning_signal",
                palette.warning_signal,
                "group_box",
                palette.group_box,
                3.0,
            );

            assert!(palette.selected_tint_bg().is_opaque());
            assert!(palette.selected_tint_hover_bg().is_opaque());
            assert!(palette.selected_tint_active_bg().is_opaque());
            assert!(palette.light_choice_hover_bg().is_opaque());
            assert_contrast(
                mode_name,
                "primary_on_selected_tint_bg",
                palette.primary,
                "selected_tint_bg",
                palette.selected_tint_bg(),
                4.5,
            );
            assert_contrast(
                mode_name,
                "primary_on_selected_tint_hover_bg",
                palette.primary,
                "selected_tint_hover_bg",
                palette.selected_tint_hover_bg(),
                4.5,
            );
            assert_contrast(
                mode_name,
                "primary_on_selected_tint_active_bg",
                palette.primary,
                "selected_tint_active_bg",
                palette.selected_tint_active_bg(),
                4.5,
            );
            assert_contrast(
                mode_name,
                "foreground_on_light_choice_hover_bg",
                palette.foreground,
                "light_choice_hover_bg",
                palette.light_choice_hover_bg(),
                4.5,
            );
            assert_contrast(
                mode_name,
                "foreground_on_keycap_bg",
                palette.foreground,
                "keycap_bg",
                palette.keycap_bg(),
                4.5,
            );
            assert_contrast(
                mode_name,
                "muted_foreground_on_scope_pill_bg",
                palette.muted_foreground,
                "scope_pill_bg",
                palette.scope_pill_bg(),
                4.5,
            );
            assert_contrast(
                mode_name,
                "switch_thumb_on",
                palette.switch_thumb_on(),
                "switch_track_on",
                palette.switch_track_on(),
                3.0,
            );
            assert_contrast(
                mode_name,
                "switch_thumb_off",
                palette.switch_thumb_off(),
                "switch_track_off",
                palette.switch_track_off(),
                3.0,
            );
            assert_contrast(
                mode_name,
                "foreground",
                palette.foreground,
                "segmented_thumb_bg",
                palette.segmented_thumb_bg(),
                4.5,
            );
            assert_contrast(
                mode_name,
                "muted_foreground",
                palette.muted_foreground,
                "segmented_track_bg",
                palette.segmented_track_bg(),
                4.5,
            );
            assert_contrast(
                mode_name,
                "foreground_on_active_receiver_bg",
                palette.foreground,
                "active_receiver_bg",
                palette.active_receiver_bg(),
                4.5,
            );
            assert_contrast(
                mode_name,
                "muted_foreground_on_active_receiver_bg",
                palette.muted_foreground,
                "active_receiver_bg",
                palette.active_receiver_bg(),
                4.5,
            );
            assert_contrast(
                mode_name,
                "success_on_success_tint_bg",
                palette.success,
                "success_tint_bg",
                palette.success_tint_bg(),
                3.0,
            );
            assert_contrast(
                mode_name,
                "danger_on_danger_tint_bg",
                palette.danger,
                "danger_tint_bg",
                palette.danger_tint_bg(),
                3.0,
            );
            assert_contrast(
                mode_name,
                "foreground_on_device_tile_bg",
                palette.foreground,
                "device_tile_bg",
                palette.device_tile_bg(),
                4.5,
            );
            assert_contrast(
                mode_name,
                "muted_foreground_on_device_tile_muted_bg",
                palette.muted_foreground,
                "device_tile_muted_bg",
                palette.device_tile_muted_bg(),
                3.0,
            );
        }
    }

    #[test]
    fn mica_shell_wash_passes_worst_case_backing_envelope() {
        let solid = shell_surface(false);
        assert!(solid.light.is_opaque());
        assert!(solid.dark.is_opaque());

        let translucent = shell_surface(true);
        assert!((translucent.light.a - LATTE_SHELL_ALPHA).abs() < 1e-6);
        assert!((translucent.dark.a - MACCHIATO_SHELL_ALPHA).abs() < 1e-6);

        let latte_backings = [
            ("latte_white_FFFFFF", rgb(0xFFFFFF).to_hsla()),
            ("latte_worst_dark_B8B8B8", rgb(0xB8B8B8).to_hsla()),
            ("latte_mica_neutral_F3F3F3", rgb(0xF3F3F3).to_hsla()),
            ("latte_solid_fallback_F7F9FC", rgb(0xF7F9FC).to_hsla()),
        ];

        let macchiato_backings = [
            ("macchiato_black_000000", rgb(0x000000).to_hsla()),
            ("macchiato_worst_bright_484848", rgb(0x484848).to_hsla()),
            ("macchiato_mica_neutral_202020", rgb(0x202020).to_hsla()),
            ("macchiato_solid_fallback_24273A", rgb(0x24273A).to_hsla()),
        ];

        for (mode_name, palette, backings) in [
            ("latte_mica", Palette::latte(), latte_backings.as_slice()),
            (
                "macchiato_mica",
                Palette::macchiato(),
                macchiato_backings.as_slice(),
            ),
        ] {
            let wash = palette.shell_wash();
            for &(backing_name, backing) in backings {
                let shell_bg = composite_over(wash, backing);
                let hover_bg = composite_over(palette.shell_nav_hover_bg(), shell_bg);
                let active_bg = composite_over(palette.shell_nav_active_bg(), shell_bg);
                let close_hover_bg = composite_over(palette.danger, shell_bg);

                assert_contrast(
                    mode_name,
                    "titlebar_text_and_window_buttons",
                    palette.sidebar_foreground,
                    backing_name,
                    shell_bg,
                    4.5,
                );
                assert_contrast(
                    mode_name,
                    "titlebar_window_buttons_hovered",
                    palette.sidebar_foreground,
                    &format!("{backing_name}+hover"),
                    hover_bg,
                    4.5,
                );
                assert_contrast(
                    mode_name,
                    "titlebar_close_button_hovered",
                    palette.danger_foreground,
                    &format!("{backing_name}+danger"),
                    close_hover_bg,
                    4.5,
                );
                assert_contrast(
                    mode_name,
                    "sidebar_nav_text_and_icon",
                    palette.sidebar_foreground,
                    backing_name,
                    shell_bg,
                    4.5,
                );
                assert_contrast(
                    mode_name,
                    "sidebar_muted_text_and_icon",
                    palette.muted_foreground,
                    backing_name,
                    shell_bg,
                    4.5,
                );
                assert_contrast(
                    mode_name,
                    "sidebar_hovered_text",
                    palette.sidebar_foreground,
                    &format!("{backing_name}+nav_hover"),
                    hover_bg,
                    4.5,
                );
                assert_contrast(
                    mode_name,
                    "sidebar_hovered_muted_icon",
                    palette.muted_foreground,
                    &format!("{backing_name}+nav_hover"),
                    hover_bg,
                    4.5,
                );
                assert_contrast(
                    mode_name,
                    "sidebar_active_text",
                    palette.sidebar_accent_foreground,
                    &format!("{backing_name}+nav_active"),
                    active_bg,
                    4.5,
                );
                assert_contrast(
                    mode_name,
                    "sidebar_active_primary_icon_on_shell",
                    palette.sidebar_primary,
                    backing_name,
                    shell_bg,
                    3.0,
                );
                assert_contrast(
                    mode_name,
                    "sidebar_active_primary_icon_on_pill",
                    palette.sidebar_primary,
                    &format!("{backing_name}+nav_active"),
                    active_bg,
                    3.0,
                );
                assert_contrast(
                    mode_name,
                    "shell_focus_ring",
                    palette.ring,
                    backing_name,
                    shell_bg,
                    3.0,
                );
                assert_contrast(
                    mode_name,
                    "shell_focus_ring_on_hover",
                    palette.ring,
                    &format!("{backing_name}+nav_hover"),
                    hover_bg,
                    3.0,
                );
                assert_contrast(
                    mode_name,
                    "shell_focus_ring_on_active",
                    palette.ring,
                    &format!("{backing_name}+nav_active"),
                    active_bg,
                    3.0,
                );
            }
        }
    }

    #[test]
    fn passthrough_overlay_rgb_helpers_preserve_high_contrast() {
        for is_dark in [false, true] {
            let bg = overlay_background_rgb(is_dark);
            let fg = overlay_foreground_rgb(is_dark);
            let bg_hsla =
                rgb(((bg[0] as u32) << 16) | ((bg[1] as u32) << 8) | (bg[2] as u32)).to_hsla();
            let fg_hsla =
                rgb(((fg[0] as u32) << 16) | ((fg[1] as u32) << 8) | (fg[2] as u32)).to_hsla();
            assert!(contrast_ratio(fg_hsla, bg_hsla) >= 7.0);
        }
    }
}
