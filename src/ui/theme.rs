//! Theme construction: Dark, Light, and System, all built from the shared tokens.
//!
//! One style is produced for one palette, so no page carries its own theme code.

use super::tokens::{self, DARK, LIGHT, Palette};
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Stroke, Style, Visuals};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::Dark => "Dark",
            ThemeMode::Light => "Light",
            ThemeMode::System => "Match Windows",
        }
    }

    pub fn palette(self, system_light: bool) -> Palette {
        match self {
            ThemeMode::Dark => DARK,
            ThemeMode::Light => LIGHT,
            ThemeMode::System => {
                if system_light {
                    LIGHT
                } else {
                    DARK
                }
            }
        }
    }
}

/// True when the resolved appearance needs a fresh Windows query.
fn should_refresh(mode: ThemeMode, checked: Option<Instant>, now: Instant) -> bool {
    mode == ThemeMode::System
        && match checked {
            None => true,
            Some(at) => now.duration_since(at) >= Duration::from_secs(30),
        }
}

/// Tracks which palette is live so the style is rebuilt only when it actually changes.
pub struct Theme {
    pub mode: ThemeMode,
    pub palette: Palette,
    system_light: bool,
    checked: Option<Instant>,
    applied: Option<(ThemeMode, bool)>,
    fonts_installed: bool,
}

impl Theme {
    pub fn new(mode: ThemeMode) -> Self {
        let system_light = mode == ThemeMode::System && system_prefers_light();
        let palette = mode.palette(system_light);
        Self {
            mode,
            palette,
            system_light,
            checked: (mode == ThemeMode::System).then(Instant::now),
            applied: None,
            fonts_installed: false,
        }
    }

    pub fn set_mode(&mut self, mode: ThemeMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.checked = None;
    }

    /// Re-reads the Windows app-mode setting at most every 30 seconds, in System mode only.
    pub fn refresh(&mut self, now: Instant) {
        if should_refresh(self.mode, self.checked, now) {
            self.system_light = system_prefers_light();
            self.checked = Some(now);
        }
    }

    /// Applies the style once per resolved change and reports the palette in use.
    pub fn apply(&mut self, context: &egui::Context) -> Palette {
        // Hosts that do not install fonts in their creation closure (tests, embedders)
        // still get the semibold family before their first frame is laid out.
        if !self.fonts_installed {
            install_system_font(context);
            self.fonts_installed = true;
        }
        self.palette = self.mode.palette(self.system_light);
        debug_assert!(
            self.palette.readable(),
            "theme tokens must keep text readable"
        );
        let state = (self.mode, self.system_light);
        if self.applied != Some(state) {
            context.set_style(style_for(self.palette));
            self.applied = Some(state);
        }
        self.palette
    }
}

