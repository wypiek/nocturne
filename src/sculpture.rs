// Orthographically project sampled surfaces into a text-sized depth buffer.
// Each cell holds the nearest point and its lighting, not a pre-rendered frame.
use glam::{Mat3, Vec3, vec3};
use gpui::{prelude::*, *};
use std::{f32::consts::TAU, sync::OnceLock};

type Sample = (Vec3, Vec3);
const INK: &str = ".,:;=+!*oxOX%#@";
fn knot(a: f32) -> Vec3 {
    vec3(
        a.sin() + 2. * (2. * a).sin(),
        a.cos() - 2. * (2. * a).cos(),
        -(3. * a).sin(),
    ) * 0.252
}

fn build(id: usize) -> Vec<Sample> {
    let mut pts = Vec::with_capacity(15000);
    for i in 0..196 {
        let u = i as f32 * TAU / 196.;
        let c = knot(u);
        let tangent = (knot(u + 0.001) - c).normalize();
        let bx = tangent.cross(Vec3::Z).normalize();
        let by = tangent.cross(bx);
        for j in 0..80 {
            let v = j as f32 * TAU / 80.;
            let n = vec3(u.cos() * v.cos(), u.sin() * v.cos(), v.sin());
            let (p, normal) = match id {
                0 => {
                    let dir = bx * v.cos() + by * v.sin();
                    (c + dir * 0.211, dir)
                }
                1 => {
                    let r = 0.235 * (1. + 0.26 * (v * 6. + u * 4.).cos());
                    let p = vec3(0.61 * u.cos(), 0.61 * u.sin(), 0.13 * (u * 3.).sin());
                    (p + r * n, n)
                }
                2 if j >= 44 => {
                    let a = (j - 44) as f32 / 36.;
                    let r = 0.68 + 0.32 * a;
                    (
                        vec3(r * u.cos(), r * u.sin(), 0.),
                        Vec3::Z * (0.6 + 0.4 * (54. * a).sin()),
                    )
                }
                2 => {
                    let b = (j as f32 / 44. - 0.5) * std::f32::consts::PI;
                    let dir = vec3(u.cos() * b.cos(), u.sin() * b.cos(), b.sin());
                    (0.55 * dir, dir * (0.83 + 0.15 * (b * 18.).cos()))
                }
                3 => {
                    let r = 0.65 + 0.21 * (5. * u + 3. * v).cos() * v.cos() + 0.1 * (6. * v).cos();
                    (r * n, n)
                }
                _ => {
                    let s = (j as f32 / 80. - 0.5) * 0.82;
                    let a = 1.5 * u;
                    let r = 0.59 + s * a.cos();
                    (
                        vec3(r * u.cos(), r * u.sin(), s * a.sin()),
                        vec3(u.cos() * a.sin(), u.sin() * a.sin(), -a.cos()),
                    )
                }
            };
            pts.push((p, normal));
        }
    }
    pts
}

pub fn cover(id: usize, time: f32, beat: f32) -> impl IntoElement {
    static SHAPES: [OnceLock<Vec<Sample>>; 5] = [const { OnceLock::new() }; 5];
    let id = id % SHAPES.len();
    let pts = SHAPES[id].get_or_init(|| build(id));
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            if w < 10. || h < 10. {
                return;
            }
            let sz = (h / 34.).clamp(7., 13.);
            let cols = (w / (sz * 0.61)) as usize;
            let rows = (h / (sz * 0.86)) as usize;
            let mut depth = vec![(-5., 0.); cols * rows];
            let t = time * 0.43;
            let m = match id {
                0 => Mat3::from_rotation_z(t * 0.62) * Mat3::from_rotation_y(0.52 * t.sin()),
                1 => {
                    Mat3::from_rotation_z(0.69)
                        * Mat3::from_rotation_x(1. + 0.42 * t.sin())
                        * Mat3::from_rotation_z(t)
                }
                2 => {
                    Mat3::from_rotation_z(-0.45 + 0.2 * t.sin())
                        * Mat3::from_rotation_x(1.19 + 0.22 * (t * 0.7).cos())
                }
                _ => Mat3::from_rotation_y(t) * Mat3::from_rotation_x(0.65 + t * 0.4),
            };
            let light = vec3(-0.41, -0.73, 0.54);
            let radius = h.min(w) * (0.48 + beat * 0.032);
            let scale_x = radius * cols as f32 / w;
            let scale_y = radius * rows as f32 / h;
            for &(pos, normal) in pts {
                let p = m * pos;
                let x = (p.x * scale_x + cols as f32 * 0.5) as usize;
                let y = (p.y * scale_y + rows as f32 * 0.5) as usize;
                if x >= cols || y >= rows {
                    continue;
                }
                let cell = &mut depth[y * cols + x];
                if cell.0 > p.z {
                    continue;
                }
                let n = m * normal;
                let rim = (1. - n.z.abs()).powi(3);
                let d = if id == 4 {
                    n.dot(light).abs()
                } else {
                    n.dot(light).max(0.)
                };
                *cell = (
                    p.z,
                    (0.2 + 0.79 * d + 0.5 * rim + 0.17 * p.z).clamp(0.08, 1.),
                );
            }
            let mut run = window.text_style().to_run(INK.len());
            run.font = font(crate::MONO);
            let layout = window.text_system().layout_line(INK, px(sz), &[run], None);
            let Some(run) = layout.runs.first() else {
                return;
            };
            if run.glyphs.len() < INK.len() {
                return;
            }
            for (i, (z, d)) in depth.into_iter().enumerate() {
                let seed = crate::visual::noise((i + id * 6001) as u32);
                let (index, grey) = if z < -2. {
                    if seed < 0.948 {
                        continue;
                    }
                    (
                        if seed > 0.996 { 5 } else { 0 },
                        (65. + 38. * (time + seed * 400.).sin()) as u32,
                    )
                } else {
                    (
                        ((d * 13. + seed * 1.6) as usize).min(INK.len() - 1),
                        (65. + d * 190.) as u32,
                    )
                };
                let x = (i % cols) as f32 * w / cols as f32;
                let y = ((i / cols) as f32 + 0.86) * h / rows as f32;
                let _ = window.paint_glyph(
                    bounds.origin + point(px(x.round()), px(y.round())),
                    run.font_id,
                    run.glyphs[index].id,
                    px(sz),
                    rgb(grey * 0x010101).into(),
                );
            }
        },
    )
    .size_full()
}
