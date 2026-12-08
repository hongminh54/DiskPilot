//! Shared Hybrid UI components: headers, banners, badges, capacity bars, dialogs.
//!
//! Components take data and a palette; they never read application state or hardcode colors.

use super::{
    icons::{self, Icon},
    tokens::{self, Palette},
};
use eframe::egui::{self, Color32, Rect, Stroke, Vec2};

/// Severity of a notice, badge, or destructive action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Info,
    Success,
    Warning,
    Danger,
}

impl Tone {
    pub fn color(self, palette: &Palette) -> Color32 {
        match self {
            Tone::Neutral => palette.text_secondary,
            Tone::Info => palette.accent,
            Tone::Success => palette.success,
            Tone::Warning => palette.warning,
            Tone::Danger => palette.danger,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Tone::Neutral => Icon::Info,
            Tone::Info => Icon::Info,
            Tone::Success => Icon::Success,
            Tone::Warning => Icon::Warning,
            Tone::Danger => Icon::Danger,
        }
    }
}

/// Page title with an optional description and right-aligned actions.
pub struct Header<'a> {
    pub icon: Option<Icon>,
    pub title: &'a str,
    pub description: Option<&'a str>,
}

impl<'a> Header<'a> {
    pub fn new(title: &'a str) -> Self {
        Self {
            icon: None,
            title,
            description: None,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn description(mut self, text: &'a str) -> Self {
        self.description = Some(text);
        self
    }

    pub fn show(self, ui: &mut egui::Ui, palette: &Palette, actions: impl FnOnce(&mut egui::Ui)) {
        ui.horizontal(|ui| {
            if let Some(icon) = self.icon {
                icons::draw(ui, icon, tokens::type_scale::PAGE_TITLE, palette.accent);
            }
            ui.heading(egui::RichText::new(self.title).size(tokens::type_scale::PAGE_TITLE));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                actions(ui);
            });
        });
        if let Some(description) = self.description {
            ui.label(
                egui::RichText::new(description)
                    .size(tokens::type_scale::SECONDARY)
                    .color(palette.text_secondary),
            );
        }
        ui.add_space(tokens::space::XL);
    }
}

/// Section title used inside a group, smaller than a page title.
pub fn section_title(ui: &mut egui::Ui, palette: &Palette, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .size(tokens::type_scale::SECTION_TITLE)
            .strong()
            .color(palette.text_primary),
    );
}

/// Compact dashboard statistic with a subdued surface and one clear value.
pub fn metric_tile(ui: &mut egui::Ui, palette: &Palette, icon: Icon, label: &str, value: &str) {
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(tokens::radius::SMALL)
        .inner_margin(egui::Margin::same(tokens::space::MD as i8))
        .show(ui, |ui| {
            ui.set_min_height(52.0);
            ui.horizontal(|ui| {
                icons::draw(ui, icon, tokens::layout::ICON, palette.accent);
                ui.vertical(|ui| {
                    caption(ui, palette, label);
                    ui.label(
                        egui::RichText::new(value)
                            .size(tokens::type_scale::CARD_TITLE)
                            .strong()
                            .color(palette.text_primary),
                    );
                });
            });
        });
}

/// Caption text for metadata, secondary information, and hints.
pub fn caption(ui: &mut egui::Ui, palette: &Palette, text: impl Into<String>) {
    ui.label(
        egui::RichText::new(text)
            .size(tokens::type_scale::SECONDARY)
            .color(palette.text_secondary),
    );
}

/// Full-width sidebar item with a shared icon, selected surface, and hover treatment.
pub fn navigation_item(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    label: &str,
    selected: bool,
) -> egui::Response {
    let width = ui.available_width();
    let response = ui.add_sized(
        [width, tokens::layout::NAV_ROW_HEIGHT],
        egui::Button::new(format!("      {label}"))
            .selected(selected)
            .corner_radius(tokens::radius::SMALL),
    );
    let rect = response.rect;
    let icon_color = if selected {
        palette.accent
    } else {
        palette.text_secondary
    };
    icons::paint(
        ui,
        Rect::from_center_size(
            rect.left_center() + Vec2::new(18.0, 0.0),
            Vec2::splat(tokens::layout::ICON),
        ),
        icon,
        icon_color,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn banner(ui: &mut egui::Ui, palette: &Palette, tone: Tone, text: impl Into<String>) {
    let text = text.into();
    let color = tone.color(palette);
    let icon = tone.icon();
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(tokens::radius::SMALL)
        .inner_margin(egui::Margin::symmetric(
            tokens::space::MD as i8,
            tokens::space::SM as i8,
        ))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                icons::draw(ui, icon, tokens::layout::ICON, color);
                ui.label(
                    egui::RichText::new(text)
                        .size(tokens::type_scale::BODY)
                        .color(palette.text_primary),
                );
            });
        });
}

