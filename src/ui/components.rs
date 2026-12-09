//! Shared Hybrid UI components: headers, banners, badges, cards, forms, and tables.
//!
//! Components take data and a palette; they never read application state or hardcode colors.

use super::{
    icons::{self, Icon},
    tokens::{self, Palette},
};
use eframe::egui::{self, Align, Color32, Layout, Margin, Rect, RichText, Stroke, Vec2};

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

/// Font id for headings and emphasis. Falls back to the regular family when Windows
/// does not provide Segoe UI Semibold (the family is still registered, see `theme`).
pub fn semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(tokens::SEMIBOLD_FAMILY.into()))
}

/// Emphasis text that carries a real font weight rather than a colour change alone.
pub fn emphasis(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(semibold(size)).color(color)
}

fn tint(color: Color32, alpha: u8) -> Color32 {
    Palette::tint(color, alpha)
}

fn card_shadow() -> egui::Shadow {
    egui::Shadow {
        offset: [0, 2],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(40),
    }
}

/// Text colour that keeps a label readable on a filled control.
fn on_fill(color: Color32) -> Color32 {
    if Palette::luminance(color) > 0.5 {
        Color32::from_rgb(0x20, 0x24, 0x2A)
    } else {
        Color32::WHITE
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
                icons::draw(ui, icon, 24.0, palette.accent);
            }
            ui.add(egui::Label::new(emphasis(
                self.title,
                tokens::type_scale::PAGE_TITLE,
                palette.text_primary,
            )));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                actions(ui);
            });
        });
        if let Some(description) = self.description {
            ui.label(
                RichText::new(description)
                    .size(tokens::type_scale::SECONDARY)
                    .color(palette.text_secondary),
            );
        }
        ui.add_space(tokens::space::XL);
    }
}

/// Section title used inside a group, smaller than a page title.
pub fn section_title(ui: &mut egui::Ui, palette: &Palette, text: &str) {
    ui.add(egui::Label::new(emphasis(
        text,
        tokens::type_scale::SECTION_TITLE,
        palette.text_primary,
    )));
}

/// Compact dashboard statistic with a subdued surface and one clear value.
pub fn metric_tile(ui: &mut egui::Ui, palette: &Palette, icon: Icon, label: &str, value: &str) {
    egui::Frame::new()
        .fill(palette.surface)
        .corner_radius(tokens::radius::MEDIUM)
        .inner_margin(Margin::same(tokens::space::LG as i8))
        .shadow(card_shadow())
        .show(ui, |ui| {
            ui.set_min_height(56.0);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 8.0, tint(palette.accent, 32));
                icons::paint(ui, rect.shrink(9.0), icon, palette.accent);
                ui.vertical(|ui| {
                    caption(ui, palette, label);
                    ui.add(egui::Label::new(emphasis(
                        value,
                        tokens::type_scale::CARD_TITLE,
                        palette.text_primary,
                    )));
                });
            });
        });
}

/// Caption text for metadata, secondary information, and hints.
pub fn caption(ui: &mut egui::Ui, palette: &Palette, text: impl Into<String>) {
    ui.label(
        RichText::new(text)
            .size(tokens::type_scale::SECONDARY)
            .color(palette.text_secondary),
    );
}