pub fn style_for(palette: Palette) -> Style {
    let light = palette.background == LIGHT.background;
    let visuals = if light {
        Visuals::light()
    } else {
        Visuals::dark()
    };
    let mut style = Style {
        visuals,
        ..Style::default()
    };
    let colors = &mut style.visuals;
    colors.panel_fill = palette.background;
    colors.window_fill = palette.surface;
    colors.faint_bg_color = palette.sidebar;
    colors.extreme_bg_color = palette.surface_elevated;
    colors.hyperlink_color = palette.accent;
    colors.override_text_color = None;
    colors.selection.bg_fill = Palette::tint(palette.accent, 90);
    colors.selection.stroke.color = palette.text_primary;
    colors.slider_trailing_fill = true;
    colors.widgets.noninteractive.fg_stroke.color = palette.text_primary;
    colors.widgets.noninteractive.bg_stroke.color = palette.border;
    colors.widgets.noninteractive.bg_fill = palette.surface;
    colors.widgets.noninteractive.weak_bg_fill = palette.surface;
    colors.widgets.inactive.fg_stroke.color = palette.text_primary;
    colors.widgets.inactive.bg_fill = palette.surface_elevated;
    colors.widgets.inactive.weak_bg_fill = palette.surface;
    colors.widgets.inactive.bg_stroke.color = palette.border;
    colors.widgets.hovered.fg_stroke.color = palette.text_primary;
    colors.widgets.hovered.bg_fill = palette.surface_elevated;
    colors.widgets.hovered.weak_bg_fill = palette.surface_elevated;
    colors.widgets.hovered.bg_stroke.color = palette.accent;
    colors.widgets.active.fg_stroke.color = palette.text_primary;
    colors.widgets.active.bg_fill = palette.accent;
    colors.widgets.active.weak_bg_fill = Palette::tint(palette.accent, 70);
    colors.widgets.active.bg_stroke.color = palette.accent;
    colors.widgets.open.fg_stroke.color = palette.text_primary;
    colors.widgets.open.bg_fill = palette.surface_elevated;
    colors.widgets.open.weak_bg_fill = palette.surface_elevated;
    colors.widgets.open.bg_stroke.color = palette.accent;
    // One control radius for every widget keeps custom frames and native widgets in step.
    for widget in [
        &mut colors.widgets.noninteractive,
        &mut colors.widgets.inactive,
        &mut colors.widgets.hovered,
        &mut colors.widgets.active,
        &mut colors.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(tokens::radius::SMALL as u8);
    }
    let shadow = egui::Shadow {
        offset: [0, 2],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(48),
    };
    colors.window_shadow = shadow;
    colors.popup_shadow = shadow;
    colors.window_corner_radius = egui::CornerRadius::same(tokens::radius::MEDIUM as u8);
    colors.menu_corner_radius = egui::CornerRadius::same(tokens::radius::SMALL as u8);
    colors.window_stroke = Stroke::new(1.0_f32, palette.border);
    colors.warn_fg_color = palette.warning;
    colors.error_fg_color = palette.danger;

    style.spacing.item_spacing = egui::vec2(tokens::space::SM, tokens::space::SM);
    style.spacing.window_margin = egui::Margin::same(tokens::space::LG as i8);
    style.spacing.button_padding = egui::vec2(tokens::space::MD, 7.0);
    style.spacing.indent = tokens::space::MD;
    style.spacing.interact_size = egui::vec2(44.0, tokens::layout::ROW_HEIGHT);
    style.spacing.slider_width = 180.0;
    style.spacing.text_edit_width = 240.0;
    style.spacing.icon_width = tokens::layout::ICON;
    style.spacing.icon_width_inner = 10.0;
    style.spacing.icon_spacing = tokens::space::SM;
    style.spacing.menu_margin = egui::Margin::same(tokens::space::XS as i8);
    let mut scroll = egui::style::ScrollStyle::thin();
    scroll.bar_width = 8.0;
    scroll.floating_width = 4.0;
    scroll.floating_allocated_width = 4.0;
    style.spacing.scroll = scroll;

    set_text_size(
        &mut style,
        egui::TextStyle::Heading,
        tokens::type_scale::PAGE_TITLE,
    );
    set_text_size(&mut style, egui::TextStyle::Body, tokens::type_scale::BODY);
    set_text_size(
        &mut style,
        egui::TextStyle::Button,
        tokens::type_scale::BODY,
    );
    set_text_size(
        &mut style,
        egui::TextStyle::Small,
        tokens::type_scale::SECONDARY,
    );
    set_text_size(&mut style, egui::TextStyle::Monospace, 12.5);
    style
}

fn set_text_size(style: &mut Style, which: egui::TextStyle, size: f32) {
    if let Some(font_id) = style.text_styles.get_mut(&which) {
        font_id.size = size;
    }
}

/// Loads Segoe UI and Segoe UI Semibold from the Windows font folder when present,
/// so headings have a real weight hierarchy without shipping font files in the repository.
///
/// The named family is always registered, falling back to the regular face, so that
/// `FontFamily::Name("semibold")` can be requested on any platform without a panic.
pub fn install_system_font(context: &egui::Context) -> bool {
    let mut fonts = FontDefinitions::default();
    let default_proportional = fonts
        .families
        .get(&FontFamily::Proportional)
        .and_then(|names| names.first())
        .cloned();

    let regular = segoe_ui_bytes(&["segoeui.ttf", "SegoeUI.ttf"]).map(|bytes| {
        fonts
            .font_data
            .insert("segoe-ui".to_owned(), Arc::new(FontData::from_owned(bytes)));
        "segoe-ui".to_owned()
    });
    if let Some(name) = &regular {
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, name.clone());
    }

    let semibold = segoe_ui_bytes(&["seguisb.ttf", "segoeuib.ttf"]).map(|bytes| {
        fonts.font_data.insert(
            "segoe-ui-semibold".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        "segoe-ui-semibold".to_owned()
    });
    // Keep the named family resolvable when Windows lacks the semibold face:
    // it falls back to the regular face instead of a missing-font panic.
    let fallback = semibold
        .or(regular.clone())
        .or(default_proportional)
        .unwrap_or_else(|| "Ubuntu-Light".to_owned());
    fonts.families.insert(
        FontFamily::Name(tokens::SEMIBOLD_FAMILY.into()),
        vec![fallback],
    );
    context.set_fonts(fonts);
    regular.is_some()
}

fn segoe_ui_bytes(files: &[&str]) -> Option<Vec<u8>> {
    let windir = std::env::var_os("WINDIR")?;
    let folder = PathBuf::from(windir).join("Fonts");
    for file in files {
        if let Ok(bytes) = fs::read(folder.join(file)) {
            return Some(bytes);
        }
    }
    None
}