/// Small icon-plus-text marker. The text carries the meaning, so colour is never the only cue.
pub fn status_badge(ui: &mut egui::Ui, palette: &Palette, tone: Tone, label: &str) {
    let color = tone.color(palette);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::space::XS;
        icons::draw(ui, tone.icon(), tokens::layout::ICON_SMALL, color);
        ui.label(
            egui::RichText::new(label)
                .size(tokens::type_scale::SECONDARY)
                .color(color),
        );
    });
}

/// Neutral placeholder shown when a list or panel has no data yet.
pub fn empty_state(ui: &mut egui::Ui, palette: &Palette, icon: Icon, title: &str, hint: &str) {
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(tokens::radius::SMALL)
        .inner_margin(egui::Margin::same(tokens::space::LG as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                icons::draw(ui, icon, tokens::type_scale::STAT, palette.text_secondary);
                ui.add_space(tokens::space::XS);
                ui.label(egui::RichText::new(title).size(tokens::type_scale::CARD_TITLE));
                ui.label(
                    egui::RichText::new(hint)
                        .size(tokens::type_scale::SECONDARY)
                        .color(palette.text_secondary),
                );
            });
        });
}

/// Colour for a drive based on how much free space remains.
pub fn capacity_color(
    palette: &Palette,
    free_percent: f64,
    warning: f64,
    critical: f64,
) -> Color32 {
    if free_percent <= critical {
        palette.danger
    } else if free_percent <= warning {
        palette.warning
    } else {
        palette.success
    }
}

/// Compact capacity bar with the percentage label inside the track.
pub fn capacity_bar(
    ui: &mut egui::Ui,
    palette: &Palette,
    used_fraction: f32,
    color: Color32,
    label: &str,
) {
    let used = used_fraction.clamp(0.0, 1.0);
    let height = tokens::layout::CAPACITY_BAR_HEIGHT;
    let width = ui.available_width().max(80.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, palette.surface_elevated);
    if used > 0.0 {
        let filled = Rect::from_min_max(
            rect.min,
            rect.right_center() - Vec2::new((1.0 - used) * width, 0.0),
        );
        painter.rect_filled(filled.intersect(rect), 4.0, color);
    }
    painter.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(tokens::type_scale::SECONDARY),
        palette.text_primary,
    );
}

/// One drive as a card: title, kind, capacity bar, and the three byte figures.
pub struct CapacityRow<'a> {
    pub root: &'a str,
    pub label: &'a str,
    pub kind: &'a str,
    pub used_fraction: f32,
    pub free_percent: f64,
    pub used: &'a str,
    pub free: &'a str,
    pub total: &'a str,
    pub prominent: bool,
}

pub fn capacity_card(ui: &mut egui::Ui, palette: &Palette, row: &CapacityRow, color: Color32) {
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(if row.prominent {
            tokens::radius::MEDIUM
        } else {
            tokens::radius::SMALL
        })
        .inner_margin(egui::Margin::same(tokens::space::MD as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                icons::draw(ui, Icon::Drive, tokens::layout::ICON, color);
                ui.label(
                    egui::RichText::new(format!(
                        "{}  {}",
                        row.root.trim_end_matches('\\'),
                        row.label
                    ))
                    .size(tokens::type_scale::CARD_TITLE)
                    .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if row.prominent {
                        status_badge(ui, palette, Tone::Info, "System drive");
                    }
                    caption(ui, palette, row.kind);
                });
            });
            ui.add_space(tokens::space::XS);
            capacity_bar(
                ui,
                palette,
                row.used_fraction,
                color,
                &format!("{:.1}% used", (100.0 - row.free_percent).clamp(0.0, 100.0)),
            );
            ui.add_space(tokens::space::XS);
            ui.horizontal(|ui| {
                for part in [
                    format!("{} used", row.used),
                    format!("{} free", row.free),
                    format!("{} total", row.total),
                ] {
                    ui.label(
                        egui::RichText::new(part)
                            .size(tokens::type_scale::SECONDARY)
                            .color(palette.text_secondary),
                    );
                    ui.separator();
                }
            });
        });
    ui.add_space(tokens::space::SM);
}

