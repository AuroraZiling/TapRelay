use nsh_base::Theme;
use nsh_core::{element::Tokens, prelude::*};

pub const LATTE_SHELL_ALPHA: f32 = 0.78;
pub const MACCHIATO_SHELL_ALPHA: f32 = 0.76;

pub const RADIUS_SM_PT: f32 = 4.0;
pub const RADIUS_MD_PT: f32 = 6.0;
pub const RADIUS_LG_PT: f32 = 8.0;
pub const RADIUS_XL_PT: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Palette {
    pub is_dark: bool,
    pub background: Hsla,
    pub foreground: Hsla,
    pub group_box: Hsla,
    pub group_box_foreground: Hsla,
    pub popover: Hsla,
    pub popover_foreground: Hsla,
    pub primary: Hsla,
    pub primary_foreground: Hsla,
    pub primary_hover: Hsla,
    pub primary_active: Hsla,
    pub secondary: Hsla,
    pub secondary_foreground: Hsla,
    pub secondary_hover: Hsla,
    pub secondary_active: Hsla,
    pub muted: Hsla,
    pub muted_foreground: Hsla,
    pub accent: Hsla,
    pub accent_foreground: Hsla,
    pub border: Hsla,
    pub input: Hsla,
    pub ring: Hsla,
    pub switch: Hsla,
    pub danger: Hsla,
    pub danger_foreground: Hsla,
    pub danger_hover: Hsla,
    pub danger_active: Hsla,
    pub success: Hsla,
    pub success_foreground: Hsla,
    pub info: Hsla,
    pub info_foreground: Hsla,
    pub warning: Hsla,
    pub warning_foreground: Hsla,
    pub link: Hsla,
    pub button: Hsla,
    pub button_hover: Hsla,
    pub button_active: Hsla,
    pub scrollbar_thumb: Hsla,
    pub scrollbar_thumb_hover: Hsla,
    pub selection: Hsla,
    pub sidebar: Hsla,
    pub sidebar_foreground: Hsla,
    pub sidebar_primary: Hsla,
    pub sidebar_primary_foreground: Hsla,
    pub sidebar_accent: Hsla,
    pub sidebar_accent_foreground: Hsla,
    pub sidebar_border: Hsla,
    pub title_bar: Hsla,
    pub title_bar_border: Hsla,
    pub shell_solid: Hsla,
    pub shell_alpha: f32,
    pub warning_signal: Hsla,
    pub star_icon: Hsla,
    pub star_banner_bg: Hsla,
    pub star_banner_border: Hsla,
    pub star_link_foreground: Hsla,
    pub about_link_colors: [Hsla; 4],
}

const fn hex(code: u32) -> Hsla {
    rgb(code).to_hsla()
}

impl Palette {
    pub fn latte() -> Self {
        let background = hex(0xEDF1F7);
        let foreground = hex(0x30384B);
        let input = hex(0xACB0BE);
        let primary = hex(0x435AC4);
        let danger = hex(0xAA2741);
        let shell_solid = hex(0xF7F9FC);
        let star_icon = hex(0xBC7000);

        Self {
            is_dark: false,
            background,
            foreground,
            group_box: hex(0xFFFFFF),
            group_box_foreground: foreground,
            popover: hex(0xFFFFFF),
            popover_foreground: foreground,
            primary,
            primary_foreground: hex(0xEFF1F5),
            primary_hover: hex(0x3B50B0),
            primary_active: hex(0x334699),
            secondary: hex(0xE9EEF6),
            secondary_foreground: foreground,
            secondary_hover: hex(0xDCE4F0),
            secondary_active: hex(0xD0DAE9),
            muted: hex(0xE5EAF2),
            muted_foreground: hex(0x5B6578),
            accent: hex(0xDEE5F2),
            accent_foreground: foreground,
            border: hex(0xD5DCE7),
            input,
            ring: primary,
            switch: hex(0x777B8E),
            danger,
            danger_foreground: hex(0xEFF1F5),
            danger_hover: background.blend(danger.opacity(0.9)),
            danger_active: danger.darken(0.1),
            success: hex(0x356E1A),
            success_foreground: hex(0xEFF1F5),
            info: hex(0x176A77),
            info_foreground: hex(0xEFF1F5),
            warning: hex(0x805600),
            warning_foreground: hex(0xEFF1F5),
            link: primary,
            button: background,
            button_hover: input.mix_oklab(transparent_black(), 0.5),
            button_active: input.mix_oklab(transparent_black(), 0.7),
            scrollbar_thumb: input,
            scrollbar_thumb_hover: hex(0x8C8FA1),
            selection: primary.opacity(0.20),
            sidebar: shell_solid,
            sidebar_foreground: foreground,
            sidebar_primary: primary,
            sidebar_primary_foreground: hex(0xEFF1F5),
            sidebar_accent: hex(0xDEE5F2),
            sidebar_accent_foreground: foreground,
            sidebar_border: hex(0xD5DCE7),
            title_bar: shell_solid,
            title_bar_border: hex(0xD5DCE7),
            shell_solid,
            shell_alpha: LATTE_SHELL_ALPHA,
            warning_signal: hex(0xBC8A00),
            star_icon,
            star_banner_bg: hex(0xFEF7E8),
            star_banner_border: hex(0xEDD8B4),
            star_link_foreground: star_icon.darken(0.35),
            about_link_colors: [hex(0x295CC4), hex(0x7C3BB5), hex(0x356E1A), hex(0x805600)],
        }
    }

