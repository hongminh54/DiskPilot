//! Line icons drawn from primitives, so the app needs no icon font or image assets.
//!
//! Every glyph is authored in a 24x24 box with one stroke weight, which keeps the family
//! visually consistent the way the design system requires.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, StrokeKind, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Dashboard,
    Analyzer,
    Move,
    Cleanup,
    Automation,
    Log,
    Settings,
    Drive,
    Folder,
    Junction,
    Warning,
    Danger,
    Success,
    Info,
    Refresh,
    Search,
}

/// Every glyph the interface can request, used by the design-system checks.
#[cfg(test)]
pub const ALL: [Icon; 16] = [
    Icon::Dashboard,
    Icon::Analyzer,
    Icon::Move,
    Icon::Cleanup,
    Icon::Automation,
    Icon::Log,
    Icon::Settings,
    Icon::Drive,
    Icon::Folder,
    Icon::Junction,
    Icon::Warning,
    Icon::Danger,
    Icon::Success,
    Icon::Info,
    Icon::Refresh,
    Icon::Search,
];

/// Reserves a square for the glyph and paints it there.
pub fn draw(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint(ui, rect, icon, color);
    response
}

/// Paints a glyph into an existing area without affecting layout.
pub fn paint(ui: &mut egui::Ui, rect: Rect, icon: Icon, color: Color32) {
    let canvas = Canvas {
        rect,
        stroke: Stroke::new(stroke_width(rect.width()), color),
        painter: ui.painter_at(rect),
    };
    match icon {
        Icon::Dashboard => {
            canvas.rounded(3.0, 3.0, 7.0, 7.0, 2.0);
            canvas.rounded(14.0, 3.0, 7.0, 7.0, 2.0);
            canvas.rounded(3.0, 14.0, 7.0, 7.0, 2.0);
            canvas.rounded(14.0, 14.0, 7.0, 7.0, 2.0);
        }
        Icon::Analyzer => {
            canvas.line(&[(4.0, 20.0), (20.0, 20.0)]);
            canvas.line(&[(7.0, 20.0), (7.0, 13.0)]);
            canvas.line(&[(12.0, 20.0), (12.0, 7.0)]);
            canvas.line(&[(17.0, 20.0), (17.0, 11.0)]);
        }
        Icon::Move => {
            canvas.line(&[(4.0, 12.0), (17.0, 12.0)]);
            canvas.line(&[(13.5, 8.0), (17.5, 12.0), (13.5, 16.0)]);
            canvas.line(&[(20.0, 5.0), (20.0, 19.0)]);
        }
        Icon::Cleanup => {
            canvas.line(&[(4.0, 7.0), (20.0, 7.0)]);
            canvas.line(&[(9.0, 7.0), (9.0, 4.5), (15.0, 4.5), (15.0, 7.0)]);
            canvas.line(&[(6.5, 7.0), (7.5, 20.0), (16.5, 20.0), (17.5, 7.0)]);
            canvas.line(&[(10.5, 11.0), (10.5, 17.0)]);
            canvas.line(&[(13.5, 11.0), (13.5, 17.0)]);
        }
        Icon::Automation => {
            canvas.circle(6.0, 6.0, 2.4);
            canvas.circle(18.0, 12.0, 2.4);
            canvas.circle(6.0, 18.0, 2.4);
            canvas.line(&[(8.2, 7.2), (15.8, 10.8)]);
            canvas.line(&[(8.2, 16.8), (15.8, 13.2)]);
        }
        Icon::Log => {
            for y in [6.0, 12.0, 18.0] {
                canvas.dot(4.5, y);
                canvas.line(&[(8.5, y), (20.0, y)]);
            }
        }
        Icon::Settings => {
            // A gear reads as "settings" at every size; stacked slider rows collapsed
            // into a solid blob once the stroke was thicker than the gaps between rows.
            canvas.circle(12.0, 12.0, 7.0);
            canvas.circle(12.0, 12.0, 2.9);
            canvas.teeth(12.0, 12.0, 8, 7.0, 9.6);
        }
        Icon::Drive => {
            canvas.rounded(3.0, 7.0, 18.0, 10.0, 2.0);
            canvas.circle(16.5, 12.0, 1.7);
            canvas.line(&[(6.5, 12.0), (11.5, 12.0)]);
        }
        Icon::Folder => canvas.line(&[
            (3.0, 19.0),
            (3.0, 6.0),
            (9.5, 6.0),
            (11.5, 8.5),
            (21.0, 8.5),
            (21.0, 19.0),
            (3.0, 19.0),
        ]),
        Icon::Junction => {
            canvas.rounded(2.5, 9.0, 11.0, 6.0, 3.0);
            canvas.rounded(10.5, 9.0, 11.0, 6.0, 3.0);
        }
        Icon::Warning => {
            canvas.line(&[(12.0, 4.0), (21.0, 19.5), (3.0, 19.5), (12.0, 4.0)]);
            canvas.line(&[(12.0, 10.0), (12.0, 14.5)]);
            canvas.dot(12.0, 17.2);
        }
        Icon::Danger => {
            canvas.line(&[(6.5, 6.5), (17.5, 17.5)]);
            canvas.line(&[(17.5, 6.5), (6.5, 17.5)]);
        }
        Icon::Success => canvas.line(&[(4.5, 13.0), (9.5, 18.0), (19.5, 6.5)]),
        Icon::Info => {
            canvas.circle(12.0, 12.0, 8.0);
            canvas.dot(12.0, 8.2);
            canvas.line(&[(12.0, 11.5), (12.0, 16.5)]);
        }
        Icon::Refresh => {
            canvas.circle(12.0, 13.0, 7.0);
            canvas.line(&[(12.0, 2.0), (12.0, 6.0), (16.0, 6.0)]);
        }
        Icon::Search => {
            canvas.circle(10.5, 10.5, 6.0);
            canvas.line(&[(15.0, 15.0), (20.0, 20.0)]);
        }
    }
}