/// A labelled single-line text field with an optional browse button.
/// Returns true when the browse button was clicked.
pub fn path_field(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    value: &mut String,
    hint: &str,
    browse_label: Option<&str>,
) -> bool {
    let mut browse = false;
    ui.horizontal(|ui| {
        ui.label(label);
        let button_space = browse_label.map_or(0.0, |text| 70.0 + text.len() as f32 * 3.5);
        let mut edit = egui::TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width((ui.available_width() - button_space - tokens::space::MD).max(120.0));
        edit = edit.font(egui::FontId::proportional(tokens::type_scale::BODY));
        ui.add(edit);
        if let Some(text) = browse_label {
            if secondary_button(ui, palette, text).clicked() {
                browse = true;
            }
        }
    });
    browse
}

pub fn primary_button(ui: &mut egui::Ui, palette: &Palette, text: &str) -> egui::Response {
    let button = egui::Button::new(
        egui::RichText::new(text)
            .size(tokens::type_scale::BODY)
            .color(if palette.background == tokens::LIGHT.background {
                Color32::WHITE
            } else {
                palette.text_primary
            }),
    )
    .fill(palette.accent)
    .stroke(Stroke::new(1.0_f32, palette.accent))
    .corner_radius(tokens::radius::SMALL)
    .min_size(Vec2::new(0.0, tokens::layout::ROW_HEIGHT));
    ui.add_sized(
        [
            ui.available_width().min(text.len() as f32 * 7.5 + 32.0),
            tokens::layout::ROW_HEIGHT,
        ],
        button,
    )
}

pub fn secondary_button(ui: &mut egui::Ui, palette: &Palette, text: &str) -> egui::Response {
    let button = egui::Button::new(
        egui::RichText::new(text)
            .size(tokens::type_scale::BODY)
            .color(palette.text_primary),
    )
    .fill(palette.surface_elevated)
    .stroke(Stroke::new(1.0_f32, palette.border))
    .corner_radius(tokens::radius::SMALL)
    .min_size(Vec2::new(0.0, tokens::layout::ROW_HEIGHT));
    ui.add(button)
}

/// Square icon-only control. The tooltip is required, per the design system.
pub fn icon_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    tooltip: &str,
) -> egui::Response {
    let response = ui.add(
        egui::Button::new("")
            .fill(palette.surface_elevated)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(tokens::radius::SMALL)
            .min_size(Vec2::splat(tokens::layout::ROW_HEIGHT)),
    );
    icons::paint(ui, response.rect.shrink(4.0), icon, palette.text_primary);
    response.on_hover_text(tooltip)
}

pub enum Confirm {
    Pending,
    Confirmed,
    Cancelled,
}

/// Modal confirmation for anything that changes user data or settings history.
pub fn confirm_dialog(
    ui: &mut egui::Ui,
    palette: &Palette,
    title: &str,
    tone: Tone,
    lines: &[&str],
    confirm_label: &str,
    cancel_label: &str,
) -> Confirm {
    let mut result = Confirm::Pending;
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            egui::Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(tokens::radius::MEDIUM)
                .inner_margin(egui::Margin::same(tokens::space::LG as i8)),
        )
        .show(ui.ctx(), |ui| {
            ui.set_width(420.0);
            for line in lines {
                ui.label(
                    egui::RichText::new(*line)
                        .size(tokens::type_scale::BODY)
                        .color(palette.text_primary),
                );
                ui.add_space(tokens::space::XS);
            }
            ui.add_space(tokens::space::SM);
            ui.horizontal(|ui| {
                let button = egui::Button::new(
                    egui::RichText::new(confirm_label)
                        .size(tokens::type_scale::BODY)
                        .color(palette.text_primary),
                )
                .fill(tone.color(palette))
                .stroke(Stroke::new(1.0_f32, tone.color(palette)))
                .corner_radius(tokens::radius::SMALL)
                .min_size(Vec2::new(0.0, tokens::layout::ROW_HEIGHT));
                if ui.add(button).clicked() {
                    result = Confirm::Confirmed;
                }
                if secondary_button(ui, palette, cancel_label).clicked() {
                    result = Confirm::Cancelled;
                }
            });
        });
    result
}