    pub fn macchiato() -> Self {
        let background = hex(0x1D1F2E);
        let foreground = hex(0xCAD3F5);
        let secondary = hex(0x363A4F);
        let input = hex(0x494D64);
        let primary = hex(0x8AADF4);
        let danger = hex(0xED8796);
        let warning = hex(0xEED49F);
        let shell_solid = hex(0x181926);
        let group_box = hex(0x262A3E);
        let star_icon = hex(0xF5A623);

        Self {
            is_dark: true,
            background,
            foreground,
            group_box,
            group_box_foreground: foreground,
            popover: group_box,
            popover_foreground: foreground,
            primary,
            primary_foreground: shell_solid,
            primary_hover: hex(0x9AB8F7),
            primary_active: rgba(0x8AADF499).to_hsla(),
            secondary,
            secondary_foreground: foreground,
            secondary_hover: hex(0x494D64),
            secondary_active: hex(0x3A3F55),
            muted: hex(0x282A3A),
            muted_foreground: hex(0x9CA5C4),
            accent: hex(0x30344D),
            accent_foreground: foreground,
            border: hex(0x494D64),
            input,
            ring: primary,
            switch: hex(0x70758D),
            danger,
            danger_foreground: shell_solid,
            danger_hover: background.blend(danger.opacity(0.9)),
            danger_active: danger.darken(0.2),
            success: hex(0xA6DA95),
            success_foreground: shell_solid,
            info: hex(0x8BD5CA),
            info_foreground: shell_solid,
            warning,
            warning_foreground: shell_solid,
            link: primary,
            button: input.mix_oklab(transparent_black(), 0.3),
            button_hover: input.mix_oklab(transparent_black(), 0.5),
            button_active: input.mix_oklab(transparent_black(), 0.7),
            scrollbar_thumb: hex(0x494D64),
            scrollbar_thumb_hover: hex(0x5B6078),
            selection: rgba(0x8AADF440).to_hsla(),
            sidebar: shell_solid,
            sidebar_foreground: foreground,
            sidebar_primary: primary,
            sidebar_primary_foreground: shell_solid,
            sidebar_accent: hex(0x30344D),
            sidebar_accent_foreground: foreground,
            sidebar_border: hex(0x494D64),
            title_bar: shell_solid,
            title_bar_border: hex(0x363A4F),
            shell_solid,
            shell_alpha: MACCHIATO_SHELL_ALPHA,
            warning_signal: warning,
            star_icon,
            star_banner_bg: hex(0x2D2A37),
            star_banner_border: hex(0x463F4C),
            star_link_foreground: star_icon.lighten(0.35),
            about_link_colors: [primary, hex(0xC6A0F6), hex(0xA6DA95), warning],
        }
    }

    pub fn for_dark(is_dark: bool) -> Self {
        if is_dark {
            Self::macchiato()
        } else {
            Self::latte()
        }
    }