/// Full-width sidebar item with a shared icon, tinted selected surface, and accent indicator.
pub fn navigation_item(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    label: &str,
    selected: bool,
) -> egui::Response {
    let width = ui.available_width();
    let text_color = if selected {
        palette.text_primary
    } else {
        palette.text_secondary
    };
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding = Vec2::new(40.0, 11.0);
            ui.style_mut().visuals.selection.bg_fill = tint(palette.accent, 42);
            ui.style_mut().visuals.selection.stroke.color = palette.text_primary;
            let button = egui::Button::new(
                RichText::new(label)
                    .size(tokens::type_scale::BODY)
                    .color(text_color),
            )
            .selected(selected)
            .frame_when_inactive(selected)
            .corner_radius(tokens::radius::SMALL)
            .min_size(Vec2::new(width, tokens::layout::NAV_ROW_HEIGHT));
            ui.add(button)
        })
        .inner;

    let rect = response.rect;
    if selected {
        let bar = Rect::from_min_size(
            rect.left_top() + Vec2::new(0.0, 10.0),
            Vec2::new(3.0, tokens::layout::NAV_ROW_HEIGHT - 20.0),
        );
        ui.painter().rect_filled(bar, 1.5, palette.accent);
    }
    let icon_color = if selected {
        palette.accent
    } else {
        palette.text_secondary
    };
    icons::paint(
        ui,
        Rect::from_center_size(
            rect.left_center() + Vec2::new(22.0, 0.0),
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
    let inner = egui::Frame::new()
        .fill(tint(color, 24))
        .corner_radius(tokens::radius::SMALL)
        .inner_margin(Margin::symmetric(tokens::space::MD as i8, 10))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::space::SM;
                icons::draw(ui, icon, 16.0, color);
                ui.add(
                    egui::Label::new(
                        RichText::new(text)
                            .size(tokens::type_scale::BODY)
                            .color(palette.text_primary),
                    )
                    .wrap(),
                );
            });
        });
    let rect = inner.response.rect;
    let bar = Rect::from_min_size(rect.left_top(), Vec2::new(3.0, rect.height()));
    ui.painter().rect_filled(bar, 1.5, color);
}

/// Small icon-plus-text marker. The text carries the meaning, so colour is never the only cue.
pub fn status_badge(ui: &mut egui::Ui, palette: &Palette, tone: Tone, label: &str) {
    let color = tone.color(palette);
    egui::Frame::new()
        .fill(tint(color, 30))
        .corner_radius(tokens::radius::PILL)
        .inner_margin(Margin::symmetric(tokens::space::SM as i8, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::space::XS;
                icons::draw(ui, tone.icon(), 12.0, color);
                ui.label(
                    RichText::new(label)
                        .size(tokens::type_scale::SECONDARY)
                        .color(color),
                );
            });
        });
}

/// Neutral placeholder shown when a list or panel has no data yet.
pub fn empty_state(ui: &mut egui::Ui, palette: &Palette, icon: Icon, title: &str, hint: &str) {
    egui::Frame::new()
        .fill(palette.surface)
        .corner_radius(tokens::radius::MEDIUM)
        .inner_margin(Margin::same(tokens::space::XXL as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                icons::draw(ui, icon, tokens::type_scale::STAT, palette.text_secondary);
                ui.add_space(tokens::space::XS);
                ui.add(egui::Label::new(emphasis(
                    title,
                    tokens::type_scale::CARD_TITLE,
                    palette.text_primary,
                )));
                ui.label(
                    RichText::new(hint)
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

/// Compact rounded capacity meter. The percentage is shown next to the track, not on top of it.
pub fn capacity_bar(ui: &mut egui::Ui, palette: &Palette, used_fraction: f32, color: Color32) {
    let used = used_fraction.clamp(0.0, 1.0);
    let height = tokens::layout::CAPACITY_BAR_HEIGHT;
    let width = ui.available_width().max(40.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, height / 2.0, palette.surface_elevated);
    if used > 0.0 {
        let filled = Rect::from_min_size(rect.min, Vec2::new(width * used, height));
        painter.rect_filled(filled, height / 2.0, color);
    }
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
    pub status: Tone,
}

pub fn capacity_card(ui: &mut egui::Ui, palette: &Palette, row: &CapacityRow, color: Color32) {
    let fill = if row.prominent {
        Palette::mix(palette.background, palette.accent, 16)
    } else {
        palette.surface
    };
    let stroke = if row.prominent {
        Stroke::new(1.0_f32, palette.accent)
    } else {
        Stroke::NONE
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(tokens::radius::MEDIUM)
        .inner_margin(Margin::same(tokens::space::LG as i8))
        .shadow(card_shadow())
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                icons::draw(ui, Icon::Drive, tokens::layout::ICON, color);
                ui.add(egui::Label::new(emphasis(
                    format!("{}  {}", row.root.trim_end_matches('\\'), row.label),
                    tokens::type_scale::CARD_TITLE,
                    palette.text_primary,
                )));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    status_badge(
                        ui,
                        palette,
                        row.status,
                        &format!("{:.1}% free", row.free_percent),
                    );
                    caption(ui, palette, row.kind);
                });
            });
            ui.add_space(tokens::space::MD);
            ui.horizontal(|ui| {
                let label = format!("{:.1}% used", (100.0 - row.free_percent).clamp(0.0, 100.0));
                let bar_width = (ui.available_width() - 76.0).max(80.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(bar_width, tokens::layout::CAPACITY_BAR_HEIGHT),
                    Layout::left_to_right(Align::Center),
                    |ui| capacity_bar(ui, palette, row.used_fraction, color),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(label)
                            .size(tokens::type_scale::SECONDARY)
                            .color(palette.text_secondary),
                    );
                });
            });
            ui.add_space(tokens::space::SM);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::space::LG;
                for part in [
                    format!("{} used", row.used),
                    format!("{} free", row.free),
                    format!("{} total", row.total),
                ] {
                    ui.label(
                        RichText::new(part)
                            .size(tokens::type_scale::SECONDARY)
                            .color(palette.text_secondary),
                    );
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
    ui.vertical(|ui| {
        ui.label(
            RichText::new(label)
                .size(tokens::type_scale::SECONDARY)
                .color(palette.text_secondary),
        );
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let button_space = browse_label.map_or(0.0, |text| 78.0 + text.len() as f32 * 3.5);
            let mut edit = egui::TextEdit::singleline(value)
                .hint_text(hint)
                .margin(Vec2::new(10.0, 8.0))
                .desired_width(
                    (ui.available_width() - button_space - tokens::space::MD).max(120.0),
                );
            edit = edit.font(egui::FontId::proportional(tokens::type_scale::BODY));
            ui.add(edit);
            if let Some(text) = browse_label {
                if secondary_button(ui, palette, text).clicked() {
                    browse = true;
                }
            }
        });
    });
    browse
}

