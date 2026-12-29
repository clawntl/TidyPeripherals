//! Pictures of the devices, and the colours of their lights: what cannot follow the theme.

pub mod monitor;

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions, Vec2};

pub fn lerp_colour(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// The outline of a rounded rectangle, clockwise.
pub fn rounded_points(rect: Rect, radius: f32) -> Vec<Pos2> {
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    let mut pts = Vec::with_capacity(40);
    let corners = [
        (Pos2::new(rect.max.x - r, rect.min.y + r), -90.0f32),
        (Pos2::new(rect.max.x - r, rect.max.y - r), 0.0),
        (Pos2::new(rect.min.x + r, rect.max.y - r), 90.0),
        (Pos2::new(rect.min.x + r, rect.min.y + r), 180.0),
    ];
    for (c, start) in corners {
        for s in 0..=8 {
            let a = (start + s as f32 * 90.0 / 8.0).to_radians();
            pts.push(c + Vec2::new(a.cos(), a.sin()) * r);
        }
    }
    pts
}

/// Fills a convex outline with triangles around `centre`.
fn fan(mesh: &mut Mesh, centre: Pos2, pts: &[Pos2], attr: impl Fn(Pos2) -> (Pos2, Color32)) {
    let base = mesh.vertices.len() as u32;
    let (uv, color) = attr(centre);
    mesh.vertices.push(egui::epaint::Vertex { pos: centre, uv, color });
    for &p in pts {
        let (uv, color) = attr(p);
        mesh.vertices.push(egui::epaint::Vertex { pos: p, uv, color });
    }
    let n = pts.len() as u32;
    for i in 0..n {
        mesh.add_triangle(base, base + 1 + i, base + 1 + (i + 1) % n);
    }
}

/// A picture from memory (bundled with the app) as a texture.
pub fn texture_from_bytes(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
    let image = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
    Some(ctx.load_texture(name, image, TextureOptions::LINEAR))
}

/// One key of a keyboard drawing, in key units (1 = one key wide).
#[derive(Clone, Debug)]
pub struct ArtKey {
    pub rect: Rect,
    /// A second rectangle (ISO Enter's lower part).
    pub second: Option<Rect>,
    pub label: String,
}

/// A keyboard seen from above: case, plate, keycaps and (optionally) the backlight colour.
pub fn keyboard_art(p: &Painter, area: Rect, keys: &[ArtKey], glow: Option<Color32>, legends: bool) {
    if keys.is_empty() {
        return;
    }
    let mut bounds = keys[0].rect;
    for k in keys {
        bounds = bounds.union(k.rect);
        if let Some(s) = k.second {
            bounds = bounds.union(s);
        }
    }
    let pad = 0.45;
    let w = bounds.width() + pad * 2.0;
    let h = bounds.height() + pad * 2.0;
    let scale = (area.width() / w).min(area.height() / h);
    let size = Vec2::new(w, h) * scale;
    let case = Rect::from_center_size(area.center(), size);
    let to = |r: Rect| Rect::from_min_max(case.min + ((r.min - bounds.min) + Vec2::splat(pad)) * scale, case.min + ((r.max - bounds.min) + Vec2::splat(pad)) * scale);
    let radius = (scale * 0.35).min(22.0);
    // shadow under the board
    p.add(
        egui::epaint::Shadow { offset: [0, (scale * 0.4) as i8], blur: (scale * 0.9).min(60.0) as u8, spread: 0, color: Color32::from_black_alpha(150) }
            .as_shape(case, CornerRadius::same(radius as u8)),
    );
    // case: a little lighter at the top
    let mut m = Mesh::default();
    let pts = rounded_points(case, radius);
    fan(&mut m, case.center(), &pts, |q| {
        let t = ((q.y - case.min.y) / case.height()).clamp(0.0, 1.0);
        (Pos2::ZERO, lerp_colour(Color32::from_rgb(58, 62, 70), Color32::from_rgb(30, 32, 37), t))
    });
    p.add(Shape::mesh(m));
    p.add(Shape::closed_line(pts, Stroke::new(1.0, Color32::from_rgb(78, 83, 92))));
    // plate
    let plate = case.shrink(pad * scale * 0.55);
    p.rect_filled(plate, CornerRadius::same((radius * 0.5) as u8), Color32::from_rgb(20, 21, 25));
    let gap = (scale * 0.05).max(1.0);
    if let Some(g) = glow {
        for k in keys {
            for r in std::iter::once(k.rect).chain(k.second) {
                let r = to(r).shrink(gap * 0.5);
                p.rect_filled(r.expand(scale * 0.04), CornerRadius::same((scale * 0.14) as u8), g.gamma_multiply(0.3));
            }
        }
    }
    let cr = CornerRadius::same((scale * 0.11).clamp(1.0, 10.0) as u8);
    for k in keys {
        let rects: Vec<Rect> = std::iter::once(k.rect).chain(k.second).map(|r| to(r).shrink(gap)).collect();
        // skirt
        for r in &rects {
            p.rect_filled(*r, cr, Color32::from_rgb(26, 28, 33));
        }
        // top face: inset more at the bottom, so the key looks tilted towards you
        for r in &rects {
            let top = Rect::from_min_max(r.min + Vec2::new(scale * 0.1, scale * 0.05), r.max - Vec2::new(scale * 0.1, scale * 0.16));
            let mut m = Mesh::default();
            let pts = rounded_points(top, cr.nw as f32 * 0.8);
            fan(&mut m, top.center(), &pts, |q| {
                let t = ((q.y - top.min.y) / top.height().max(1.0)).clamp(0.0, 1.0);
                (Pos2::ZERO, lerp_colour(Color32::from_rgb(64, 68, 77), Color32::from_rgb(46, 49, 56), t))
            });
            p.add(Shape::mesh(m));
        }
        if legends && scale >= 26.0 && !k.label.is_empty() {
            let r = rects[0];
            let fs = (scale * 0.2).clamp(7.0, 12.0);
            let colour = glow.map_or(Color32::from_rgb(200, 204, 212), |g| lerp_colour(Color32::WHITE, g, 0.6));
            p.text(r.left_top() + Vec2::new(scale * 0.2, scale * 0.13), Align2::LEFT_TOP, short_legend(&k.label), FontId::proportional(fs), colour);
        }
    }
}

fn short_legend(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() > 6 {
        s.chars().take(5).collect()
    } else {
        s.to_string()
    }
}

/// A symmetrical mouse seen from above, front at the top.
pub fn mouse_art(p: &Painter, area: Rect) {
    let body = Color32::from_rgb(34, 36, 41);
    let hgt = area.height().min(area.width() * 1.75);
    let wid = hgt * 0.56;
    let c = area.center();
    let (a, b) = (wid / 2.0, hgt / 2.0);
    // outline: a squarish ellipse, narrower at the front
    let n = 72;
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / n as f32 * std::f32::consts::TAU;
        let (ct, st) = (t.cos(), t.sin());
        let e = 2.0 / 2.6;
        let x = ct.signum() * ct.abs().powf(e) * a;
        let y = st.signum() * st.abs().powf(e) * b;
        let taper = 0.82 + 0.18 * ((y + b) / (2.0 * b));
        pts.push(c + Vec2::new(x * taper, y));
    }
    p.add(
        egui::epaint::Shadow { offset: [0, (hgt * 0.04) as i8], blur: (hgt * 0.12).min(90.0) as u8, spread: 0, color: Color32::from_black_alpha(170) }
            .as_shape(Rect::from_center_size(c + Vec2::new(0.0, hgt * 0.03), Vec2::new(wid * 0.85, hgt * 0.92)), CornerRadius::same((wid * 0.4).min(120.0) as u8)),
    );
    // body: lit from the top left
    let light = c + Vec2::new(-wid * 0.18, -hgt * 0.22);
    let lit = lerp_colour(body, Color32::WHITE, 0.16);
    let dark = lerp_colour(body, Color32::BLACK, 0.55);
    let mut m = Mesh::default();
    fan(&mut m, light, &pts, |q| {
        let d = ((q - light).length() / (hgt * 0.7)).clamp(0.0, 1.0);
        (Pos2::ZERO, if q == light { lit } else { lerp_colour(body, dark, d) })
    });
    p.add(Shape::mesh(m));
    p.add(Shape::closed_line(pts.clone(), Stroke::new(1.2, lerp_colour(body, Color32::WHITE, 0.08))));
    // buttons and the line between them and the palm rest
    let split_y = c.y - hgt * 0.08;
    let groove = Stroke::new((hgt * 0.006).max(1.0), Color32::from_black_alpha(200));
    p.line_segment([Pos2::new(c.x, c.y - b + hgt * 0.015), Pos2::new(c.x, split_y)], groove);
    let arc: Vec<Pos2> = (0..=20)
        .map(|k| {
            let f = k as f32 / 20.0 * 2.0 - 1.0;
            Pos2::new(c.x + f * a * 0.9, split_y + (1.0 - f * f) * hgt * 0.035)
        })
        .collect();
    p.add(Shape::line(arc, groove));
    // scroll wheel
    let wheel = Rect::from_center_size(Pos2::new(c.x, c.y - hgt * 0.29), Vec2::new(wid * 0.1, hgt * 0.13));
    p.rect_filled(wheel.expand(hgt * 0.008), CornerRadius::same((wid * 0.06) as u8), Color32::from_black_alpha(220));
    p.rect_filled(wheel, CornerRadius::same((wid * 0.05) as u8), Color32::from_rgb(52, 55, 62));
    for k in 1..8 {
        let y = wheel.min.y + wheel.height() * k as f32 / 8.0;
        p.line_segment([Pos2::new(wheel.min.x + 2.0, y), Pos2::new(wheel.max.x - 2.0, y)], Stroke::new(1.0, Color32::from_rgb(34, 36, 41)));
    }
    // DPI button behind the wheel
    let dpi = Rect::from_center_size(Pos2::new(c.x, c.y - hgt * 0.17), Vec2::new(wid * 0.07, hgt * 0.04));
    p.rect_filled(dpi, CornerRadius::same(3), Color32::from_black_alpha(160));
    // side buttons on the left
    for (k, off) in [0.0f32, 0.12].iter().enumerate() {
        let y = c.y - hgt * 0.02 + off * hgt;
        let x = c.x - a * (0.82 + 0.18 * ((y - c.y + b) / (2.0 * b))) * 0.985;
        let r = Rect::from_min_size(Pos2::new(x - wid * 0.025, y), Vec2::new(wid * 0.05, hgt * (0.1 - k as f32 * 0.01)));
        p.rect_filled(r, CornerRadius::same(4), lerp_colour(body, Color32::WHITE, 0.1));
    }
    // a small logo
    p.circle_filled(Pos2::new(c.x, c.y + hgt * 0.22), hgt * 0.018, Color32::from_white_alpha(40));
}

