//! Drawings of monitors and of what their settings do.

use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};
use tidy_ui::{size, theme, Theme};

use super::{drawn_icon, from_box, lerp_colour};
use crate::monitor::Frames;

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
    dusk(p, screen, |c| c);
}

fn shadow(width: f32) -> egui::epaint::Shadow {
    egui::epaint::Shadow { offset: [0, (width * 0.015).min(12.0) as i8], blur: (width * 0.06).min(40.0) as u8, spread: 0, color: Color32::from_black_alpha(110) }
}

/// An evening sky over two hills. `tone` changes every colour, as a picture mode does.
fn dusk(p: &Painter, area: Rect, tone: impl Fn(Color32) -> Color32) {
    let sky = [(0.0, Color32::from_rgb(22, 34, 74)), (0.55, Color32::from_rgb(88, 84, 146)), (1.0, Color32::from_rgb(232, 150, 126))];
    gradient(p, area, &sky.map(|(y, c)| (y, tone(c))), false);
    let sun = pos2(egui::lerp(area.x_range(), 0.68), egui::lerp(area.y_range(), 0.6));
    p.circle_filled(sun, area.height() * 0.085, tone(Color32::from_rgb(255, 222, 184)));
    hill(p, area, |x| 0.72 - 0.1 * ((x * 5.0 + 0.4).sin()), tone(Color32::from_rgb(58, 56, 104)));
    hill(p, area, |x| 0.84 - 0.07 * ((x * 6.0 + 2.6).sin()), tone(Color32::from_rgb(28, 30, 62)));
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

/// Colours at places from 0 to 1, from the left if `across` and else from the top.
fn gradient(p: &Painter, area: Rect, stops: &[(f32, Color32)], across: bool) {
    let mut m = Mesh::default();
    for (n, (at, colour)) in stops.iter().enumerate() {
        let (a, b) = if across {
            let x = egui::lerp(area.x_range(), *at);
            (pos2(x, area.top()), pos2(x, area.bottom()))
        } else {
            let y = egui::lerp(area.y_range(), *at);
            (pos2(area.left(), y), pos2(area.right(), y))
        };
        m.colored_vertex(a, *colour);
        m.colored_vertex(b, *colour);
        if n > 0 {
            let i = 2 * n as u32;
            m.add_triangle(i - 2, i - 1, i);
            m.add_triangle(i - 1, i, i + 1);
        }
    }
    p.add(Shape::mesh(m));
}

fn words(p: &Painter, at: Pos2, align: Align2, text: &str, ink: Color32) {
    p.text(at, align, text, theme::regular(size::SMALL), ink);
}

// -------------------------------------------------------------------------------------------------
// Moving pictures

/// The backlight above and the frames below, over a short time. With their names at the left if `named`.
pub fn frames(p: &Painter, area: Rect, frames: Frames, t: &Theme, named: bool) {
    let steady = [1.0, 1.0, 1.0, 1.0, 1.0];
    let uneven = [1.0, 0.7, 1.35, 0.75, 1.2];
    let (lengths, flashes) = match frames {
        Frames::Off => (steady, false),
        Frames::Vrr => (uneven, false),
        Frames::Elmb => (steady, true),
        Frames::Sync => (uneven, true),
    };
    let line = if named { area.with_min_x(area.left() + 72.0) } else { area };
    let gap = area.height() * 0.16;
    let high = (area.height() - gap) * 0.4;
    let light = line.with_max_y(line.top() + high);
    let row = line.with_min_y(light.bottom() + gap);
    if named {
        words(p, pos2(area.left(), light.center().y), Align2::LEFT_CENTER, "Light", t.dim);
        words(p, pos2(area.left(), row.center().y), Align2::LEFT_CENTER, "Frames", t.dim);
    }
    let glow = Color32::from_rgb(246, 196, 84);
    p.rect_filled(light, 3.0, t.groove);
    if !flashes {
        p.rect_filled(light, 3.0, glow);
    }
    let unit = line.width() / lengths.iter().sum::<f32>();
    let mut x = line.left();
    for (n, length) in lengths.into_iter().enumerate() {
        let one = Rect::from_x_y_ranges(x..=x + length * unit, row.y_range());
        x = one.right();
        let shade = t.accent.gamma_multiply(if n % 2 == 0 { 0.62 } else { 0.42 });
        p.rect_filled(one.shrink2(vec2(1.0, 0.0)), 3.0, shade);
        if named {
            p.text(one.center(), Align2::CENTER_CENTER, n + 1, theme::semibold(size::SMALL), t.text);
        }
        if flashes {
            // just before the next frame, when the pixels have settled
            let wide = (unit * 0.2).max(2.0);
            p.rect_filled(Rect::from_x_y_ranges(one.right() - wide - 2.0..=one.right() - 2.0, light.y_range()), 2.0, glow);
        }
    }
}

/// A dark bar moving to the right over a grey field. `level` is the overdrive, 0 to 1: the bar has a trail
/// when it is low, and a bright edge behind it when it is high.
pub fn moving_edge(p: &Painter, area: Rect, level: f32) {
    let field = Color32::from_gray(150);
    let bar = Color32::from_gray(38);
    let p = p.with_clip_rect(area.intersect(p.clip_rect()));
    p.rect_filled(area, 6.0, field);
    let wide = area.height() * 0.9;
    let block = Rect::from_center_size(pos2(area.center().x + wide * 0.3, area.center().y), vec2(wide, area.height()));
    let off = (level.clamp(0.0, 1.0) - 0.5) * 2.0;
    let long = area.width() * 0.3 * off.abs();
    if long > 1.0 {
        let trail = Rect::from_x_y_ranges(block.left() - long..=block.left(), block.y_range());
        let ink = if off < 0.0 { lerp_colour(field, bar, 0.8) } else { Color32::from_gray(245) };
        gradient(&p, trail, &[(0.0, field), (1.0, ink)], true);
        // and on the way in
        let front = Rect::from_x_y_ranges(block.right() - long * 0.5..=block.right(), block.y_range());
        p.rect_filled(block, 0.0, bar);
        let ink = if off < 0.0 { lerp_colour(bar, field, 0.6) } else { Color32::BLACK };
        gradient(&p, front, &[(0.0, bar), (1.0, ink)], true);
    } else {
        p.rect_filled(block, 0.0, bar);
    }
}

// -------------------------------------------------------------------------------------------------
// Light and colour

/// Someone in a dark passage, easier to see the more the shadows are lifted. `lift` is 0 to 1.
pub fn dark_scene(p: &Painter, area: Rect, lift: f32) {
    let p = p.with_clip_rect(area.intersect(p.clip_rect()));
    let up = |c: [u8; 3]| lerp_colour(Color32::from_rgb(c[0], c[1], c[2]), Color32::from_rgb(150, 156, 176), 0.55 * lift.clamp(0.0, 1.0));
    gradient(&p, area, &[(0.0, up([7, 8, 12])), (0.62, up([13, 14, 20])), (1.0, up([22, 23, 31]))], false);
    let x = |f: f32| egui::lerp(area.x_range(), f);
    let y = |f: f32| egui::lerp(area.y_range(), f);
    // a bright doorway at the end, which stays as it is
    let door = Rect::from_min_max(pos2(x(0.68), y(0.2)), pos2(x(0.8), y(0.78)));
    p.rect_filled(door, 2.0, Color32::from_rgb(236, 214, 170));
    let floor = Color32::from_rgb(120, 106, 84).gamma_multiply(0.55);
    p.add(Shape::convex_polygon(vec![door.left_bottom(), door.right_bottom(), pos2(x(0.9), y(1.0)), pos2(x(0.6), y(1.0))], floor, Stroke::NONE));
    // the one in the shadow, a little lighter than what is behind
    let ink = lerp_colour(Color32::from_rgb(15, 16, 23), Color32::from_rgb(232, 206, 196), 0.05 + 0.6 * lift.clamp(0.0, 1.0));
    let middle = x(0.3);
    let head = area.height() * 0.1;
    p.circle_filled(pos2(middle, y(0.3)), head, ink);
    let body = Rect::from_min_max(pos2(middle - head * 1.6, y(0.44)), pos2(middle + head * 1.6, y(1.1)));
    p.rect_filled(body, head, ink);
}

/// The scene of the picture modes, in the manner of the one with this name.
pub fn mode_scene(p: &Painter, area: Rect, mode: &str) {
    // light, contrast, colour, warmth, how much the dark parts are lifted
    let (light, contrast, colour, warm, lift) = match mode {
        "Cinema" | "Theater" => (0.95, 1.2, 1.1, 0.06, 0.0),
        "Scenery" => (1.08, 1.1, 1.5, 0.0, 0.0),
        "Racing" | "Game" => (1.15, 1.05, 1.05, -0.05, 0.04),
        "RTS/RPG" => (1.1, 1.35, 1.35, 0.0, 0.0),
        "FPS" | "FPS 1" | "FPS 2" | "FPS 3" => (1.1, 1.05, 0.85, -0.04, 0.2),
        "MOBA" => (1.0, 1.15, 0.45, 0.0, 0.04),
        "Night Vision" | "Night View" => (1.2, 1.0, 0.7, 0.0, 0.32),
        "Reading" => (1.05, 0.75, 0.35, 0.16, 0.18),
        "Darkroom" => (0.5, 1.0, 0.8, 0.05, 0.0),
        "DICOM" => (1.0, 1.0, 0.0, 0.0, 0.0),
        m if m.starts_with("sRGB") => (1.0, 1.0, 0.85, 0.0, 0.0),
        _ => (1.0, 1.0, 1.0, 0.0, 0.0),
    };
    dusk(p, area, |c| {
        let rgb = [c.r(), c.g(), c.b()].map(|v| f32::from(v) / 255.0);
        let grey = 0.3 * rgb[0] + 0.59 * rgb[1] + 0.11 * rgb[2];
        let tint = [1.0 + warm, 1.0, 1.0 - warm];
        let out = [0, 1, 2].map(|i| {
            let v = ((grey + (rgb[i] - grey) * colour) - 0.35) * contrast + 0.35;
            ((lift + v * (1.0 - lift)) * light * tint[i]).clamp(0.0, 1.0)
        });
        Color32::from_rgb((out[0] * 255.0) as u8, (out[1] * 255.0) as u8, (out[2] * 255.0) as u8)
    });
}

/// The colours that can be seen, by the CIE's map of 1931, every ten nanometres or so.
const SEEN: [(f32, f32); 27] = [
    (0.174, 0.005),
    (0.157, 0.018),
    (0.144, 0.030),
    (0.124, 0.058),
    (0.110, 0.087),
    (0.091, 0.133),
    (0.069, 0.201),
    (0.045, 0.295),
    (0.024, 0.413),
    (0.008, 0.538),
    (0.004, 0.655),
    (0.014, 0.750),
    (0.039, 0.812),
    (0.074, 0.834),
    (0.114, 0.826),
    (0.155, 0.806),
    (0.230, 0.754),
    (0.302, 0.692),
    (0.373, 0.625),
    (0.444, 0.555),
    (0.513, 0.487),
    (0.575, 0.424),
    (0.627, 0.373),
    (0.666, 0.334),
    (0.692, 0.308),
    (0.719, 0.281),
    (0.735, 0.265),
];
const SRGB: [(f32, f32); 3] = [(0.640, 0.330), (0.300, 0.600), (0.150, 0.060)];
const DCI_P3: [(f32, f32); 3] = [(0.680, 0.320), (0.265, 0.690), (0.150, 0.060)];
const ADOBE: [(f32, f32); 3] = [(0.640, 0.330), (0.210, 0.710), (0.150, 0.060)];
const REC_2020: [(f32, f32); 3] = [(0.708, 0.292), (0.170, 0.797), (0.131, 0.046)];
const DAYLIGHT: (f32, f32) = (0.3127, 0.3290);

/// Which colours the monitor shows, on the map of all that can be seen. The one with this name is filled.
/// How far "Wide" goes is not known, so it is only a dashed line.
pub fn gamut(p: &Painter, area: Rect, chosen: &str, t: &Theme) {
    map(p, area, chosen, t, true);
}

/// A preset as a small map of its colours, or as a picture where it is not about that.
pub fn preset(p: &Painter, area: Rect, name: &str, t: &Theme) {
    match name {
        "Native" | "sRGB" | "Adobe RGB" | "Rec.709" | "Rec.2020" | "DCI-P3" | "Display P3" => map(p, area, name, t, false),
        "M Model P3" => map(p, area, "Display P3", t, false),
        _ => mode_scene(&p.with_clip_rect(area.intersect(p.clip_rect())), area, name),
    }
}

fn map(p: &Painter, area: Rect, chosen: &str, t: &Theme, large: bool) {
    let side = area.height().min(area.width() / 0.9);
    let map = Rect::from_center_size(area.center(), vec2(side * 0.9, side));
    let at = |(x, y): (f32, f32)| pos2(map.left() + (x + 0.02) / 0.8 * map.width(), map.bottom() - (y + 0.02) / 0.89 * map.height());
    let outline: Vec<Pos2> = SEEN.iter().map(|c| at(*c)).collect();
    p.add(Shape::closed_line(outline, Stroke::new(1.2, t.dim)));
    let spaces = [("sRGB", SRGB), ("DCI-P3", DCI_P3)];
    let extra = match chosen {
        "Adobe RGB" => Some(ADOBE),
        "Rec.2020" => Some(REC_2020),
        "Display P3" => Some(DCI_P3),
        "Rec.709" => Some(SRGB),
        _ => spaces.iter().find(|s| s.0 == chosen).map(|s| s.1),
    };
    if let Some(corners) = extra {
        let mut m = Mesh::default();
        for (c, ink) in corners.iter().zip([Color32::from_rgb(230, 58, 52), Color32::from_rgb(62, 196, 88), Color32::from_rgb(58, 82, 232)]) {
            m.colored_vertex(at(*c), ink);
        }
        m.colored_vertex(at(DAYLIGHT), Color32::from_rgb(244, 244, 240));
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            m.add_triangle(a, b, 3);
        }
        p.add(Shape::mesh(m));
        p.add(Shape::closed_line(corners.iter().map(|c| at(*c)).collect(), Stroke::new(2.0, t.accent)));
    }
    for (name, corners) in spaces {
        if large && name != chosen && extra != Some(corners) {
            p.add(Shape::closed_line(corners.iter().map(|c| at(*c)).collect(), Stroke::new(1.0, t.dim.gamma_multiply(0.7))));
        }
    }
    if chosen == "Wide" || chosen == "Native" {
        let wide = [(0.690, 0.308), (0.245, 0.715), (0.148, 0.050), (0.690, 0.308)].map(at);
        p.extend(Shape::dashed_line(&wide, Stroke::new(2.0, t.accent), 6.0, 4.0));
    }
    if !large {
        return;
    }
    words(p, at((0.33, 0.62)) + vec2(4.0, -2.0), Align2::LEFT_BOTTOM, if chosen == "Off" { "" } else { chosen }, t.accent);
}