    pub fn shell_wash(&self) -> Hsla {
        self.shell_solid.opacity(self.shell_alpha)
    }

    pub fn shell_surface(&self, mica_active: bool) -> Hsla {
        if mica_active {
            self.shell_wash()
        } else {
            self.shell_solid
        }
    }

    pub fn shell_nav_hover_bg(&self) -> Hsla {
        self.sidebar_accent.opacity(0.55)
    }

    pub fn shell_nav_active_bg(&self) -> Hsla {
        self.sidebar_accent.opacity(0.80)
    }

    pub fn preference_border(&self) -> Hsla {
        self.border.opacity(if self.is_dark { 0.36 } else { 0.75 })
    }

    pub fn card_border(&self) -> Hsla {
        self.border.opacity(if self.is_dark { 0.34 } else { 0.75 })
    }

    pub fn divider(&self) -> Hsla {
        self.border.opacity(if self.is_dark { 0.24 } else { 0.55 })
    }

    pub fn switch_track_off(&self) -> Hsla {
        if self.is_dark {
            self.secondary
        } else {
            hex(0x8C8FA1)
        }
    }

    pub fn switch_track_off_border(&self) -> Hsla {
        if self.is_dark {
            self.border.opacity(0.55)
        } else {
            self.border
        }
    }

    pub fn switch_track_on(&self) -> Hsla {
        if self.is_dark {
            hex(0x5B82DF)
        } else {
            self.primary
        }
    }

    pub fn switch_thumb_off(&self) -> Hsla {
        if self.is_dark {
            self.foreground
        } else {
            hex(0xFFFFFF)
        }
    }

    pub fn switch_thumb_on(&self) -> Hsla {
        if self.is_dark {
            hex(0xF5F7FF)
        } else {
            hex(0xFFFFFF)
        }
    }

    pub fn segmented_track_bg(&self) -> Hsla {
        if self.is_dark {
            hex(0x1A1C2A)
        } else {
            self.muted
        }
    }

    pub fn segmented_thumb_bg(&self) -> Hsla {
        if self.is_dark {
            self.secondary
        } else {
            self.group_box
        }
    }

    pub fn segmented_thumb_border(&self) -> Hsla {
        self.border.opacity(if self.is_dark { 0.50 } else { 0.75 })
    }

    pub fn keycap_bg(&self) -> Hsla {
        if self.is_dark {
            self.group_box.blend(self.secondary.opacity(0.70))
        } else {
            self.background.blend(self.group_box.opacity(0.45))
        }
    }

    pub fn keycap_border(&self) -> Hsla {
        if self.is_dark {
            self.input.opacity(0.85)
        } else {
            self.border
        }
    }

    pub fn row_hover_bg(&self) -> Hsla {
        if self.is_dark {
            self.accent.opacity(0.40)
        } else {
            self.background.opacity(0.60)
        }
    }

    pub fn row_active_bg(&self) -> Hsla {
        if self.is_dark {
            self.accent.opacity(0.85)
        } else {
            self.accent.opacity(0.70)
        }
    }

    pub fn scope_pill_bg(&self) -> Hsla {
        if self.is_dark {
            self.background.blend(self.secondary.opacity(0.55))
        } else {
            self.muted
        }
    }

    pub fn selected_tint_bg(&self) -> Hsla {
        self.group_box
            .blend(self.primary.opacity(if self.is_dark { 0.12 } else { 0.10 }))
    }

    pub fn selected_tint_hover_bg(&self) -> Hsla {
        self.group_box
            .blend(self.primary.opacity(if self.is_dark { 0.16 } else { 0.08 }))
    }

    pub fn selected_tint_active_bg(&self) -> Hsla {
        self.group_box
            .blend(self.primary.opacity(if self.is_dark { 0.16 } else { 0.12 }))
    }

    pub fn light_choice_hover_bg(&self) -> Hsla {
        if self.is_dark {
            self.secondary_hover
        } else {
            self.group_box.blend(self.primary.opacity(0.04))
        }
    }

    pub fn active_receiver_bg(&self) -> Hsla {
        self.group_box
            .blend(self.primary.opacity(if self.is_dark { 0.06 } else { 0.04 }))
    }

