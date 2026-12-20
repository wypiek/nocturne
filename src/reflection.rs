use gpui::{prelude::*, *};
use ttf_parser::{Face, OutlineBuilder};

struct Mirror {
    path: PathBuilder,
    origin: Point<Pixels>,
    scale: f32,
}
impl Mirror {
    // Font outlines use positive y upwards. Keeping it positive in screen
    // coordinates puts the baseline at the top of the reflected text.
    fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        self.origin + point(px(x * self.scale), px(y * self.scale * 0.78))
    }
}
impl OutlineBuilder for Mirror {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(self.at(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(self.at(x, y));
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.path.curve_to(self.at(x, y), self.at(a, b));
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.path
            .cubic_bezier_to(self.at(x, y), self.at(a, b), self.at(c, d));
    }
    fn close(&mut self) {
        self.path.close();
    }
}

pub fn text(title: String, artist: String, height: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let Ok(face) = Face::parse(include_bytes!("../assets/Space-500.ttf"), 0) else {
                return;
            };
            for (string, sz, y, alpha) in [
                (artist, (height * 0.046).max(11.), 0.04, 0xffffff66),
                (title, (height * 0.08).clamp(14., 32.), 0.098, 0xffffff42),
            ] {
                let mut mirror = Mirror {
                    path: PathBuilder::fill(),
                    origin: b.origin + point(b.size.width * 0.058, px(y * height)),
                    scale: sz / face.units_per_em() as f32,
                };
                for ch in string.chars() {
                    let Some(id) = face.glyph_index(ch) else {
                        continue;
                    };
                    face.outline_glyph(id, &mut mirror);
                    mirror.origin.x +=
                        px(face.glyph_hor_advance(id).unwrap_or_default() as f32 * mirror.scale);
                    if mirror.origin.x > b.right() - px(2. * sz) {
                        break;
                    }
                }
                if let Ok(path) = mirror.path.build() {
                    window.paint_path(path, rgba(alpha));
                }
            }
        },
    )
    .size_full()
}