/// Spinner plus label for a running task; the only loading indicator pages should use.
pub fn progress_line(ui: &mut egui::Ui, palette: &Palette, text: &str) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(
            egui::RichText::new(text)
                .size(tokens::type_scale::BODY)
                .color(palette.text_secondary),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tokens::{DARK, LIGHT};
    use eframe::egui::Pos2;

    #[test]
    fn tones_map_to_distinct_palette_colors() {
        for palette in [DARK, LIGHT] {
            let colors = [
                Tone::Neutral.color(&palette),
                Tone::Info.color(&palette),
                Tone::Success.color(&palette),
                Tone::Warning.color(&palette),
                Tone::Danger.color(&palette),
            ];
            for (index, color) in colors.iter().enumerate() {
                for other in colors[index + 1..].iter() {
                    assert_ne!(color, other, "two tones share a colour");
                }
            }
            assert_eq!(Tone::Danger.color(&palette), palette.danger);
            assert_eq!(Tone::Success.color(&palette), palette.success);
        }
    }

    #[test]
    fn tones_never_rely_on_colour_alone() {
        assert_ne!(Tone::Warning.icon(), Tone::Danger.icon());
        assert_ne!(Tone::Success.icon(), Tone::Info.icon());
        for tone in [
            Tone::Neutral,
            Tone::Info,
            Tone::Success,
            Tone::Warning,
            Tone::Danger,
        ] {
            assert!(icons::ALL.contains(&tone.icon()));
        }
    }

    #[test]
    fn capacity_colour_follows_the_thresholds() {
        for palette in [DARK, LIGHT] {
            assert_eq!(capacity_color(&palette, 4.0, 20.0, 10.0), palette.danger);
            assert_eq!(capacity_color(&palette, 10.0, 20.0, 10.0), palette.danger);
            assert_eq!(capacity_color(&palette, 15.0, 20.0, 10.0), palette.warning);
            assert_eq!(capacity_color(&palette, 20.0, 20.0, 10.0), palette.warning);
            assert_eq!(capacity_color(&palette, 45.0, 20.0, 10.0), palette.success);
        }
    }

    #[test]
    fn components_render_in_a_narrow_window() {
        let context = egui::Context::default();
        let palette = &DARK;
        let row = CapacityRow {
            root: "C:\\",
            label: "System",
            kind: "Fixed drive",
            used_fraction: 0.94,
            free_percent: 6.0,
            used: "235.0 GB",
            free: "15.0 GB",
            total: "250.0 GB",
            prominent: true,
        };
        let output = context.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480.0, 620.0))),
                ..Default::default()
            },
            |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    navigation_item(ui, &palette, Icon::Dashboard, "Dashboard", true);
                    Header::new("Dashboard")
                        .icon(Icon::Dashboard)
                        .description("Live capacity from Windows")
                        .show(ui, &palette, |ui| {
                            secondary_button(ui, &palette, "Refresh");
                        });
                    banner(ui, &palette, Tone::Danger, "C: is nearly full");
                    status_badge(ui, &palette, Tone::Warning, "Low space");
                    section_title(ui, &palette, "Drives");
                    caption(ui, &palette, "No files are scanned");
                    capacity_card(
                        ui,
                        &palette,
                        &row,
                        capacity_color(&palette, 6.0, 20.0, 10.0),
                    );
                    empty_state(ui, &palette, Icon::Folder, "No rules yet", "Add one below");
                    let mut value = String::new();
                    path_field(
                        ui,
                        &palette,
                        "Source",
                        &mut value,
                        "Pick a folder",
                        Some("Browse…"),
                    );
                    progress_line(ui, &palette, "Copying files…");
                    icon_button(ui, &palette, Icon::Refresh, "Reload the drive list");
                    match confirm_dialog(
                        ui,
                        &palette,
                        "Confirm folder move",
                        Tone::Danger,
                        &["Files are verified before the source is removed."],
                        "Confirm move",
                        "Cancel",
                    ) {
                        Confirm::Confirmed => ui.label("confirmed"),
                        Confirm::Cancelled => ui.label("cancelled"),
                        Confirm::Pending => ui.label("pending"),
                    };
                });
            },
        );
        assert!(
            output.shapes.len() > 10,
            "the components drew almost nothing"
        );
    }
}

/// Surface card used for grouped content such as a review panel or a rule row.
pub fn card<R>(
    ui: &mut egui::Ui,
    palette: &Palette,
    prominent: bool,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(
            if prominent { 1.5_f32 } else { 1.0_f32 },
            if prominent {
                palette.accent
            } else {
                palette.border
            },
        ))
        .corner_radius(tokens::radius::SMALL)
        .inner_margin(egui::Margin::same(tokens::space::MD as i8))
        .show(ui, content)
        .inner
}