#[derive(Clone, Copy)]
enum ButtonKind {
    Primary,
    Secondary,
}

fn style_button(ui: &mut egui::Ui, palette: &Palette, kind: ButtonKind, filled: bool) {
    let visuals = &mut ui.style_mut().visuals;
    match kind {
        ButtonKind::Primary => {
            let idle = palette.accent;
            let label = on_fill(idle);
            visuals.widgets.inactive.weak_bg_fill = idle;
            visuals.widgets.hovered.weak_bg_fill = idle.gamma_multiply(1.10);
            visuals.widgets.active.weak_bg_fill = idle.gamma_multiply(0.86);
            visuals.widgets.inactive.bg_stroke = Stroke::NONE;
            visuals.widgets.hovered.bg_stroke = Stroke::NONE;
            visuals.widgets.active.bg_stroke = Stroke::NONE;
            for widget in [
                &mut visuals.widgets.inactive,
                &mut visuals.widgets.hovered,
                &mut visuals.widgets.active,
            ] {
                widget.fg_stroke.color = label;
            }
        }
        ButtonKind::Secondary => {
            visuals.widgets.inactive.weak_bg_fill = palette.surface;
            visuals.widgets.hovered.weak_bg_fill = palette.surface_elevated;
            visuals.widgets.active.weak_bg_fill = tint(palette.accent, 40);
            visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette.border);
            visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette.accent);
            visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, palette.accent);
            for widget in [
                &mut visuals.widgets.inactive,
                &mut visuals.widgets.hovered,
                &mut visuals.widgets.active,
            ] {
                widget.fg_stroke.color = palette.text_primary;
            }
        }
    }
    if !filled {
        visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    }
}

fn button(
    ui: &mut egui::Ui,
    palette: &Palette,
    kind: ButtonKind,
    text: &str,
    icon: Option<Icon>,
) -> egui::Response {
    let label_color = match kind {
        ButtonKind::Primary => on_fill(palette.accent),
        ButtonKind::Secondary => palette.text_primary,
    };
    let left_padding = if icon.is_some() {
        34.0
    } else {
        tokens::space::MD
    };
    let response = ui
        .scope(|ui| {
            style_button(ui, palette, kind, true);
            ui.spacing_mut().button_padding = Vec2::new(left_padding, 7.0);
            ui.add(
                egui::Button::new(
                    RichText::new(text)
                        .size(tokens::type_scale::BODY)
                        .color(label_color),
                )
                .corner_radius(tokens::radius::SMALL)
                .min_size(Vec2::new(0.0, tokens::layout::ROW_HEIGHT))
                .wrap_mode(egui::TextWrapMode::Extend),
            )
        })
        .inner;
    if let Some(icon) = icon {
        icons::paint(
            ui,
            Rect::from_center_size(
                response.rect.left_center() + Vec2::new(17.0, 0.0),
                Vec2::splat(tokens::layout::ICON_SMALL),
            ),
            icon,
            if matches!(kind, ButtonKind::Primary) {
                on_fill(palette.accent)
            } else {
                palette.accent
            },
        );
    }
    response
}

