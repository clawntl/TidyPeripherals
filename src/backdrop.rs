//! What can be behind the panels: a picture of the user's own. The panels then let a part of it show through;
//! without it they are those of tidy-ui.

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
    /// Makes the background `choice` ("plain" or "picture"), if it is not there yet.
    pub fn update(&mut self, ctx: &egui::Context, choice: &str, picture: impl Fn() -> Option<PathBuf>) -> Result<(), String> {
        let dark = ctx.theme() == egui::Theme::Dark;
        if self.made.as_ref().is_some_and(|(c, d)| c == choice && (*d == dark || self.texture.is_none())) {
            return Ok(());
        }
        self.made = Some((choice.to_string(), dark));
        let mut problem = None;
        let picture = (choice == "picture").then(picture).flatten();
        let made = picture.and_then(|path| load_picture(&path, 1280).map_err(|e| problem = Some(e)).ok());
        self.texture = made.map(|(w, h, mut pixels)| {
            // so that text stays easy to read
            for c in pixels.iter_mut() {
                *c = if dark { [c[0] * 0.55, c[1] * 0.55, c[2] * 0.6] } else { c.map(|v| 0.55 + v * 0.45) };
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
}