/// A photo fitted inside `area`, keeping its shape.
pub fn photo(p: &Painter, area: Rect, tex: &TextureHandle) {
    let [w, h] = tex.resolution();
    let s = (area.width() / w as f32).min(area.height() / h as f32);
    let r = Rect::from_center_size(area.center(), Vec2::new(w as f32, h as f32) * s);
    p.image(tex.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
}

/// A 65% board, for keyboards whose layout isn't known.
pub fn generic_keys() -> Vec<ArtKey> {
    let rows: [&[f32]; 5] = [
        &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0],
        &[1.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.5, 1.0],
        &[1.75, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.25, 1.0],
        &[2.25, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.75, 1.0, 1.0],
        &[1.25, 1.25, 1.25, 6.25, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    ];
    let mut keys = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        let mut x = 0.0;
        for &w in row.iter() {
            keys.push(ArtKey { rect: Rect::from_min_size(Pos2::new(x, y as f32), Vec2::new(w, 1.0)), second: None, label: String::new() });
            x += w;
        }
    }
    keys
}

/// The shape of a mouse as an icon for lists, in the colour of their text.
pub fn mouse_icon(ctx: &egui::Context, ink: Color32) -> tidy_ui::Icon {
    // how far a point is from a rounded outline, and from the wheel
    drawn_icon(ctx, "mouse-icon", ink, |x, y| {
        let wheel = ((x - 8.0).powi(2) + (y - y.clamp(4.2, 6.2)).powi(2)).sqrt() - 0.7;
        (from_box(x - 8.0, y - 8.0, 0.6, 2.7, 3.8).abs() - 0.7).min(wheel)
    })
}

