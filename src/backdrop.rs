//! What can be behind the panels: smoke, or a picture of the user's own. The panels then let a part of it
//! show through; without it they are those of tidy-ui.

use std::path::PathBuf;

use eframe::egui::{self, Color32, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use tidy_ui::theme::{self, Theme};

/// What is shown, and for which mode it was made.
#[derive(Default)]
pub struct Backdrop {
    made: Option<(String, bool)>,
    texture: Option<TextureHandle>,
}

impl Backdrop {
    /// Makes the background `choice` ("plain", "smoke" or "picture"), if it is not there yet.
    pub fn update(&mut self, ctx: &egui::Context, choice: &str, picture: impl Fn() -> Option<PathBuf>) -> Result<(), String> {
        let dark = ctx.theme() == egui::Theme::Dark;
        if self.made.as_ref().is_some_and(|(c, d)| c == choice && (*d == dark || self.texture.is_none())) {
            return Ok(());
        }
        self.made = Some((choice.to_string(), dark));
        let mut problem = None;
        let picture = (choice == "picture").then(picture).flatten();
        let made = match (choice, picture) {
            ("smoke", _) => Some(smoke(720, 432)),
            (_, Some(path)) => load_picture(&path, 1280).map_err(|e| problem = Some(e)).ok(),
            _ => None,
        };
        self.texture = made.map(|(w, h, mut pixels)| {
            // so that text stays easy to read
            for c in pixels.iter_mut() {
                *c = if dark { [c[0] * 0.55, c[1] * 0.55, c[2] * 0.6] } else { c.map(|v| if choice == "smoke" { 1.0 - v * 1.1 } else { 0.55 + v * 0.45 }) };
            }
            if dark {
                vignette(w, h, &mut pixels);
            }
            let pixels = blur(w, h, &pixels, (w / 320).max(1));
            ctx.load_texture("backdrop", to_image(w, h, &pixels), TextureOptions::LINEAR)
        });
        let through = |t: Theme| match self.texture {
            Some(_) => Theme { background: Color32::TRANSPARENT, groove: t.groove.gamma_multiply(0.7), card: t.card.gamma_multiply(0.72), ..t },
            None => t,
        };
        theme::set(ctx, through(Theme::LIGHT), through(Theme::DARK));
        problem.map_or(Ok(()), Err)
    }

    /// Behind everything. Call it first.
    pub fn paint(&self, ui: &egui::Ui) {
        let Some(texture) = &self.texture else { return };
        let window = ui.ctx().content_rect();
        let [w, h] = texture.resolution();
        // as large as the window, cut off where it does not fit
        let (wide, high) = (window.width() / w as f32, window.height() / h as f32);
        let part = Vec2::new(wide / wide.max(high), high / wide.max(high)) / 2.0;
        let middle = Pos2::new(0.5, 0.5);
        ui.painter().image(texture.id(), window, Rect::from_min_max(middle - part, middle + part), Color32::WHITE);
    }
}

/// Faint grey smoke on navy-grey, with a few stars. Linear RGB, 0–1.
fn smoke(w: usize, h: usize) -> (usize, usize, Vec<[f32; 3]>) {
    let base = [0.006f32, 0.008, 0.013];
    let teal = [0.075f32, 0.085, 0.11];
    let green = [0.09f32, 0.095, 0.12];
    let blue = [0.004f32, 0.006, 0.014];
    let mut px = vec![[0.0f32; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / h as f32 * 2.2, y as f32 / h as f32 * 2.2);
            let qx = fbm(u, v, 11);
            let qy = fbm(u + 5.2, v + 1.3, 23);
            let rx = fbm(u + 3.6 * qx + 1.7, v + 3.6 * qy + 9.2, 37);
            let ry = fbm(u + 3.6 * qx + 8.3, v + 3.6 * qy + 2.8, 41);
            let d = fbm(u + 3.0 * rx, v + 3.0 * ry, 53);
            let smoke = ((d - 0.40) / 0.45).clamp(0.0, 1.0).powf(2.2);
            let mix = fbm(u * 0.6 + 7.0, v * 0.6, 67).clamp(0.0, 1.0);
            let deep = (qx * 0.9).clamp(0.0, 1.0);
            let mut c = [0.0; 3];
            for k in 0..3 {
                let tint = teal[k] + (green[k] - teal[k]) * ((mix - 0.3) * 2.2).clamp(0.0, 1.0);
                c[k] = base[k] + blue[k] * deep + tint * smoke * 0.6;
            }
            // stars
            let s = hash(x as i32, y as i32, 99);
            if s > 0.9994 {
                let b = (s - 0.9994) / 0.0006 * 0.5 + 0.12;
                for k in c.iter_mut() {
                    *k += b;
                }
            }
            px[y * w + x] = c;
        }
    }
    (w, h, px)
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (xf, yf) = (x - x.floor(), y - y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(xf), s(yf));
    let a = hash(xi, yi, seed);
    let b = hash(xi + 1, yi, seed);
    let c = hash(xi, yi + 1, seed);
    let d = hash(xi + 1, yi + 1, seed);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

fn fbm(mut x: f32, mut y: f32, seed: u32) -> f32 {
    let (mut sum, mut amp) = (0.0, 0.5);
    for o in 0..5 {
        sum += amp * noise(x, y, seed + o);
        // rotate a little each octave so the grid doesn't show
        let (nx, ny) = (x * 1.6 - y * 1.2, x * 1.2 + y * 1.6);
        x = nx + 3.1;
        y = ny + 1.7;
        amp *= 0.5;
    }
    sum
}

fn vignette(w: usize, h: usize, px: &mut [[f32; 3]]) {
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 / w as f32 - 0.5;
            let dy = y as f32 / h as f32 - 0.5;
            let f = 1.0 - (dx * dx * 1.1 + dy * dy * 1.6).min(1.0) * 0.75;
            for k in px[y * w + x].iter_mut() {
                *k *= f;
            }
        }
    }
}

