use gpui::{prelude::*, *};
use std::f32::consts::TAU;

pub const SCENES: [&str; 3] = ["Drift", "Orbit", "Pulse"];
const RAMP: &str = ".,:;-=+!x*oOX%#@";

// Project hundreds of fine depth slices into a coarser glyph grid. The
// accumulation at folds makes bright crests without outlining the silhouette.
struct Field {
    cols: usize,
    rows: usize,
    values: Vec<f32>,
}
impl Field {
    fn splat(&mut self, col: usize, y: f32, light: f32) {
        let ry = y * self.rows as f32;
        if ry < 0. || ry >= self.rows as f32 - 1. {
            return;
        }
        let i = ry as usize * self.cols + col;
        self.values[i] += light * (1. - ry.fract());
        self.values[i + self.cols] += light * ry.fract();
    }
    fn drift(&mut self, time: f32, beat: f32) {
        let t = time * 0.52;
        for i in 0..self.cols {
            let x = i as f32 / self.cols as f32;
            let u = x * TAU;
            let swell = (0.45 + 0.55 * (x * std::f32::consts::PI).sin()) * (1. + beat * 0.14);
            for j in 0..300 {
                let z = j as f32 / 299.;
                let a = u * 1.78 - t + z * 4.8;
                let b = u * 2.52 + t * 0.72 - z * 3.2;
                let c = u * 0.83 + t * 0.27 - z * 2.2;
                let y = 0.52
                    + (z - 0.5) * 0.43
                    + swell
                        * (0.149 * a.sin()
                            + 0.084 * b.cos()
                            + 0.043 * c.sin()
                            + 0.052 * (a * 1.88 + b * 0.33 + t * 0.37).sin());
                let light = (0.45 + 0.55 * (z * std::f32::consts::PI).sin())
                    * (0.68 + 0.32 * (z * 54. + u * 2. + t).cos());
                self.splat(i, y, light * self.rows as f32 / 390.);
            }
        }
    }
    fn orbit(&mut self, time: f32, beat: f32, aspect: f32) {
        let t = time * 0.48;
        let s = 0.29 + 0.024 * beat;
        for j in 0..104 {
            let v = j as f32 * TAU / 104.;
            let r = s + 0.116 * v.cos();
            for i in 0..360 {
                let u = i as f32 * TAU / 360.;
                let (x, y) = (r * u.cos(), r * u.sin());
                let z = 0.108 * v.sin() + 0.058 * (u * 3. + t).sin();
                let a = 1. + 0.53 * t.sin();
                let (y, d) = (y * a.cos() - z * a.sin(), y * a.sin() + z * a.cos());
                let angle = 0.55 + 0.45 * (t * 0.7).sin();
                let col = 0.5 + (x * angle.cos() - y * angle.sin()) / aspect;
                let row = 0.5 + x * angle.sin() + y * angle.cos();
                if (0.0..1.0).contains(&col) {
                    self.splat(
                        (col * self.cols as f32) as usize,
                        row,
                        (d + 0.45).powi(2) * 0.17,
                    );
                }
            }
        }
    }
    fn pulse(&mut self, t: f32, beat: f32) {
        for i in 0..self.cols {
            let x = (i / 3) as f32 * 0.4;
            if i % 3 == 2 {
                continue;
            }
            let h = 0.06
                + (0.26 + beat * 0.19)
                    * (0.5 + 0.28 * (x + t).cos() + 0.22 * (x * 2.57 - t * 2.).sin()).powi(2);
            for j in 0..self.rows {
                let d = (j as f32 / self.rows as f32 - 0.5).abs() / h;
                if d < 1. {
                    self.values[j * self.cols + i] = 1.7 - d * 1.43;
                }
            }
        }
    }
}
pub fn noise(mut x: u32) -> f32 {
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    (x ^ (x >> 16)) as f32 / u32::MAX as f32
}

pub fn art(scene: usize, time: f32, beat: f32, menu_bottom: Option<f32>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            if w < 10. || h < 10. {
                return;
            }
            let font_size = (w / 108.).clamp(9., 15.);
            let cols = (w / (font_size * 0.62)).ceil() as usize;
            let rows = (h / (font_size * 0.89)).ceil() as usize;
            let mut field = Field {
                cols,
                rows,
                values: vec![0.; cols * rows],
            };
            match scene {
                1 => field.orbit(time, beat, w / h),
                2 => field.pulse(time, beat),
                _ => field.drift(time, beat),
            }
            let mut run = window.text_style().to_run(RAMP.len());
            run.font = font(crate::MONO);
            let layout = window
                .text_system()
                .layout_line(RAMP, px(font_size), &[run], None);
            let Some(run) = layout.runs.first() else {
                return;
            };
            if run.glyphs.len() < RAMP.len() {
                return;
            }
            for (i, &value) in field.values.iter().enumerate() {
                let col = i % cols;
                let row = i / cols;
                let seed = noise(i as u32);
                let shimmer = (time * 1.6 + seed * 100.).sin();
                let grain = 0.83 + 0.32 * seed + 0.08 * shimmer;
                let density = (value * grain * 0.82).min(1.7);
                let y = row as f32 / rows as f32;
                let edge = (y.min(1. - y) * 6.).clamp(0., 1.);
                let (glyph, luma) = if density > 0.065 {
                    let ink = (density * 0.7).powf(0.82);
                    let idx =
                        ((ink * 14. + (seed - 0.5) * 3.).max(0.) as usize).min(RAMP.len() - 1);
                    (idx, (0.35 + ink * 1.05 + beat * 0.11).min(1.))
                } else if seed > 0.935 && scene != 2 {
                    let speck = noise(11000 + i as u32);
                    (
                        if speck > 0.97 {
                            6
                        } else if speck > 0.8 {
                            2
                        } else {
                            0
                        },
                        0.15 + 0.34 * speck + 0.14 * shimmer,
                    )
                } else {
                    continue;
                };
                let p = point(
                    px((col as f32 * w / cols as f32).round()),
                    px((y * h + font_size * 0.7).round()),
                );
                let grey = (luma * edge * 255.) as u32;
                // Fade the glyphs themselves behind the menu so the horizon stays continuous.
                let alpha = menu_bottom.map_or(1., |bottom| {
                    let right = (col as f32 / cols as f32 - 0.21) * 5.;
                    let below = (f32::from(bounds.origin.y) + y * h - bottom + 35.) / 85.;
                    right.max(below).clamp(0., 1.)
                });
                let _ = window.paint_glyph(
                    bounds.origin + p,
                    run.font_id,
                    run.glyphs[glyph].id,
                    px(font_size),
                    rgba(grey * 0x01010100 + (255. * alpha) as u32).into(),
                );
            }
        },
    )
    .size_full()
}