/// Stroke width that stays legible from 14 pt to 28 pt glyph sizes.
pub fn stroke_width(size: f32) -> f32 {
    (size / 24.0 * 2.0).clamp(1.3, 2.2)
}

struct Canvas {
    rect: Rect,
    stroke: Stroke,
    painter: egui::Painter,
}

impl Canvas {
    fn point(&self, x: f32, y: f32) -> Pos2 {
        let scale = self.rect.width() / 24.0;
        self.rect.min + Vec2::new(x * scale, y * scale)
    }

    fn line(&self, points: &[(f32, f32)]) {
        let mapped: Vec<Pos2> = points.iter().map(|&(x, y)| self.point(x, y)).collect();
        self.painter.add(egui::Shape::line(mapped, self.stroke));
    }

    fn rounded(&self, x: f32, y: f32, width: f32, height: f32, radius: f32) {
        let scale = self.rect.width() / 24.0;
        let min = self.point(x, y);
        let max = min + Vec2::new(width * scale, height * scale);
        self.painter.rect_stroke(
            Rect::from_min_max(min, max),
            radius * scale,
            self.stroke,
            StrokeKind::Middle,
        );
    }

    fn circle(&self, x: f32, y: f32, radius: f32) {
        let scale = self.rect.width() / 24.0;
        self.painter
            .circle_stroke(self.point(x, y), radius * scale, self.stroke);
    }

    /// Evenly spaced radial spokes between two radii, used for gear teeth.
    fn teeth(&self, x: f32, y: f32, count: usize, inner: f32, outer: f32) {
        for index in 0..count {
            let step = index as f32 / count as f32;
            let (offset_sin, offset_cos) =
                (step * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2).sin_cos();
            self.line(&[
                (x + offset_cos * inner, y + offset_sin * inner),
                (x + offset_cos * outer, y + offset_sin * outer),
            ]);
        }
    }

    fn dot(&self, x: f32, y: f32) {
        let scale = self.rect.width() / 24.0;
        self.painter.circle_filled(
            self.point(x, y),
            (self.stroke.width * 1.1).max(scale * 1.2),
            self.stroke.color,
        );
    }
}

/// Square window icon generated at start-up: an accent tile with a drive glyph.
/// Window managers need raw RGBA, so it is rasterised here instead of shipping a PNG.
pub fn app_icon() -> egui::IconData {
    const SIZE: u32 = 64;
    const SAMPLES: u32 = 4;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut background = 0u32;
            let mut glyph = 0u32;
            for sample_y in 0..SAMPLES {
                for sample_x in 0..SAMPLES {
                    let px = x as f32 + (sample_x as f32 + 0.5) / SAMPLES as f32;
                    let py = y as f32 + (sample_y as f32 + 0.5) / SAMPLES as f32;
                    if !in_round_rect(px, py, 2.0, 2.0, 62.0, 62.0, 14.0) {
                        continue;
                    }
                    background += 1;
                    let body = in_round_rect(px, py, 12.0, 24.0, 52.0, 40.0, 6.0);
                    let slot = in_round_rect(px, py, 18.0, 29.5, 38.0, 34.5, 2.5);
                    let lamp = (px - 45.5).powi(2) + (py - 32.0).powi(2) <= 2.6_f32.powi(2);
                    if body && !slot && !lamp {
                        glyph += 1;
                    }
                }
            }
            let total = (SAMPLES * SAMPLES) as f32;
            let alpha = background as f32 / total;
            let mix = if background > 0 {
                glyph as f32 / background as f32
            } else {
                0.0
            };
            let t = y as f32 / (SIZE - 1) as f32;
            let base = [
                lerp_channel(0x2B as f32, 0x0F as f32, t),
                lerp_channel(0x88 as f32, 0x4C as f32, t),
                lerp_channel(0xE0 as f32, 0x8A as f32, t),
            ];
            let index = ((y * SIZE + x) * 4) as usize;
            rgba[index] = lerp_channel(base[0], 255.0, mix).round() as u8;
            rgba[index + 1] = lerp_channel(base[1], 255.0, mix).round() as u8;
            rgba[index + 2] = lerp_channel(base[2], 255.0, mix).round() as u8;
            rgba[index + 3] = (alpha * 255.0).round() as u8;
        }
    }
    egui::IconData {
        rgba,
        width: SIZE,
        height: SIZE,
    }
}