/// How far a point is from a box with round corners around the middle; less than 0 inside.
fn from_box(x: f32, y: f32, half_width: f32, half_height: f32, corner: f32) -> f32 {
    let (dx, dy) = (x.abs() - half_width, y.abs() - half_height);
    (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - corner
}

/// An icon from how far each point of a square of 16 is from its lines.
fn drawn_icon(ctx: &egui::Context, name: &'static str, ink: Color32, far: impl Fn(f32, f32) -> f32) -> tidy_ui::Icon {
    let id = egui::Id::unique((name, ink));
    let known: Option<TextureHandle> = ctx.data(|d| d.get_temp(id));
    let texture = known.unwrap_or_else(|| {
        const SIDE: usize = 64;
        let at = |i: usize| (i as f32 + 0.5) / SIDE as f32 * 16.0;
        let pixels = (0..SIDE * SIDE).map(|i| {
            let (x, y) = (at(i % SIDE), at(i / SIDE));
            ink.gamma_multiply((0.5 - far(x, y) * 2.0).clamp(0.0, 1.0))
        });
        let image = egui::ColorImage::new([SIDE, SIDE], pixels.collect());
        let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    tidy_ui::Icon::Image(texture.id())
}

/// A colour of a device.
pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Lights that are off.
pub fn unlit(t: &tidy_ui::Theme) -> Color32 {
    t.plate
}

/// White light, for the lower edge of a colour area.
pub const WHITE: Color32 = Color32::WHITE;

/// The colours of the rainbow, from 0 to 1.
pub fn hue(t: f32) -> Color32 {
    let h = (t.fract() * 6.0) as i32;
    let f = t.fract() * 6.0 - h as f32;
    let (r, g, b) = match h {
        0 => (1.0, f, 0.0),
        1 => (1.0 - f, 1.0, 0.0),
        2 => (0.0, 1.0, f),
        3 => (0.0, 1.0 - f, 1.0),
        4 => (f, 0.0, 1.0),
        _ => (1.0, 0.0, 1.0 - f),
    };
    Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

/// QMK's hue/saturation (0–255 each) at full brightness.
pub fn hsv(h: u8, s: u8) -> Color32 {
    let hh = h as f32 / 255.0 * 6.0;
    let s = s as f32 / 255.0;
    let i = hh.floor() as i32 % 6;
    let f = hh - hh.floor();
    let (p, q, t) = (1.0 - s, 1.0 - s * f, 1.0 - s * (1.0 - f));
    let (r, g, b) = match i {
        0 => (1.0, t, p),
        1 => (q, 1.0, p),
        2 => (p, 1.0, t),
        3 => (p, q, 1.0),
        4 => (t, p, 1.0),
        _ => (1.0, p, q),
    };
    Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

/// `#RRGGBB` (or `RGB`) as QMK hue and saturation; the brightness part is dropped.
pub fn parse_hex(text: &str) -> Option<(u8, u8)> {
    let t = text.trim().trim_start_matches('#');
    let t: String = match t.len() {
        3 => t.chars().flat_map(|c| [c, c]).collect(),
        6 => t.to_string(),
        _ => return None,
    };
    let v = u32::from_str_radix(&t, 16).ok()?;
    let (r, g, b) = (((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max == 0.0 {
        return Some((0, 0));
    }
    let d = max - min;
    let sat = d / max;
    let hue = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    Some(((hue * 255.0).round() as u8, (sat * 255.0).round() as u8))
}

#[cfg(test)]
mod tests {
    use super::{hsv, parse_hex};

    #[test]
    fn hex_round_trip() {
        assert_eq!(parse_hex("#FF0000"), Some((0, 255)));
        assert_eq!(parse_hex("00f"), Some((170, 255)));
        assert_eq!(parse_hex("#ffffff"), Some((0, 0)));
        assert_eq!(parse_hex("nope"), None);
        for (h, s) in [(0u8, 255u8), (85, 255), (170, 128), (200, 40)] {
            let c = hsv(h, s);
            let (h2, s2) = parse_hex(&format!("{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())).unwrap();
            assert!((h2 as i32 - h as i32).abs() <= 2 && (s2 as i32 - s as i32).abs() <= 2, "{h},{s} -> {h2},{s2}");
        }
    }
}