/// About the colour of white light at this temperature.
fn white_at(kelvin: f32) -> Color32 {
    let stops = [(4000.0, [255, 209, 163]), (5000.0, [255, 228, 206]), (6500.0, [255, 249, 253]), (8000.0, [221, 230, 255]), (10000.0, [202, 218, 255])];
    let i = stops.iter().rposition(|(k, _)| kelvin >= *k).unwrap_or(0).min(stops.len() - 2);
    let (a, b) = (stops[i], stops[i + 1]);
    let part = ((kelvin - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    lerp_colour(super::rgb(a.1), super::rgb(b.1), part)
}

/// Warm to cool white, with a mark at the temperature there is now. None: the person's own mix.
pub fn white_strip(p: &Painter, area: Rect, kelvin: Option<f32>, t: &Theme) {
    let (from, to) = (4000.0, 10000.0);
    let stops: Vec<(f32, Color32)> = (0..=12).map(|i| i as f32 / 12.0).map(|x| (x, white_at(from + x * (to - from)))).collect();
    gradient(p, area, &stops, true);
    p.rect_stroke(area, 2.0, Stroke::new(1.0, t.border), StrokeKind::Outside);
    if let Some(k) = kelvin {
        let x = egui::lerp(area.x_range(), ((k - from) / (to - from)).clamp(0.0, 1.0));
        let x = x.clamp(area.left() + 3.0, area.right() - 3.0);
        p.rect_filled(Rect::from_center_size(pos2(x, area.center().y), vec2(5.0, area.height() + 8.0)), 2.5, t.accent);
    }
}

/// How light comes out for how light goes in, with the greys it makes under it.
pub fn tone_curve(p: &Painter, area: Rect, gamma: Option<f32>, t: &Theme) {
    let ramp = area.with_min_y(area.bottom() - 16.0);
    let plot = area.with_max_y(ramp.top() - 8.0);
    p.rect_filled(plot, 4.0, t.groove);
    for i in 1..4 {
        let part = i as f32 / 4.0;
        let faint = Stroke::new(1.0, t.border);
        p.vline(egui::lerp(plot.x_range(), part), plot.y_range(), faint);
        p.hline(plot.x_range(), egui::lerp(plot.y_range(), part), faint);
    }
    let curve =
        |g: f32| (0..=48).map(|i| i as f32 / 48.0).map(|x| pos2(egui::lerp(plot.x_range(), x), egui::lerp(plot.bottom()..=plot.top(), x.powf(g)))).collect::<Vec<_>>();
    if gamma != Some(2.2) {
        p.extend(Shape::dashed_line(&curve(2.2), Stroke::new(1.0, t.dim), 4.0, 4.0));
    }
    let gamma = gamma.unwrap_or(2.2);
    p.line(curve(gamma), Stroke::new(2.4, t.accent));
    // the screen this is seen on is taken to have 2.2
    let grey = |x: f32| Color32::from_gray((x.powf(gamma / 2.2) * 255.0) as u8);
    let steps = 16;
    for i in 0..steps {
        let part = |n: i32| egui::lerp(ramp.x_range(), n as f32 / steps as f32);
        p.rect_filled(Rect::from_x_y_ranges(part(i)..=part(i + 1), ramp.y_range()), 0.0, grey(i as f32 / (steps - 1) as f32));
    }
}

/// Six colours around a point, each as long as it is strong, 0 to 1. The ring is the middle.
pub fn colour_wheel(p: &Painter, area: Rect, values: [f32; 6], t: &Theme) {
    let reach = area.width().min(area.height()) / 2.0 - 6.0;
    let middle = area.center();
    p.circle_filled(middle, reach, t.groove);
    p.circle_stroke(middle, reach / 2.0, Stroke::new(1.0, t.border));
    let inks = [[226, 62, 56], [232, 196, 52], [72, 186, 84], [66, 190, 204], [74, 96, 226], [204, 78, 196]].map(super::rgb);
    for (i, (v, ink)) in values.into_iter().zip(inks).enumerate() {
        let angle = (i as f32 * 60.0 - 90.0).to_radians();
        let end = middle + reach * v.clamp(0.02, 1.0) * vec2(angle.cos(), angle.sin());
        p.line_segment([middle, end], Stroke::new(7.0, ink));
        p.circle_filled(end, 6.0, ink);
    }
    p.circle_filled(middle, 4.0, t.dim);
}

// -------------------------------------------------------------------------------------------------
// What the monitor draws over the picture

#[derive(Default)]
pub struct Overlays<'a> {
    /// By its name: "Blue dot". Empty for none.
    pub crosshair: &'a str,
    /// 1 a number, 2 bars.
    pub counter: u16,
    pub minutes: &'a str,
    pub alignment: bool,
    pub sniper: bool,
    /// Where they are, 0 to 1 across and down. None if that is not known.
    pub cross_at: Option<(f32, f32)>,
    pub counter_at: Option<(f32, f32)>,
}

/// The screen with what is over the picture. Their real places can be moved, and are not known. Gives the
/// place it took.
pub fn overlays(p: &Painter, area: Rect, on: &Overlays) -> Rect {
    let ratio = 16.0 / 9.0;
    let width = area.width().min(area.height() * ratio);
    let case = Rect::from_center_size(area.center(), vec2(width, width / ratio));
    p.rect_filled(case.expand(6.0), 8.0, Color32::from_rgb(30, 32, 37));
    let p = &p.with_clip_rect(case.intersect(p.clip_rect()));
    mode_scene(p, case, "FPS");
    let c = case.center();
    let unit = case.height() / 100.0;
    if on.sniper {
        let ring = unit * 17.0;
        let inner = p.with_clip_rect(Rect::from_center_size(c, vec2(ring, ring) * 1.42).intersect(p.clip_rect()));
        // the middle again, twice as large
        mode_scene(&inner, Rect::from_center_size(c, case.size() * 2.0), "FPS");
        p.rect_stroke(Rect::from_center_size(c, vec2(ring, ring) * 1.42), 0.0, Stroke::new(1.5, Color32::from_white_alpha(170)), StrokeKind::Outside);
    }
    if on.alignment {
        let line = Stroke::new(1.0, Color32::from_rgb(255, 255, 255));
        for part in [0.06, 0.94] {
            p.vline(egui::lerp(case.x_range(), part), case.y_range(), line);
            p.hline(case.x_range(), egui::lerp(case.y_range(), part), line);
        }
    }
    let place = |(x, y): (f32, f32)| pos2(egui::lerp(case.x_range(), x), egui::lerp(case.y_range(), y));
    crosshair(p, on.cross_at.map_or(c, place), unit * 7.0, on.crosshair);
    let font = theme::semibold((unit * 6.0).clamp(10.0, 18.0));
    let high = font.size;
    let mut at = case.min + vec2(unit * 9.0, unit * 9.0);
    if let Some((x, y)) = on.counter_at {
        // its place says how far it is between the edges
        let lines = [on.counter > 0, on.counter == 2, !on.minutes.is_empty()].iter().filter(|l| **l).count() as f32;
        let room = case.size() - vec2(font.size * 5.0, lines * (font.size + 8.0)) - vec2(8.0, 8.0);
        at = case.min + vec2(4.0, 4.0) + vec2(room.x * x.clamp(0.0, 1.0), room.y * y.clamp(0.0, 1.0));
    }
    let ink = Color32::from_rgb(110, 236, 128);
    if on.counter > 0 {
        p.text(at, Align2::LEFT_TOP, "144 FPS", font.clone(), ink);
        at.y += high + 6.0;
    }
    if on.counter == 2 {
        for (i, v) in [0.7, 0.85, 0.6, 0.9, 1.0, 0.75, 0.95, 0.8, 0.9, 0.65].into_iter().enumerate() {
            let x = at.x + i as f32 * unit * 2.6;
            p.rect_filled(Rect::from_min_max(pos2(x, at.y + high * 1.4 * (1.0 - v)), pos2(x + unit * 1.8, at.y + high * 1.4)), 0.0, ink);
        }
        at.y += high * 1.4 + 6.0;
    }
    if !on.minutes.is_empty() {
        p.text(at, Align2::LEFT_TOP, format!("{}:00", on.minutes), font, ink);
    }
    case.expand(6.0)
}

/// A crosshair to choose, or the sign for none.
pub fn crosshair_tile(p: &Painter, area: Rect, name: &str) {
    p.rect_filled(area, 6.0, Color32::from_rgb(44, 47, 58));
    let c = area.center();
    if name == "Off" {
        let ink = Stroke::new(1.6, Color32::from_gray(150));
        p.circle_stroke(c, 8.0, ink);
        p.line_segment([c + vec2(-5.6, 5.6), c + vec2(5.6, -5.6)], ink);
    }
    crosshair(&p.with_clip_rect(area), c, area.height() * 0.34, name);
}

/// One of the monitor's crosshairs, by its name.
pub fn crosshair(p: &Painter, c: Pos2, r: f32, name: &str) {
    let ink = match name.split([' ', ',']).next().unwrap_or_default() {
        "Blue" => Color32::from_rgb(64, 132, 255),
        "Green" => Color32::from_rgb(72, 230, 92),
        "Red" => Color32::from_rgb(244, 62, 56),
        "Cyan" => Color32::from_rgb(60, 220, 232),
        // takes a colour that stands out
        "Dynamic" => Color32::WHITE,
        _ => return,
    };
    let line = Stroke::new((r * 0.16).max(1.4), ink);
    let cross = |from: f32, to: f32| {
        for d in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
            p.line_segment([c + d * from * r, c + d * to * r], line);
        }
    };
    match name {
        n if n.ends_with("dot") => _ = p.circle_filled(c, r * 0.3, ink),
        n if n.ends_with("target") => {
            p.circle_stroke(c, r * 0.75, line);
            p.circle_filled(c, r * 0.2, ink);
            cross(0.75, 1.1);
        }
        n if n.ends_with("small") => cross(0.15, 0.6),
        n if n.ends_with("large") => cross(0.25, 1.1),
        _ => cross(0.0, 1.0),
    }
}