/// Three box blurs (close to a Gaussian).
fn blur(w: usize, h: usize, px: &[[f32; 3]], r: usize) -> Vec<[f32; 3]> {
    let mut a = px.to_vec();
    let mut b = vec![[0.0f32; 3]; w * h];
    for _ in 0..3 {
        box_pass(&a, &mut b, w, h, r, true);
        box_pass(&b, &mut a, w, h, r, false);
    }
    a
}

fn box_pass(src: &[[f32; 3]], dst: &mut [[f32; 3]], w: usize, h: usize, r: usize, horizontal: bool) {
    let (n, lines) = if horizontal { (w, h) } else { (h, w) };
    let at = |line: usize, i: usize| {
        if horizontal {
            line * w + i
        } else {
            i * w + line
        }
    };
    let norm = 1.0 / (2 * r + 1) as f32;
    for line in 0..lines {
        // the sum over [-r, r] around index 0, edges repeated
        let mut acc = [0.0f32; 3];
        for i in 0..=(2 * r) {
            let j = (i as isize - r as isize).clamp(0, n as isize - 1) as usize;
            for k in 0..3 {
                acc[k] += src[at(line, j)][k];
            }
        }
        for i in 0..n {
            for k in 0..3 {
                dst[at(line, i)][k] = acc[k] * norm;
            }
            let out = (i as isize - r as isize).clamp(0, n as isize - 1) as usize;
            let inn = (i as isize + r as isize + 1).clamp(0, n as isize - 1) as usize;
            for k in 0..3 {
                acc[k] += src[at(line, inn)][k] - src[at(line, out)][k];
            }
        }
    }
}

fn to_image(w: usize, h: usize, px: &[[f32; 3]]) -> egui::ColorImage {
    let mut bytes = Vec::with_capacity(w * h * 3);
    for c in px {
        for k in c {
            // linear → sRGB
            let v = k.clamp(0.0, 1.0);
            let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
            bytes.push((s * 255.0).round() as u8);
        }
    }
    egui::ColorImage::from_rgb([w, h], &bytes)
}

/// Reads a picture (PNG, JPEG or WebP), at most `max` pixels wide. Linear RGB.
fn load_picture(path: &std::path::Path, max: u32) -> Result<(usize, usize, Vec<[f32; 3]>), String> {
    let img = image::open(path).map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
    let img = if img.width() > max { img.resize(max, max * img.height() / img.width().max(1), image::imageops::FilterType::Triangle) } else { img };
    let rgb = img.to_rgb8();
    let (w, h) = (rgb.width() as usize, rgb.height() as usize);
    let lin = |b: u8| {
        let s = b as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    Ok((w, h, rgb.pixels().map(|p| [lin(p[0]), lin(p[1]), lin(p[2])]).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_keeps_flat_colour() {
        let px = vec![[0.5f32, 0.25, 1.0]; 20 * 10];
        for c in blur(20, 10, &px, 3) {
            assert!((c[0] - 0.5).abs() < 1e-4 && (c[1] - 0.25).abs() < 1e-4 && (c[2] - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn smoke_is_dark_enough_for_text() {
        let (w, h, px) = smoke(160, 96);
        let mean: f32 = px.iter().map(|c| (c[0] + c[1] + c[2]) / 3.0).sum::<f32>() / (w * h) as f32;
        assert!(mean < 0.12, "mean {mean}");
    }
}
