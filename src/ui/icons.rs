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
            canvas.circle(12.0, 12.0, 8.0);
            canvas.line(&[(12.0, 8.0), (12.0, 12.0), (15.5, 14.0)]);
        }
        Icon::Log => {
            for y in [6.0, 12.0, 18.0] {
                canvas.dot(4.5, y);
                canvas.line(&[(8.5, y), (20.0, y)]);
            }
        }
        Icon::Settings => {
            canvas.line(&[(4.0, 7.0), (20.0, 7.0)]);
            canvas.circle(10.0, 7.0, 2.2);
            canvas.line(&[(4.0, 12.0), (20.0, 12.0)]);
            canvas.circle(16.0, 12.0, 2.2);
            canvas.line(&[(4.0, 17.0), (20.0, 17.0)]);
            canvas.circle(8.0, 17.0, 2.2);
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
    (size / 24.0 * 1.7).clamp(1.0, 2.0)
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

    fn dot(&self, x: f32, y: f32) {
        let scale = self.rect.width() / 24.0;
        self.painter.circle_filled(
            self.point(x, y),
            (self.stroke.width * 1.1).max(scale * 1.2),
            self.stroke.color,
        );
    }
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
    fn stroke_weight_stays_in_a_legible_range() {
        assert_eq!(stroke_width(8.0), 1.0, "tiny glyphs keep a visible line");
        assert_eq!(stroke_width(24.0), 1.7);
        assert_eq!(stroke_width(60.0), 2.0, "large glyphs do not turn bold");
        assert!(stroke_width(14.0) < stroke_width(24.0));
    }
}