    pub fn active_receiver_border(&self) -> Hsla {
        self.group_box
            .blend(self.success.opacity(if self.is_dark { 0.34 } else { 0.28 }))
    }

    pub fn failed_receiver_border(&self) -> Hsla {
        self.group_box
            .blend(self.danger.opacity(if self.is_dark { 0.42 } else { 0.35 }))
    }

    pub fn busy_receiver_border(&self) -> Hsla {
        self.group_box
            .blend(self.primary.opacity(if self.is_dark { 0.36 } else { 0.30 }))
    }

    pub fn device_tile_bg(&self) -> Hsla {
        if self.is_dark {
            self.background.blend(self.secondary.opacity(0.65))
        } else {
            self.muted
        }
    }

    pub fn device_tile_muted_bg(&self) -> Hsla {
        if self.is_dark {
            self.group_box.blend(self.secondary.opacity(0.35))
        } else {
            self.muted.opacity(0.65)
        }
    }

    pub fn success_tint_bg(&self) -> Hsla {
        self.group_box
            .blend(self.success.opacity(if self.is_dark { 0.14 } else { 0.10 }))
    }

    pub fn danger_tint_bg(&self) -> Hsla {
        self.group_box
            .blend(self.danger.opacity(if self.is_dark { 0.14 } else { 0.10 }))
    }
}

pub fn adaptive_color(pick: impl Fn(&Palette) -> Hsla) -> AdaptiveColor {
    let light = Palette::latte();
    let dark = Palette::macchiato();
    AdaptiveColor::new(pick(&light), pick(&dark))
}

pub fn current_palette() -> Palette {
    Palette::for_dark(dark())
}

pub fn shell_wash() -> AdaptiveColor {
    adaptive_color(Palette::shell_wash)
}

pub fn shell_solid() -> AdaptiveColor {
    adaptive_color(|p| p.shell_solid)
}

pub fn shell_surface(mica_active: bool) -> AdaptiveColor {
    adaptive_color(|p| p.shell_surface(mica_active))
}

pub fn shell_nav_hover_bg() -> AdaptiveColor {
    adaptive_color(Palette::shell_nav_hover_bg)
}

pub fn shell_nav_active_bg() -> AdaptiveColor {
    adaptive_color(Palette::shell_nav_active_bg)
}