fn lerp_channel(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t.clamp(0.0, 1.0)
}

/// Coverage test for a rounded rectangle; also used for the generated icon's glyph.
fn in_round_rect(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) -> bool {
    let nearest_x = x.clamp(x0 + radius, x1 - radius);
    let nearest_y = y.clamp(y0 + radius, y1 - radius);
    (x - nearest_x).powi(2) + (y - nearest_y).powi(2) <= radius * radius
}

#[cfg(test)]
mod tests {
    use super::*;

    use super::ALL;

    fn raw_input(width: f32, height: f32) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height))),
            ..Default::default()
        }
    }

    const TINT: Color32 = Color32::from_rgb(7, 128, 240);

    /// Shapes a glyph actually drew, ignoring panel backgrounds and frames.
    fn render(icon: Icon, size: f32) -> Vec<egui::Shape> {
        let context = egui::Context::default();
        let output = context.run(raw_input(300.0, 200.0), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                draw(ui, icon, size, TINT);
            });
        });
        flatten(&output.shapes)
            .into_iter()
            .filter(|shape| painted_in(shape, TINT))
            .collect()
    }

    fn painted_in(shape: &egui::Shape, tint: Color32) -> bool {
        match shape {
            egui::Shape::Path(path) => {
                matches!(path.stroke.color, egui::epaint::ColorMode::Solid(color) if color == tint)
            }
            egui::Shape::Rect(rect) => rect.stroke.color == tint || rect.fill == tint,
            egui::Shape::Circle(circle) => circle.stroke.color == tint || circle.fill == tint,
            _ => false,
        }
    }

    fn flatten(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::Shape> {
        shapes
            .iter()
            .flat_map(|clipped| match &clipped.shape {
                egui::Shape::Vec(group) => group.to_vec(),
                other => vec![other.clone()],
            })
            .collect()
    }

    #[test]
    fn every_icon_fits_its_box_and_stays_big_enough_to_read() {
        for icon in ALL {
            for size in [14.0f32, 18.0, 24.0] {
                let shapes = render(icon, size);
                assert!(!shapes.is_empty(), "{icon:?} at {size} drew nothing");
                let drawn = shapes
                    .iter()
                    .map(|shape| shape.visual_bounding_rect())
                    .fold(Rect::NOTHING, |acc, rect| acc.union(rect));
                let allowance = stroke_width(size) + 1.0;
                assert!(
                    drawn.width() <= size + allowance && drawn.height() <= size + allowance,
                    "{icon:?} at {size} overflowed its box: {drawn:?}"
                );
                assert!(
                    drawn.width() >= size * 0.45 && drawn.height() >= size * 0.2,
                    "{icon:?} at {size} is too small to recognise: {drawn:?}"
                );
                assert!(
                    drawn.area() >= size * size * 0.12,
                    "{icon:?} at {size} covers almost nothing: {drawn:?}"
                );
            }
        }
    }

    #[test]
    fn the_caller_color_reaches_every_stroke() {
        let shapes = render(Icon::Drive, 24.0);
        assert_eq!(
            shapes.len(),
            3,
            "the drive glyph is built from three tinted strokes"
        );
        assert!(
            render(Icon::Warning, 24.0)
                .iter()
                .all(|shape| painted_in(shape, TINT))
        );
    }

    #[test]
    fn the_settings_glyph_is_a_gear_rather_than_stacked_sliders() {
        let shapes = render(Icon::Settings, 24.0);
        assert_eq!(
            shapes.len(),
            10,
            "the gear is two rings plus eight teeth, not three slider rows"
        );
    }

    #[test]
    fn stroke_weight_stays_in_a_legible_range() {
        assert_eq!(stroke_width(8.0), 1.3, "tiny glyphs keep a visible line");
        assert_eq!(stroke_width(24.0), 2.0);
        assert_eq!(stroke_width(60.0), 2.2, "large glyphs do not turn bold");
        assert!(stroke_width(14.0) < stroke_width(24.0));
    }

    #[test]
    fn app_icon_is_an_opaque_square_with_transparent_corners() {
        let icon = app_icon();
        assert_eq!(icon.width, 64);
        assert_eq!(icon.height, 64);
        assert_eq!(icon.rgba.len(), 64 * 64 * 4);
        assert_eq!(icon.rgba[3], 0, "the rounded corner stays transparent");
        let center = ((32 * 64 + 32) * 4) as usize;
        assert_eq!(icon.rgba[center + 3], 255, "the tile body is opaque");
    }
}