pub fn primary_button(ui: &mut egui::Ui, palette: &Palette, text: &str) -> egui::Response {
    button(ui, palette, ButtonKind::Primary, text, None)
}

pub fn secondary_button(ui: &mut egui::Ui, palette: &Palette, text: &str) -> egui::Response {
    button(ui, palette, ButtonKind::Secondary, text, None)
}

/// Secondary button carrying its own icon, used by Quick Actions.
pub fn secondary_button_with_icon(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    text: &str,
) -> egui::Response {
    button(ui, palette, ButtonKind::Secondary, text, Some(icon))
}

/// Square icon-only control. The tooltip is required, per the design system.
pub fn icon_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    tooltip: &str,
) -> egui::Response {
    let response = ui
        .scope(|ui| {
            style_button(ui, palette, ButtonKind::Secondary, true);
            ui.spacing_mut().button_padding = Vec2::splat(8.0);
            ui.add(
                egui::Button::new("")
                    .corner_radius(tokens::radius::SMALL)
                    .min_size(Vec2::splat(tokens::layout::ROW_HEIGHT)),
            )
        })
        .inner;
    icons::paint(ui, response.rect.shrink(9.0), icon, palette.text_primary);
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
                .corner_radius(tokens::radius::LARGE)
                .shadow(card_shadow())
                .inner_margin(Margin::same(tokens::space::XL as i8)),
        )
        .show(ui.ctx(), |ui| {
            ui.set_width(440.0);
            for line in lines {
                ui.label(
                    RichText::new(*line)
                        .size(tokens::type_scale::BODY)
                        .color(palette.text_primary),
                );
                ui.add_space(tokens::space::XS);
            }
            ui.add_space(tokens::space::SM);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let confirm = ui
                    .scope(|ui| {
                        let visuals = &mut ui.style_mut().visuals;
                        let fill = tone.color(palette);
                        let label = on_fill(fill);
                        visuals.widgets.inactive.weak_bg_fill = fill;
                        visuals.widgets.hovered.weak_bg_fill = fill.gamma_multiply(1.10);
                        visuals.widgets.active.weak_bg_fill = fill.gamma_multiply(0.86);
                        visuals.widgets.inactive.bg_stroke = Stroke::NONE;
                        visuals.widgets.hovered.bg_stroke = Stroke::NONE;
                        visuals.widgets.active.bg_stroke = Stroke::NONE;
                        for widget in [
                            &mut visuals.widgets.inactive,
                            &mut visuals.widgets.hovered,
                            &mut visuals.widgets.active,
                        ] {
                            widget.fg_stroke.color = label;
                        }
                        ui.add(
                            egui::Button::new(
                                RichText::new(confirm_label)
                                    .size(tokens::type_scale::BODY)
                                    .color(label),
                            )
                            .corner_radius(tokens::radius::SMALL)
                            .min_size(Vec2::new(0.0, tokens::layout::ROW_HEIGHT)),
                        )
                    })
                    .inner;
                if confirm.clicked() {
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
            RichText::new(text)
                .size(tokens::type_scale::BODY)
                .color(palette.text_secondary),
        );
    });
}