/// Reads the Windows app-mode setting; other platforms keep the dark default.
#[cfg(windows)]
pub fn system_prefers_light() -> bool {
    use std::ffi::c_void;
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_DWORD, RegGetValueW};

    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let value: Vec<u16> = "AppsUseLightTheme".encode_utf16().chain(Some(0)).collect();
    let mut data = 0u32;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_DWORD,
            std::ptr::null_mut(),
            std::ptr::addr_of_mut!(data).cast::<c_void>(),
            std::ptr::addr_of_mut!(size),
        )
    };
    status == 0 && size == size_of::<u32>() as u32 && data != 0
}

#[cfg(not(windows))]
pub fn system_prefers_light() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_pick_the_expected_palette() {
        assert_eq!(ThemeMode::Dark.palette(true), DARK);
        assert_eq!(ThemeMode::Light.palette(false), LIGHT);
        assert_eq!(ThemeMode::System.palette(true), LIGHT);
        assert_eq!(ThemeMode::System.palette(false), DARK);
        assert_eq!(ThemeMode::default(), ThemeMode::Dark);
        assert_eq!(ThemeMode::System.label(), "Match Windows");
    }

    #[test]
    fn refresh_is_limited_to_system_mode_and_a_timer() {
        let now = Instant::now();
        assert!(!should_refresh(ThemeMode::Dark, None, now));
        assert!(!should_refresh(ThemeMode::Light, None, now));
        assert!(should_refresh(ThemeMode::System, None, now));
        assert!(
            !should_refresh(ThemeMode::System, Some(now - Duration::from_secs(5)), now),
            "a recent query must not repeat"
        );
        assert!(should_refresh(
            ThemeMode::System,
            Some(now - Duration::from_secs(31)),
            now
        ));
    }

    #[test]
    fn style_carries_the_palette_into_every_slot() {
        for palette in [DARK, LIGHT] {
            let style = style_for(palette);
            assert_eq!(style.visuals.panel_fill, palette.background);
            assert_eq!(style.visuals.window_fill, palette.surface);
            assert_eq!(style.visuals.extreme_bg_color, palette.surface_elevated);
            assert_eq!(style.visuals.faint_bg_color, palette.sidebar);
            assert_eq!(style.visuals.hyperlink_color, palette.accent);
            assert_eq!(
                style.visuals.widgets.noninteractive.fg_stroke.color,
                palette.text_primary
            );
            assert_eq!(
                style.visuals.widgets.inactive.bg_fill,
                palette.surface_elevated
            );
            assert_eq!(
                style.visuals.widgets.active.bg_fill, palette.accent,
                "the pressed state must read as accent"
            );
            assert_eq!(
                style.text_styles[&egui::TextStyle::Heading].size,
                tokens::type_scale::PAGE_TITLE
            );
            assert_eq!(
                style.text_styles[&egui::TextStyle::Small].size,
                tokens::type_scale::SECONDARY
            );
            assert_eq!(style.spacing.item_spacing.x, tokens::space::SM);
        }
    }

    #[test]
    fn the_style_is_reapplied_only_on_a_real_change() {
        let context = egui::Context::default();
        let mut theme = Theme::new(ThemeMode::Dark);
        assert_eq!(theme.apply(&context), DARK);
        assert_eq!(context.style().visuals.panel_fill, DARK.background);
        theme.apply(&context);
        assert_eq!(context.style().visuals.panel_fill, DARK.background);

        theme.set_mode(ThemeMode::Light);
        assert_eq!(theme.apply(&context), LIGHT);
        assert_eq!(context.style().visuals.panel_fill, LIGHT.background);

        theme.set_mode(ThemeMode::Dark);
        assert_eq!(theme.apply(&context), DARK);
        assert_eq!(context.style().visuals.panel_fill, DARK.background);
    }

    #[test]
    fn dark_theme_never_queries_the_registry() {
        let theme = Theme::new(ThemeMode::Dark);
        assert!(
            !theme.system_light,
            "a dark start must not read Windows settings"
        );
        assert!(theme.checked.is_none());
        let system = Theme::new(ThemeMode::System);
        assert_eq!(system.system_light, system_prefers_light());
    }

    #[test]
    fn mode_round_trips_through_settings() {
        #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
        struct Holder {
            theme: ThemeMode,
        }
        let text = toml::to_string(&Holder {
            theme: ThemeMode::System,
        })
        .expect("serialize");
        assert!(text.contains("System"), "got {text}");
        assert_eq!(
            toml::from_str::<Holder>(&text).expect("deserialize"),
            Holder {
                theme: ThemeMode::System
            }
        );
    }
}
