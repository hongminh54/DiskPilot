//! Design tokens for the Hybrid UI: one place for colors, spacing, and type sizes.
//!
//! Page code must not hardcode hex values, spacing, or font sizes; it reads them here so
//! a theme change reaches every component at once.

use eframe::egui::Color32;

pub const fn hex(value: u32) -> Color32 {
    Color32::from_rgb(
        ((value >> 16) & 0xFF) as u8,
        ((value >> 8) & 0xFF) as u8,
        (value & 0xFF) as u8,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub background: Color32,
    pub sidebar: Color32,
    pub surface: Color32,
    pub surface_elevated: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub border: Color32,
    pub accent: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
}

pub static DARK: Palette = Palette {
    background: hex(0x1719_1D),
    sidebar: hex(0x1C1F_24),
    surface: hex(0x2226_2C),
    surface_elevated: hex(0x292E_36),
    text_primary: hex(0xF1F3_F5),
    text_secondary: hex(0xA3AA_B4),
    border: hex(0x363C_45),
    accent: hex(0x4C8D_FF),
    success: hex(0x43A9_82),
    warning: hex(0xE5A6_3B),
    danger: hex(0xDF62_62),
};

pub static LIGHT: Palette = Palette {
    background: hex(0xF4F6_F8),
    sidebar: hex(0xFFff_FF),
    surface: hex(0xFFff_FF),
    surface_elevated: hex(0xFFff_FF),
    text_primary: hex(0x2024_2A),
    text_secondary: hex(0x6871_7D),
    border: hex(0xE2E6_EB),
    accent: hex(0x3478_E5),
    success: hex(0x278C_65),
    warning: hex(0xB982_24),
    danger: hex(0xD64F_4F),
};

/// Spacing scale, in logical points.
pub mod space {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 20.0;
    pub const XXL: f32 = 24.0;
    pub const XXXL: f32 = 32.0;
}

/// Typography scale, in points.
pub mod type_scale {
    pub const PAGE_TITLE: f32 = 26.0;
    pub const SECTION_TITLE: f32 = 16.5;
    pub const CARD_TITLE: f32 = 15.0;
    pub const BODY: f32 = 13.5;
    pub const SECONDARY: f32 = 11.5;
    pub const STAT: f32 = 30.0;
}

pub mod layout {
    pub const SIDEBAR_WIDTH: f32 = 208.0;
    pub const CONTENT_PADDING: f32 = 24.0;
    pub const CONTENT_MAX_WIDTH: f32 = 1120.0;
    pub const MIN_WINDOW_WIDTH: f32 = 850.0;
    pub const MIN_WINDOW_HEIGHT: f32 = 600.0;
    pub const ICON: f32 = 18.0;
    pub const ICON_SMALL: f32 = 15.0;
    pub const ROW_HEIGHT: f32 = 34.0;
    pub const NAV_ROW_HEIGHT: f32 = 40.0;
    pub const TABLE_ROW_HEIGHT: f32 = 34.0;
    pub const CAPACITY_BAR_HEIGHT: f32 = 8.0;
}

pub mod radius {
    pub const SMALL: f32 = 6.0;
    pub const MEDIUM: f32 = 10.0;
    pub const LARGE: f32 = 12.0;
    /// Radius for pill-shaped badges; matches a 22 pt tall capsule.
    pub const PILL: f32 = 11.0;
}

/// Named font family holding Segoe UI Semibold when Windows provides it.
pub const SEMIBOLD_FAMILY: &str = "semibold";

impl Palette {
    /// Transparent version of a palette colour, used for tinted surfaces such as
    /// selected navigation rows, badges, and information banners.
    pub fn tint(color: Color32, alpha: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
    }

    /// Opaque mix of a base surface and an overlay colour. Use this for card fills:
    /// a translucent fill would let the drop shadow behind the card show through.
    pub fn mix(base: Color32, overlay: Color32, alpha: u8) -> Color32 {
        let t = alpha as f32 / 255.0;
        let channel =
            |from: u8, to: u8| (from as f32 + (to as f32 - from as f32) * t).round() as u8;
        Color32::from_rgb(
            channel(base.r(), overlay.r()),
            channel(base.g(), overlay.g()),
            channel(base.b(), overlay.b()),
        )
    }

    /// Relative luminance, used to keep text readable on any surface.
    pub fn luminance(color: Color32) -> f32 {
        let channel = |value: u8| {
            let linear = f32::from(value) / 255.0;
            if linear <= 0.03928 {
                linear / 12.92
            } else {
                ((linear + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    /// WCAG contrast ratio between a foreground and background colour.
    pub fn contrast(foreground: Color32, background: Color32) -> f32 {
        let first = Self::luminance(foreground);
        let second = Self::luminance(background);
        let (lighter, darker) = if first > second {
            (first, second)
        } else {
            (second, first)
        };
        (lighter + 0.05) / (darker + 0.05)
    }

    pub fn readable(&self) -> bool {
        Self::contrast(self.text_primary, self.background) >= 4.5
            && Self::contrast(self.text_secondary, self.background) >= 3.0
            && Self::contrast(self.text_primary, self.surface) >= 4.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_palettes_keep_text_readable() {
        assert!(DARK.readable(), "dark text contrast fell below WCAG AA");
        assert!(LIGHT.readable(), "light text contrast fell below WCAG AA");
    }

    #[test]
    fn status_colors_stay_distinct_from_surfaces() {
        for palette in [DARK, LIGHT] {
            for status in [
                palette.success,
                palette.warning,
                palette.danger,
                palette.accent,
            ] {
                assert!(
                    Palette::contrast(status, palette.background) >= 2.0,
                    "a status colour is invisible on the background"
                );
            }
            assert_ne!(palette.success, palette.warning);
            assert_ne!(palette.warning, palette.danger);
        }
    }

    #[test]
    fn hex_parses_token_values() {
        assert_eq!(hex(0xFF_80_40), Color32::from_rgb(255, 128, 64));
        assert_eq!(hex(0x00_00_00), Color32::BLACK);
    }

    #[test]
    fn scales_increase_in_order() {
        assert!(space::XS < space::SM && space::SM < space::MD && space::MD < space::LG);
        assert!(space::LG < space::XL && space::XL < space::XXL && space::XXL < space::XXXL);
        assert!(
            type_scale::SECONDARY < type_scale::BODY
                && type_scale::BODY < type_scale::CARD_TITLE
                && type_scale::CARD_TITLE < type_scale::SECTION_TITLE
                && type_scale::SECTION_TITLE < type_scale::PAGE_TITLE
        );
        assert!(layout::ICON > layout::ICON_SMALL);
    }
}