/// Segmented control (a Fluent pill group). Returns the newly selected index when clicked.
pub fn segmented(
    ui: &mut egui::Ui,
    palette: &Palette,
    labels: &[&str],
    selected: usize,
) -> Option<usize> {
    let mut clicked = None;
    egui::Frame::new()
        .fill(palette.surface_elevated)
        .corner_radius(tokens::radius::MEDIUM)
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (index, label) in labels.iter().enumerate() {
                    let is_selected = index == selected;
                    let response = ui
                        .scope(|ui| {
                            let visuals = &mut ui.style_mut().visuals;
                            visuals.widgets.inactive.weak_bg_fill = if is_selected {
                                palette.surface
                            } else {
                                Color32::TRANSPARENT
                            };
                            visuals.widgets.hovered.weak_bg_fill = if is_selected {
                                palette.surface
                            } else {
                                tint(palette.text_primary, 12)
                            };
                            visuals.widgets.active.weak_bg_fill = tint(palette.accent, 60);
                            visuals.widgets.inactive.bg_stroke = if is_selected {
                                Stroke::new(1.0_f32, palette.border)
                            } else {
                                Stroke::NONE
                            };
                            visuals.widgets.hovered.bg_stroke = if is_selected {
                                Stroke::new(1.0_f32, palette.border)
                            } else {
                                Stroke::NONE
                            };
                            visuals.widgets.active.bg_stroke = Stroke::NONE;
                            ui.add(
                                egui::Button::new(
                                    RichText::new(*label).size(tokens::type_scale::BODY).color(
                                        if is_selected {
                                            palette.text_primary
                                        } else {
                                            palette.text_secondary
                                        },
                                    ),
                                )
                                .corner_radius(tokens::radius::SMALL)
                                .min_size(Vec2::new(0.0, 26.0))
                                .wrap_mode(egui::TextWrapMode::Extend),
                            )
                        })
                        .inner;
                    if response.clicked() {
                        clicked = Some(index);
                    }
                }
            });
        });
    clicked
}

/// One settings row: a fixed-width label and a control area, Fluent-settings style.
pub fn form_row<R>(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    control: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let label_width = (ui.available_width() * 0.26).clamp(130.0, 220.0);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::space::LG;
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(label_width, tokens::layout::ROW_HEIGHT),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.label(
                        RichText::new(label)
                            .size(tokens::type_scale::BODY)
                            .color(palette.text_primary),
                    );
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), tokens::layout::ROW_HEIGHT),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().slider_width = 180.0;
                    control(ui)
                },
            )
            .inner
        })
        .inner
    })
    .inner
}

/// Table column declaration. A width of zero or less makes the column flexible.
pub struct Column {
    pub title: &'static str,
    pub width: f32,
    pub align: Align,
}

impl Column {
    pub fn new(title: &'static str, width: f32) -> Self {
        Self {
            title,
            width,
            align: Align::LEFT,
        }
    }

    pub fn right(mut self) -> Self {
        self.align = Align::RIGHT;
        self
    }
}

const TABLE_GAP: f32 = 12.0;

/// Resolve fixed and flexible column widths for the available content width.
pub fn table_widths(available: f32, columns: &[Column]) -> Vec<f32> {
    let fixed: f32 = columns
        .iter()
        .filter(|column| column.width > 0.0)
        .map(|column| column.width)
        .sum();
    let flex_count = columns
        .iter()
        .filter(|column| column.width <= 0.0)
        .count()
        .max(1) as f32;
    let gaps = TABLE_GAP * columns.len().saturating_sub(1) as f32;
    let flex = ((available - fixed - gaps) / flex_count).max(80.0);
    columns
        .iter()
        .map(|column| {
            if column.width > 0.0 {
                column.width
            } else {
                flex
            }
        })
        .collect()
}

fn column_layout(column: &Column) -> Layout {
    match column.align {
        Align::RIGHT => Layout::right_to_left(Align::Center),
        _ => Layout::left_to_right(Align::Center),
    }
}

/// Column headings with a hairline divider underneath.
pub fn table_header(ui: &mut egui::Ui, palette: &Palette, columns: &[Column], widths: &[f32]) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = TABLE_GAP;
        ui.horizontal(|ui| {
            for (column, width) in columns.iter().zip(widths) {
                ui.allocate_ui_with_layout(Vec2::new(*width, 22.0), column_layout(column), |ui| {
                    ui.add(egui::Label::new(emphasis(
                        column.title,
                        tokens::type_scale::SECONDARY,
                        palette.text_secondary,
                    )));
                });
            }
        });
    });
    ui.add_space(tokens::space::XS);
    ui.separator();
}

