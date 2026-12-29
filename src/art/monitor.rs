//! Drawings of monitors and of what their settings do.

use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

use super::{drawn_icon, from_box, lerp_colour};

/// The shape of a monitor as an icon for lists, in the colour of their text.
pub fn icon(ctx: &egui::Context, ink: Color32) -> tidy_ui::Icon {
    drawn_icon(ctx, "monitor-icon", ink, |x, y| {
        let screen = from_box(x - 8.0, y - 6.7, 4.6, 2.6, 1.6).abs() - 0.7;
        let neck = from_box(x - 8.0, y - 12.2, 0.0, 0.9, 0.7);
        let foot = from_box(x - 8.0, y - 13.6, 2.6, 0.0, 0.7);
        screen.min(neck).min(foot)
    })
}

/// A monitor from the front, with something calm on its screen.
pub fn front(p: &Painter, area: Rect) {
    let body = Color32::from_rgb(34, 36, 41);
    let width = area.width().min(area.height() * 1.42);
    let height = width / 1.42;
    let at = Rect::from_center_size(area.center(), vec2(width, height));
    let case = Rect::from_min_size(at.min, vec2(width, width * 0.585));
    let corner = |part: f32| CornerRadius::same((width * part).clamp(1.0, 60.0) as u8);

    // the foot and the neck are behind the screen
    let foot = Rect::from_center_size(pos2(at.center().x, at.bottom() - height * 0.025), vec2(width * 0.34, height * 0.05));
    p.add(shadow(width).as_shape(foot, corner(0.012)));
    p.rect_filled(foot, corner(0.012), lerp_colour(body, Color32::WHITE, 0.1));
    let neck = Rect::from_min_max(pos2(at.center().x - width * 0.05, case.bottom() - 2.0), pos2(at.center().x + width * 0.05, foot.top() + 1.0));
    p.rect_filled(neck, 0.0, lerp_colour(body, Color32::BLACK, 0.2));

    p.add(shadow(width).as_shape(case, corner(0.018)));
    p.rect_filled(case, corner(0.018), body);
    p.rect_stroke(case, corner(0.018), Stroke::new(1.0, lerp_colour(body, Color32::WHITE, 0.14)), StrokeKind::Inside);
    let edge = (width * 0.014).max(1.5);
    let screen = Rect::from_min_max(case.min + vec2(edge, edge), case.max - vec2(edge, edge * 2.2));
    dusk(p, screen);
}

fn shadow(width: f32) -> egui::epaint::Shadow {
    egui::epaint::Shadow { offset: [0, (width * 0.015).min(12.0) as i8], blur: (width * 0.06).min(40.0) as u8, spread: 0, color: Color32::from_black_alpha(110) }
}

/// An evening sky over two hills.
fn dusk(p: &Painter, area: Rect) {
    let sky = [(0.0, Color32::from_rgb(22, 34, 74)), (0.55, Color32::from_rgb(88, 84, 146)), (1.0, Color32::from_rgb(232, 150, 126))];
    let mut m = Mesh::default();
    for (n, (y, colour)) in sky.iter().enumerate() {
        let y = egui::lerp(area.y_range(), *y);
        m.colored_vertex(pos2(area.left(), y), *colour);
        m.colored_vertex(pos2(area.right(), y), *colour);
        if n > 0 {
            let i = (2 * n) as u32;
            m.add_triangle(i - 2, i - 1, i);
            m.add_triangle(i - 1, i, i + 1);
        }
    }
    p.add(Shape::mesh(m));
    let sun = pos2(egui::lerp(area.x_range(), 0.68), egui::lerp(area.y_range(), 0.6));
    p.circle_filled(sun, area.height() * 0.085, Color32::from_rgb(255, 222, 184));
    hill(p, area, |x| 0.72 - 0.1 * ((x * 5.0 + 0.4).sin()), Color32::from_rgb(58, 56, 104));
    hill(p, area, |x| 0.84 - 0.07 * ((x * 6.0 + 2.6).sin()), Color32::from_rgb(28, 30, 62));
}

/// Fills `area` from a line downwards. The line gives a height from 0 at the top to 1 for each place across.
fn hill(p: &Painter, area: Rect, line: impl Fn(f32) -> f32, colour: Color32) {
    const STEPS: u32 = 40;
    let mut m = Mesh::default();
    for i in 0..=STEPS {
        let x = i as f32 / STEPS as f32;
        let at = |y: f32| Pos2::new(egui::lerp(area.x_range(), x), egui::lerp(area.y_range(), y));
        m.colored_vertex(at(line(x).clamp(0.0, 1.0)), colour);
        m.colored_vertex(at(1.0), colour);
        if i > 0 {
            let n = 2 * i;
            m.add_triangle(n - 2, n - 1, n);
            m.add_triangle(n - 1, n, n + 1);
        }
    }
    p.add(Shape::mesh(m));
}