pub fn nsh_theme() -> Theme {
    let mut theme = Theme::default();
    let set = |theme: &mut Theme, key: &str, pick: fn(&Palette) -> Hsla| {
        theme.set_color(key, adaptive_color(pick));
    };

    set(&mut theme, "background", |p| p.background);
    set(&mut theme, "foreground", |p| p.foreground);
    set(&mut theme, "card", |p| p.group_box);
    set(&mut theme, "card-foreground", |p| p.group_box_foreground);
    set(&mut theme, "group-box", |p| p.group_box);
    set(&mut theme, "group-box-foreground", |p| {
        p.group_box_foreground
    });
    set(&mut theme, "popover", |p| p.popover);
    set(&mut theme, "popover-foreground", |p| p.popover_foreground);
    set(&mut theme, "primary", |p| p.primary);
    set(&mut theme, "primary-foreground", |p| p.primary_foreground);
    set(&mut theme, "primary-hover", |p| p.primary_hover);
    set(&mut theme, "primary-active", |p| p.primary_active);
    set(&mut theme, "secondary", |p| p.secondary);
    set(&mut theme, "secondary-foreground", |p| {
        p.secondary_foreground
    });
    set(&mut theme, "secondary-hover", |p| p.secondary_hover);
    set(&mut theme, "secondary-active", |p| p.secondary_active);
    set(&mut theme, "muted", |p| p.muted);
    set(&mut theme, "muted-foreground", |p| p.muted_foreground);
    set(&mut theme, "accent", |p| p.accent);
    set(&mut theme, "accent-foreground", |p| p.accent_foreground);
    set(&mut theme, "destructive", |p| p.danger);
    set(&mut theme, "destructive-foreground", |p| {
        p.danger_foreground
    });
    set(&mut theme, "danger-hover", |p| p.danger_hover);
    set(&mut theme, "danger-active", |p| p.danger_active);
    set(&mut theme, "border", |p| p.border);
    set(&mut theme, "input", |p| p.input);
    set(&mut theme, "ring", |p| p.ring);
    set(&mut theme, "switch", |p| p.switch);
    set(&mut theme, "success", |p| p.success);
    set(&mut theme, "success-foreground", |p| p.success_foreground);
    set(&mut theme, "info", |p| p.info);
    set(&mut theme, "info-foreground", |p| p.info_foreground);
    set(&mut theme, "warning", |p| p.warning);
    set(&mut theme, "warning-foreground", |p| p.warning_foreground);
    set(&mut theme, "link", |p| p.link);
    set(&mut theme, "button", |p| p.button);
    set(&mut theme, "button-hover", |p| p.button_hover);
    set(&mut theme, "button-active", |p| p.button_active);
    set(&mut theme, "scrollbar-thumb", |p| p.scrollbar_thumb);
    set(&mut theme, "scrollbar-thumb-hover", |p| {
        p.scrollbar_thumb_hover
    });
    set(&mut theme, "selection", |p| p.selection);
    set(&mut theme, "sidebar", |p| p.sidebar);
    set(&mut theme, "sidebar-foreground", |p| p.sidebar_foreground);
    set(&mut theme, "sidebar-primary", |p| p.sidebar_primary);
    set(&mut theme, "sidebar-primary-foreground", |p| {
        p.sidebar_primary_foreground
    });
    set(&mut theme, "sidebar-accent", |p| p.sidebar_accent);
    set(&mut theme, "sidebar-accent-foreground", |p| {
        p.sidebar_accent_foreground
    });
    set(&mut theme, "sidebar-border", |p| p.sidebar_border);
    set(&mut theme, "sidebar-ring", |p| p.ring);
    set(&mut theme, "title-bar", |p| p.title_bar);
    set(&mut theme, "title-bar-border", |p| p.title_bar_border);
    set(&mut theme, "shell-solid", |p| p.shell_solid);
    set(&mut theme, "shell-wash", Palette::shell_wash);
    set(&mut theme, "warning-signal", |p| p.warning_signal);
    set(&mut theme, "star-icon", |p| p.star_icon);
    set(&mut theme, "star-banner-bg", |p| p.star_banner_bg);
    set(&mut theme, "star-banner-border", |p| p.star_banner_border);
    set(&mut theme, "star-link-foreground", |p| {
        p.star_link_foreground
    });
    set(&mut theme, "about-link-1", |p| p.about_link_colors[0]);
    set(&mut theme, "about-link-2", |p| p.about_link_colors[1]);
    set(&mut theme, "about-link-3", |p| p.about_link_colors[2]);
    set(&mut theme, "about-link-4", |p| p.about_link_colors[3]);
    set(&mut theme, "chart-1", |p| p.about_link_colors[0]);
    set(&mut theme, "chart-2", |p| p.about_link_colors[1]);
    set(&mut theme, "chart-3", |p| p.about_link_colors[2]);
    set(&mut theme, "chart-4", |p| p.about_link_colors[3]);
    set(&mut theme, "chart-5", |p| p.danger);

    theme.set_number("radius-sm", RADIUS_SM_PT);
    theme.set_number("radius", RADIUS_MD_PT);
    theme.set_number("radius-lg", RADIUS_LG_PT);
    theme.set_number("radius-xl", RADIUS_XL_PT);

    theme
}

pub fn theme_tokens() -> Tokens {
    nsh_theme().into_tokens()
}

pub fn install_theme() {
    set_tokens(theme_tokens());
}

pub fn hsla_to_rgb_bytes(color: Hsla) -> [u8; 3] {
    let rgba = color.to_rgb();
    let to_u8 = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    [to_u8(rgba.r), to_u8(rgba.g), to_u8(rgba.b)]
}

pub fn overlay_background_rgb(is_dark: bool) -> [u8; 3] {
    hsla_to_rgb_bytes(Palette::for_dark(is_dark).group_box)
}

pub fn overlay_foreground_rgb(is_dark: bool) -> [u8; 3] {
    hsla_to_rgb_bytes(Palette::for_dark(is_dark).foreground)
}