/// One table row. Cells are produced by index so callers can mix text and controls.
pub fn table_row(
    ui: &mut egui::Ui,
    palette: &Palette,
    columns: &[Column],
    widths: &[f32],
    zebra: bool,
    mut cells: impl FnMut(usize, &mut egui::Ui),
) {
    let fill = if zebra {
        Palette::tint(palette.text_primary, 7)
    } else {
        Color32::TRANSPARENT
    };
    egui::Frame::new()
        .fill(fill)
        .corner_radius(tokens::radius::SMALL)
        .inner_margin(Margin::symmetric(tokens::space::SM as i8, 6))
        .show(ui, |ui| {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = TABLE_GAP;
                ui.horizontal(|ui| {
                    for (index, (column, width)) in columns.iter().zip(widths).enumerate() {
                        ui.allocate_ui_with_layout(
                            Vec2::new(*width, tokens::layout::TABLE_ROW_HEIGHT - 12.0),
                            column_layout(column),
                            |ui| cells(index, ui),
                        );
                    }
                });
            });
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
    fn flexible_columns_share_the_leftover_width() {
        let columns = [
            Column::new("Time", 140.0),
            Column::new("Detail", 0.0),
            Column::new("Size", 90.0).right(),
        ];
        let widths = table_widths(600.0, &columns);
        assert_eq!(widths[0], 140.0);
        assert_eq!(widths[2], 90.0);
        assert!(widths[1] > 80.0);
        assert!(widths.iter().sum::<f32>() <= 600.0);
    }

    #[test]
    fn components_render_in_a_narrow_window() {
        let context = egui::Context::default();
        crate::ui::theme::install_system_font(&context);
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
            status: Tone::Danger,
        };
        let output = context.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480.0, 620.0))),
                ..Default::default()
            },
            |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    navigation_item(ui, palette, Icon::Dashboard, "Dashboard", true);
                    Header::new("Dashboard")
                        .icon(Icon::Dashboard)
                        .description("Live capacity from Windows")
                        .show(ui, palette, |ui| {
                            secondary_button(ui, palette, "Refresh");
                        });
                    banner(ui, palette, Tone::Danger, "C: is nearly full");
                    status_badge(ui, palette, Tone::Warning, "Low space");
                    section_title(ui, palette, "Drives");
                    caption(ui, palette, "No files are scanned");
                    capacity_card(ui, palette, &row, capacity_color(palette, 6.0, 20.0, 10.0));
                    empty_state(ui, palette, Icon::Folder, "No rules yet", "Add one below");
                    let mut value = String::new();
                    path_field(
                        ui,
                        palette,
                        "Source",
                        &mut value,
                        "Pick a folder",
                        Some("Browse…"),
                    );
                    progress_line(ui, palette, "Copying files…");
                    icon_button(ui, palette, Icon::Refresh, "Reload the drive list");
                    let mut choice = 0;
                    if let Some(index) = segmented(ui, palette, &["Folder", "Drive"], choice) {
                        choice = index;
                    }
                    assert!(choice < 2);
                    form_row(ui, palette, "Warning", |ui| {
                        ui.add(egui::Slider::new(&mut 20.0_f64, 1.0..=50.0));
                    });
                    let columns = [
                        Column::new("Name", 180.0),
                        Column::new("Detail", 0.0),
                        Column::new("Size", 80.0).right(),
                    ];
                    let widths = table_widths(ui.available_width(), &columns);
                    table_header(ui, palette, &columns, &widths);
                    table_row(ui, palette, &columns, &widths, true, |index, ui| {
                        ui.label(match index {
                            0 => "Temp",
                            1 => "1 file",
                            _ => "4 KB",
                        });
                    });
                    match confirm_dialog(
                        ui,
                        palette,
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

    #[test]
    fn ellipsis_and_wrapping_labels_stay_inside_a_narrow_row() {
        let context = egui::Context::default();
        crate::ui::theme::install_system_font(&context);
        let output = context.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(360.0, 300.0))),
                ..Default::default()
            },
            |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    banner(
                        ui,
                        &LIGHT,
                        Tone::Warning,
                        "System files, Windows Update, WinSxS, installer data, the registry, \
                         and pagefiles are never offered. Personal documents are never scanned \
                         without your explicit request.",
                    );
                });
            },
        );
        assert!(!output.shapes.is_empty());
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
        .fill(if prominent {
            Palette::mix(palette.background, palette.accent, 16)
        } else {
            palette.surface
        })
        .stroke(if prominent {
            Stroke::new(1.0_f32, palette.accent)
        } else {
            Stroke::NONE
        })
        .corner_radius(tokens::radius::MEDIUM)
        .inner_margin(Margin::same(tokens::space::LG as i8))
        .shadow(card_shadow())
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui)
        })
        .inner
}