// -------------------------------------------------------------------------------------------------
// The back

/// Where the parts of [`back`] are.
pub struct Back {
    pub ports: Vec<Rect>,
    /// The two shortcut buttons.
    pub keys: [Pos2; 2],
    /// The other buttons and what they are, where that is known.
    pub others: Vec<(Rect, &'static str)>,
}

/// The buttons that a monitor has at its side.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Buttons {
    None,
    /// It has two shortcut buttons. Where they are, and what else there is, is not known.
    Shortcuts,
    /// From the top: 5-way button, close, shortcut 1, shortcut 2, power. As on the XG27ACSR.
    Five,
}

/// The back of a monitor with these connections. It shows which there are, not where.
pub fn back(p: &Painter, area: Rect, ports: &[&str], used: Option<usize>, buttons: Buttons, t: &Theme) -> Back {
    let body = if t.dark { Color32::from_rgb(46, 49, 57) } else { Color32::from_rgb(70, 74, 84) };
    p.add(shadow(area.width() * 0.6).as_shape(area, 14));
    p.rect_filled(area, 14, body);
    p.rect_stroke(area, 14, Stroke::new(1.0, lerp_colour(body, Color32::WHITE, 0.12)), StrokeKind::Inside);
    // where the stand is
    let stand = Rect::from_center_size(pos2(area.center().x, area.top() + area.height() * 0.3), vec2(area.height() * 0.34, area.height() * 0.34));
    p.rect_filled(stand, 8.0, lerp_colour(body, Color32::BLACK, 0.18));
    p.circle_filled(stand.center(), stand.width() * 0.26, lerp_colour(body, Color32::BLACK, 0.34));

    let right = area.right() - if buttons == Buttons::None { 14.0 } else { 46.0 };
    let room = (right - area.left() - 14.0) / ports.len().max(1) as f32;
    let wide = room.min(112.0);
    let start = area.left() + 14.0 + ((right - area.left() - 14.0) - wide * ports.len() as f32) / 2.0;
    let mut out = Vec::new();
    for (i, name) in ports.iter().enumerate() {
        let place = Rect::from_min_size(pos2(start + i as f32 * wide, area.bottom() - 74.0), vec2(wide, 62.0)).shrink2(vec2(4.0, 0.0));
        let on = used == Some(i);
        p.rect_filled(place, 8.0, if on { t.primary } else { lerp_colour(body, Color32::BLACK, 0.25) });
        port(p, pos2(place.center().x, place.top() + 22.0), name, if on { t.on_primary } else { Color32::from_gray(200) });
        words(p, pos2(place.center().x, place.bottom() - 13.0), Align2::CENTER_CENTER, name, if on { t.on_primary } else { Color32::from_gray(222) });
        out.push(place);
    }
    let x = area.right() - 22.0;
    let y = area.center().y;
    let metal = lerp_colour(body, Color32::WHITE, 0.3);
    let place = |down: f32| Rect::from_center_size(pos2(x, y + down), vec2(24.0, 18.0));
    let mut others = Vec::new();
    let keys = if buttons == Buttons::Five { [place(0.0), place(31.0)] } else { [place(-34.0), place(34.0)] };
    if buttons != Buttons::None {
        for (key, name) in keys.iter().zip(["1", "2"]) {
            p.rect_filled(*key, 5.0, metal);
            words(p, key.center(), Align2::CENTER_CENTER, name, Color32::WHITE);
        }
    }
    if buttons == Buttons::Five {
        let line = Stroke::new(1.8, Color32::WHITE);
        let stick = place(-62.0);
        let c = stick.center();
        p.circle_filled(c, 13.0, metal);
        p.circle_filled(c, 3.0, Color32::WHITE);
        for (dx, dy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
            let (out, side) = (vec2(dx, dy), vec2(dy, dx) * 2.5);
            p.add(Shape::convex_polygon(vec![c + out * 9.5, c + out * 6.0 + side, c + out * 6.0 - side], Color32::WHITE, Stroke::NONE));
        }
        let close = place(-31.0);
        p.rect_filled(close, 5.0, metal);
        let c = close.center();
        p.line_segment([c + vec2(-3.5, -3.5), c + vec2(3.5, 3.5)], line);
        p.line_segment([c + vec2(-3.5, 3.5), c + vec2(3.5, -3.5)], line);
        let power = place(62.0);
        p.rect_filled(power, 5.0, metal);
        let c = power.center() + vec2(0.0, 0.5);
        let ring = (0..=20).map(|i| (-50.0 + 14.0 * i as f32).to_radians()).map(|a| c + vec2(a.cos(), a.sin()) * 5.0);
        p.add(Shape::line(ring.collect(), line));
        p.line_segment([c + vec2(0.0, -6.5), c + vec2(0.0, -1.0)], line);
        others = vec![(stick, "5-way button: opens the menu"), (close, "Close button"), (power, "Power button")];
    }
    Back { ports: out, keys: keys.map(|k| k.right_center()), others }
}

/// The socket of a connection.
fn port(p: &Painter, c: Pos2, name: &str, ink: Color32) {
    let line = Stroke::new(1.8, ink);
    let shape = |points: &[(f32, f32)]| _ = p.add(Shape::closed_line(points.iter().map(|(x, y)| c + vec2(*x, *y)).collect(), line));
    if name.starts_with("DisplayPort") {
        shape(&[(-14.0, -6.0), (14.0, -6.0), (14.0, 6.0), (-9.0, 6.0), (-14.0, 1.0)]);
        p.line_segment([c + vec2(-8.0, -1.0), c + vec2(9.0, -1.0)], line);
    } else if name.starts_with("HDMI") {
        shape(&[(-13.0, -5.5), (13.0, -5.5), (13.0, 1.0), (8.0, 6.0), (-8.0, 6.0), (-13.0, 1.0)]);
        p.line_segment([c + vec2(-7.0, -0.5), c + vec2(7.0, -0.5)], line);
    } else if name.starts_with("USB-C") || name.starts_with("Thunderbolt") {
        p.rect_stroke(Rect::from_center_size(c, vec2(24.0, 10.0)), 5.0, line, StrokeKind::Middle);
        p.line_segment([c + vec2(-6.0, 0.0), c + vec2(6.0, 0.0)], line);
    } else if name.starts_with("SDI") {
        p.circle_stroke(c, 8.0, line);
        p.circle_filled(c, 2.5, ink);
    } else {
        p.rect_stroke(Rect::from_center_size(c, vec2(26.0, 12.0)), 3.0, line, StrokeKind::Middle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_gets_cooler() {
        let blue = |k| i32::from(white_at(k).b()) - i32::from(white_at(k).r());
        assert!(blue(4000.0) < blue(5000.0) && blue(5000.0) < blue(6500.0) && blue(6500.0) < blue(9300.0));
        assert_eq!(white_at(20000.0), white_at(10000.0));
    }
}

// -------------------------------------------------------------------------------------------------
// Panel care, two inputs, and the light on the back

fn screen(p: &Painter, area: Rect, t: &Theme) {
    p.rect_filled(area.expand(4.0), 6.0, Color32::from_rgb(30, 32, 37));
    p.rect_stroke(area.expand(4.0), 6.0, Stroke::new(1.0, t.border), StrokeKind::Outside);
}

/// The monitor from the side and someone in front of it, with how far it looks for them in cm. 0 is not at
/// all, None is a distance of their own.
pub fn distance(p: &Painter, area: Rect, cm: Option<u16>, t: &Theme) {
    let floor = area.bottom() - 18.0;
    let left = area.left() + 24.0;
    let at = |cm: f32| left + 10.0 + (area.width() - 70.0) * cm / 140.0;
    p.hline(area.left()..=area.right(), floor, Stroke::new(1.0, t.border));
    if cm != Some(0) {
        let reach = at(cm.map_or(75.0, f32::from));
        let eye = pos2(left + 4.0, area.top() + 26.0);
        let field = vec![eye, pos2(reach, area.top() + 2.0), pos2(reach, floor)];
        p.add(Shape::convex_polygon(field, t.accent.gamma_multiply(0.18), Stroke::NONE));
        p.vline(reach, area.top() + 2.0..=floor, Stroke::new(1.5, t.accent));
    }
    // the monitor
    p.rect_filled(Rect::from_min_max(pos2(left - 4.0, area.top() + 6.0), pos2(left + 3.0, floor - 16.0)), 2.0, t.text);
    p.rect_filled(Rect::from_min_max(pos2(left - 8.0, floor - 34.0), pos2(left - 4.0, floor)), 0.0, t.dim);
    p.rect_filled(Rect::from_min_max(pos2(left - 16.0, floor - 3.0), pos2(left + 10.0, floor)), 1.0, t.dim);
    // someone, always at the same place
    let x = at(50.0);
    p.circle_filled(pos2(x, area.top() + 20.0), 9.0, t.dim);
    p.rect_filled(Rect::from_min_max(pos2(x - 12.0, area.top() + 32.0), pos2(x + 12.0, floor)), CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 }, t.dim);
    for far in [60, 90, 120] {
        let ink = if cm == Some(far) { t.accent } else { t.dim };
        words(p, pos2(at(f32::from(far)), floor + 9.0), Align2::CENTER_CENTER, &format!("{far} cm"), ink);
    }
}

/// A screen whose picture is shifted now and then. The shift is drawn much larger than it is.
pub fn screen_move(p: &Painter, area: Rect, level: u16, t: &Theme) {
    let high = area.height() - 14.0;
    let case = Rect::from_center_size(area.center(), vec2(high * 16.0 / 9.0, high));
    screen(p, case, t);
    let p = &p.with_clip_rect(case.intersect(p.clip_rect()));
    let by = 4.0 * f32::from(level.min(3));
    let place = case.shrink(14.0);
    if by > 0.0 {
        for d in [vec2(-by, -by * 0.6), vec2(by, by * 0.6)] {
            p.rect_stroke(place.translate(d), 2.0, Stroke::new(1.0, t.accent.gamma_multiply(0.8)), StrokeKind::Inside);
        }
    }
    mode_scene(p, place, "User");
}

/// The screen with one input or several.
pub fn layout(p: &Painter, area: Rect, layout: u16, t: &Theme) {
    let high = area.height().min(area.width() * 9.0 / 16.0) - 8.0;
    let case = Rect::from_center_size(area.center(), vec2(high * 16.0 / 9.0, high));
    screen(p, case, t);
    let second = Color32::from_gray(150);
    let fill = |r: Rect, ink: Color32| _ = p.rect_filled(r, 2.0, ink);
    let small = case.size() * 0.36;
    let edge = 3.0;
    // where the left picture ends
    let split = |part: f32| {
        let x = egui::lerp(case.x_range(), part);
        fill(case.with_max_x(x - 1.0), t.primary);
        fill(case.with_min_x(x + 1.0), second);
    };
    let inset = |right: bool, bottom: bool| {
        fill(case, t.primary);
        let x = if right { case.right() - small.x - edge } else { case.left() + edge };
        let y = if bottom { case.bottom() - small.y - edge } else { case.top() + edge };
        fill(Rect::from_min_size(pos2(x, y), small), second);
    };
    match layout {
        1 => inset(true, false),
        2 => inset(false, false),
        3 => inset(true, true),
        4 => inset(false, true),
        5 => split(0.5),
        6 => split(0.68),
        7 => split(0.32),
        8 => {
            fill(case, second);
            fill(Rect::from_min_max(case.min, case.center() - vec2(1.0, 1.0)), t.primary);
            p.vline(case.center().x, case.y_range(), Stroke::new(2.0, Color32::from_rgb(30, 32, 37)));
            p.hline(case.x_range(), case.center().y, Stroke::new(2.0, Color32::from_rgb(30, 32, 37)));
        }
        9 | 10 => {
            split(if layout == 9 { 0.62 } else { 0.38 });
            // the small ones are above each other, and the large one is the main one
            let x = egui::lerp(case.x_range(), if layout == 9 { 0.62 } else { 0.38 });
            let (large, rest) = if layout == 9 { (case.with_max_x(x - 1.0), case.with_min_x(x + 1.0)) } else { (case.with_min_x(x + 1.0), case.with_max_x(x - 1.0)) };
            fill(large, t.primary);
            fill(rest, second);
            p.hline(rest.x_range(), rest.center().y, Stroke::new(2.0, Color32::from_rgb(30, 32, 37)));
        }
        _ => fill(case, t.primary),
    }
}

/// The back of the monitor with its light, by the number of the effect and the name of the colour.
pub fn aura(p: &Painter, area: Rect, effect: u16, colour: &str, t: &Theme) {
    let one = match colour {
        "Red" => Color32::from_rgb(255, 64, 58),
        "Yellow" => Color32::from_rgb(250, 208, 60),
        "Green" => Color32::from_rgb(70, 220, 96),
        "Cyan" => Color32::from_rgb(64, 214, 232),
        "Blue" => Color32::from_rgb(70, 120, 255),
        "Magenta" => Color32::from_rgb(232, 74, 214),
        _ => Color32::from_gray(225),
    };
    let wheel = [
        Color32::from_rgb(255, 70, 60),
        Color32::from_rgb(250, 208, 60),
        Color32::from_rgb(70, 220, 96),
        Color32::from_rgb(64, 214, 232),
        Color32::from_rgb(70, 120, 255),
        Color32::from_rgb(232, 74, 214),
    ];
    let high = area.height() - 14.0;
    let case = Rect::from_center_size(area.center(), vec2(high * 1.8, high));
    let body = if t.dark { Color32::from_rgb(46, 49, 57) } else { Color32::from_rgb(70, 74, 84) };
    p.add(shadow(case.width()).as_shape(case, 10));
    p.rect_filled(case, 10, body);
    let c = case.center();
    let r = high * 0.27;
    p.circle_filled(c, r + 7.0, lerp_colour(body, Color32::BLACK, 0.3));
    let steps = 36;
    for i in 0..steps {
        let turn = |n: i32| c + r * egui::Vec2::angled(std::f32::consts::TAU * n as f32 / steps as f32);
        let ink = match effect {
            0 => lerp_colour(body, Color32::BLACK, 0.55),
            // these have every colour
            1..=3 => {
                let at = i as f32 / steps as f32 * wheel.len() as f32;
                let n = at as usize;
                lerp_colour(wheel[n], wheel[(n + 1) % wheel.len()], at.fract())
            }
            _ => one,
        };
        if effect > 0 {
            p.line_segment([turn(i), turn(i + 1)], Stroke::new(14.0, ink.gamma_multiply(0.18)));
        }
        p.line_segment([turn(i), turn(i + 1)], Stroke::new(5.0, ink));
    }
}
