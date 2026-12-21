use super::*;
use icons::icon;
const WHITE: u32 = 0xf6f6f6;
const GREY: u32 = 0xa5a5a5;
const DIM: u32 = 0x868686;
const LINE: u32 = 0x282828;
const OVER: u32 = 0x1b1b1b;
const BLACK: u32 = 0x030303;

fn row() -> Div {
    div().flex().flex_row().items_center()
}
fn col() -> Div {
    div().flex().flex_col()
}
fn mono(n: f32, color: u32) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(n))
        .text_color(rgb(color))
}
fn stamp(t: Duration) -> String {
    let s = t.as_secs();
    format!("{:02}:{:02}", s / 60, s % 60)
}

fn button(id: impl Into<ElementId>, cmd: Cmd, cx: &Context<Nocturne>) -> Stateful<Div> {
    row()
        .id(id)
        .flex_none()
        .justify_center()
        .cursor_pointer()
        .hover(|el| el.text_color(rgb(WHITE)).bg(rgb(OVER)))
        .active(|el| el.opacity(0.65))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.command(cmd, cx)
        }))
}
fn tool(name: &'static str, cmd: Cmd, sz: f32, cx: &Context<Nocturne>) -> Stateful<Div> {
    let label = match name {
        "shuffle" => "Shuffle · S",
        "prev" => "Previous · ←",
        "next" => "Next · →",
        "repeat" | "one" => "Cycle repeat · R",
        "speaker" | "mute" => "Mute · M",
        "shrink" => "Return to dashboard · Esc",
        "up" => "Parent folder",
        "close" => "Clear search",
        _ => "Visualizer · F",
    };
    button(name, cmd, cx)
        .size(px(38.))
        .rounded_full()
        .child(icon(name, sz))
        .tooltip(hint(label))
}
fn pill(id: &'static str, cmd: Cmd, cx: &Context<Nocturne>) -> Stateful<Div> {
    button(id, cmd, cx)
        .px(px(14.))
        .h(px(35.))
        .rounded(px(7.))
        .gap(px(8.))
        .border_1()
        .border_color(rgb(0x383838))
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
}

impl Nocturne {
    fn header(&self, window: &Window, cx: &Context<Self>, left: f32, top: f32) -> Div {
        let small = window.viewport_size().height < px(620.);
        let client = cfg!(target_os = "linux")
            && matches!(window.window_decorations(), Decorations::Client { .. });
        let mut header = div().absolute().top_0().w_full().h(px(top)).child(
            div()
                .absolute()
                .size_full()
                .on_mouse_down(MouseButton::Left, |ev, w, _| {
                    if ev.click_count == 2 {
                        w.zoom_window()
                    } else {
                        w.start_window_move()
                    }
                }),
        );
        let labels = ["Now Playing", "Add Music", "Play Queue", "Music Library"];
        let mut nav = col()
            .absolute()
            .left(px(left))
            .bottom(px((if small { 9. } else { 19. }) + self.entering * 12.))
            .items_start();
        for n in (0..4).rev() {
            let i = (self.page as usize + 4 - n) % 4;
            let name = labels[i];
            let font = [33., 23., 19., 16.][n] * if small { 0.8 } else { 1. };
            let menu = row()
                .id(name)
                .cursor_pointer()
                .pl(px(12.))
                .text_color(rgb([WHITE, 0xbfbfbf, 0x939393, 0x777777][n]))
                .text_size(px(font))
                .font_weight(if n == 0 {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .h(px(font * 1.28))
                .hover(|el| el.text_color(rgb(WHITE)))
                .child(name)
                .when(n == 0, |el| {
                    el.w(px(if small { 225. } else { 282. }))
                        .justify_between()
                        .pr(px(14.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(rgb(0x606060))
                        .bg(gradient(0x353535, 0x121212))
                        .child(icon("arrows", 17.))
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if n == 0 {
                        this.command(Cmd::Page(PAGES[(i + 3) % 4]), cx);
                    } else {
                        this.command(Cmd::Page(PAGES[i]), cx);
                    }
                }));
            nav = nav.child(menu);
        }
        let mut brand = row()
            .absolute()
            .right(px(left * 0.7))
            .top(px(if small { 16. } else { 28. }))
            .gap(px(10.))
            .child(icon("mark", 29.))
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(14.))
                    .child("N O C T U R N E"),
            );
        if client {
            brand = brand.child(div().w(px(10.)));
            for name in ["minus", "max", "close"] {
                brand = brand.child(
                    row()
                        .size(px(26.))
                        .rounded_full()
                        .id(name)
                        .justify_center()
                        .hover(|el| el.bg(rgb(OVER)))
                        .child(icon(name, 16.))
                        .cursor_pointer()
                        .on_click(move |_, w, _| match name {
                            "minus" => w.minimize_window(),
                            "max" => w.zoom_window(),
                            _ => w.remove_window(),
                        }),
                );
            }
        }
        header = header.child(nav).child(brand);
        header
    }

    fn deck(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        left: f32,
        top: f32,
        w: f32,
        h: f32,
    ) -> Div {
        let lib = &self.library;
        let mut layer = div().absolute().size_full();
        let count = lib.order.len();
        // A small queue leaves room for shortcuts on the same plane.
        if count < 3 {
            for j in (count..=3).rev() {
                let (title, action, glyph) = match j - count {
                    0 => ("Add Music", Cmd::Page(Page::Browse), "plus"),
                    1 => ("Music Library", Cmd::Page(Page::Library), "music"),
                    _ => ("Visualizer", Cmd::Focus, "waves"),
                };
                let z = j as f32;
                let scale = 0.76_f32.powf(z);
                let x = left + w * ((1. - scale) / 0.24 + 0.009 * z);
                layer = layer.child(
                    col()
                        .absolute()
                        .left(px(x))
                        .top(px(top + h * (1. - scale) * 0.46 + self.entering * 50.))
                        .w(px(w * scale))
                        .h(px(h * scale))
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .id(("shortcut", j))
                        .cursor_pointer()
                        .border_1()
                        .rounded(px(5.))
                        .border_color(rgb(0x454545))
                        .bg(gradient(0x1e1e1e, 0x0b0b0b))
                        .opacity(1. - self.entering)
                        .hover(|el| el.border_color(rgb(GREY)))
                        .text_color(rgb(GREY))
                        .child(icon(glyph, 42. * scale))
                        .child(title)
                        .on_click(cx.listener(move |this, _, _, cx| this.command(action, cx))),
                );
            }
        }
        let start = if self.motion > 0. {
            -(self.motion.ceil() as i32)
        } else {
            0
        };
        for slot in (start..(count.min(6) as i32 + 1)).rev() {
            let z = slot as f32 + self.motion;
            if z >= count as f32 || z >= 5.6 {
                continue;
            }
            let i = (lib.cursor as i32 + slot).rem_euclid(count as i32) as usize;
            let id = lib.order[i];
            let track = &lib.tracks[id];
            let depth = z.max(0.);
            let scale = 0.76_f32.powf(depth);
            let x = left
                + w * if z < 0. {
                    z * 1.34
                } else {
                    (1. - scale) / 0.24 + 0.009 * z
                };
            let tw = w * scale;
            let th = h * scale;
            let y = top + (h - th) * 0.46 + self.entering * 50.;
            let focus = (1. - z.abs()).clamp(0., 1.);
            let opacity =
                (1. - self.entering) * (1. + z.min(0.)).max(0.) * (count as f32 - z).min(1.);
            if x > left / 0.066 || opacity <= 0.01 {
                continue;
            }
            let label_h = th * 0.225;
            let font = (th * 0.08).clamp(14., 32.);
            let caption = col()
                .w_full()
                .h(px(label_h))
                .justify_center()
                .pl(px(tw * 0.058))
                .pr(px(tw * 0.04 + focus * 34.))
                .bg(gradient(0x1b1b1b, 0x0b0b0b))
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_size(px(font))
                        .line_height(px(font * 1.25))
                        .font_weight(FontWeight::MEDIUM)
                        .child(track.title.clone()),
                )
                .when(th > 164., |d| {
                    d.child(
                        div()
                            .w_full()
                            .truncate()
                            .text_size(px((th * 0.046).max(11.)))
                            .text_color(rgb(GREY))
                            .child(track.artist.clone()),
                    )
                });
            let shape = col()
                .relative()
                .w_full()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .items_center()
                .justify_center();
            let shape = match self.covers.get(track, window, cx) {
                cover::Display::Picture(cover) => shape
                    .child(
                        img(cover.backdrop)
                            .absolute()
                            .inset_0()
                            .size_full()
                            .object_fit(ObjectFit::Cover)
                            .opacity(0.38),
                    )
                    .child(
                        img(cover.image)
                            .absolute()
                            .inset_0()
                            .size_full()
                            .object_fit(ObjectFit::Contain),
                    ),
                cover::Display::Animation => {
                    shape.child(sculpture::cover(id, self.phase, self.beat * focus))
                }
                cover::Display::Placeholder => {
                    shape.child(icon("music", th * 0.19).text_color(rgb(DIM)))
                }
            };
            let ink = (74. + 150. * focus) as u32 * 0x010101;
            let tile = col()
                .id((
                    "cover",
                    slot.unsigned_abs() as usize * 2 + usize::from(slot < 0),
                ))
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(tw))
                .h(px(th))
                .bg(gradient(0x282828, 0x080808))
                .rounded(px(6.))
                .overflow_hidden()
                .shadow(vec![BoxShadow {
                    color: rgba(0x000000ce).into(),
                    offset: point(px(7.), px(7.)),
                    blur_radius: px(24.),
                    spread_radius: px(2.),
                }])
                .border_1()
                .border_color(rgb(ink))
                .cursor_pointer()
                .hover(|el| el.border_color(rgb(WHITE)))
                .opacity(opacity)
                .child(shape)
                .child(caption)
                .when(z > 0., |el| {
                    el.child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(rgba((z * 26.).min(124.) as u32)),
                    )
                })
                .when(slot == 0, |d| {
                    d.child(
                        row().absolute().top(px(15.)).left(px(17.)).child(
                            mono(11., WHITE)
                                .px_1()
                                .rounded_sm()
                                .bg(rgba(0x000000b0))
                                .child(format!("{:02} / {:02}", i + 1, count)),
                        ),
                    )
                })
                .when(slot == 0, |d| {
                    d.child(
                        row()
                            .absolute()
                            .bottom(px((label_h - 20.) * 0.5))
                            .right(px(18.))
                            .child(
                                icon(
                                    if self.audio.playing() {
                                        "waves"
                                    } else {
                                        "play"
                                    },
                                    20.,
                                )
                                .text_color(rgb(WHITE)),
                            ),
                    )
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.command(
                        if slot == 0 {
                            Cmd::Toggle
                        } else {
                            Cmd::Choose(id)
                        },
                        cx,
                    )
                }));
            let mirror = div()
                .absolute()
                .left(px(x))
                .top(px(y + th + 3.))
                .w(px(tw))
                .h(px(th * 0.26))
                .opacity(opacity * 0.46)
                .bg(gradient(0x777777, BLACK))
                .rounded(px(4.))
                .child(
                    div()
                        .absolute()
                        .left(px(1.))
                        .top(px(1.))
                        .right(px(1.))
                        .bottom_0()
                        .bg(gradient(0x232323, BLACK))
                        .rounded(px(4.))
                        .child(reflection::text(
                            track.title.clone(),
                            track.artist.clone(),
                            th,
                        )),
                );
            layer = layer.child(mirror).child(tile);
        }
        layer
    }

    fn visual(&self, cx: &Context<Self>) -> Div {
        let controls = row()
            .when(cfg!(target_os = "macos"), |d| d.mt(px(32.)))
            .w_full()
            .justify_between()
            .px(px(31.))
            .pt(px(20.))
            .child(
                button("scene", Cmd::Scene, cx)
                    .rounded(px(5.))
                    .gap(px(9.))
                    .px(px(8.))
                    .h(px(33.))
                    .text_color(rgb(GREY))
                    .child(icon("waves", 17.))
                    .child(mono(12., GREY).child(visual::SCENES[self.library.scene].to_uppercase()))
                    .child(icon("right", 13.)),
            )
            .child(
                tool(
                    if self.immersive { "shrink" } else { "expand" },
                    Cmd::Focus,
                    18.,
                    cx,
                )
                .text_color(rgb(GREY)),
            );
        col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .relative()
            .child(div().absolute().inset_0().pt(px(18.)).child(visual::art(
                self.library.scene,
                self.phase,
                self.beat,
                None,
            )))
            .child(controls)
    }

    fn slider(&self, bar: Bar, v: f32, cx: &Context<Self>) -> Div {
        let bounds = self.bars[bar as usize].clone();
        let dragging = self.drag.is_some_and(|(b, _)| b == bar);
        row()
            .cursor_pointer()
            .h(px(28.))
            .flex_1()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    this.slide(bar, e.position.x, false);
                    cx.notify();
                }),
            )
            .child(
                canvas(
                    move |b, _, _| bounds.set(b),
                    move |b, _, window, _| {
                        let h = px(if bar == Bar::Time { 3. } else { 2. });
                        let p = b.origin + point(px(0.), (b.size.height - h) / 2.);
                        let width = b.size.width * v.clamp(0., 1.);
                        window.paint_quad(
                            fill(Bounds::new(p, size(b.size.width, h)), rgb(0x404040))
                                .corner_radii(px(2.)),
                        );
                        window.paint_quad(
                            fill(Bounds::new(p, size(width, h)), rgb(WHITE)).corner_radii(px(2.)),
                        );
                        let radius = px(if dragging || b.contains(&window.mouse_position()) {
                            7.
                        } else if bar == Bar::Time {
                            5.
                        } else {
                            4.
                        });
                        let center = p + point(width, h / 2.);
                        window.paint_quad(
                            fill(
                                Bounds::new(
                                    center - point(radius, radius),
                                    size(radius * 2., radius * 2.),
                                ),
                                rgb(WHITE),
                            )
                            .corner_radii(radius),
                        );
                    },
                )
                .size_full(),
            )
    }

    fn transport(&self, window: &Window, cx: &Context<Self>) -> Div {
        let lib = &self.library;
        let track = lib.track();
        let small = window.viewport_size().height < px(620.);
        let compact = window.viewport_size().width < px(850.);
        let stage = self.page == Page::Playing;
        let time = match self.drag {
            Some((Bar::Time, v)) => track.duration.mul_f32(v),
            _ => self.audio.position(),
        };
        let progress = time.as_secs_f32() / track.duration.as_secs_f32().max(0.01);
        let muted = self.audio.muted || lib.volume == 0.;
        let playing = self.audio.playing();
        let title = if stage {
            div()
        } else {
            row().w_full().justify_center().child(
                button("back", Cmd::Page(Page::Playing), cx)
                    .max_w_full()
                    .rounded_md()
                    .py_1()
                    .px_2()
                    .child(
                        div()
                            .truncate()
                            .child(format!("{}    /    {}", track.title, track.artist)),
                    ),
            )
        };
        let timeline = row()
            .gap(px(19.))
            .w_full()
            .child(mono(13., WHITE).child(stamp(time)))
            .child(self.slider(Bar::Time, progress, cx))
            .child(mono(13., GREY).child(stamp(track.duration)));
        let group = row()
            .gap(px(if compact { 12. } else { 21. }))
            .child(
                tool("shuffle", Cmd::Shuffle, 20., cx)
                    .text_color(rgb(if lib.shuffle { WHITE } else { DIM }))
                    .when(lib.shuffle, |d| d.child(indicator())),
            )
            .child(tool("prev", Cmd::Prev, 23., cx))
            .child(
                row()
                    .id("toggle")
                    .cursor_pointer()
                    .justify_center()
                    .tooltip(hint("Play or pause · Space"))
                    .on_click(cx.listener(|this, _, _, cx| this.command(Cmd::Toggle, cx)))
                    .size(px(if small { 54. } else { 62. }))
                    .rounded_full()
                    .bg(rgb(WHITE))
                    .text_color(rgb(BLACK))
                    .hover(|d| d.bg(rgb(0xdcdcdc)).text_color(rgb(BLACK)))
                    .child(icon(if playing { "pause" } else { "play" }, 27.)),
            )
            .child(tool("next", Cmd::Next, 23., cx))
            .child(
                tool(
                    if lib.repeat == Repeat::One {
                        "one"
                    } else {
                        "repeat"
                    },
                    Cmd::Repeat,
                    20.,
                    cx,
                )
                .text_color(rgb(if lib.repeat != Repeat::Off {
                    WHITE
                } else {
                    DIM
                }))
                .when(lib.repeat != Repeat::Off, |d| d.child(indicator())),
            );
        let left = row().flex_1().child(
            button("vis", Cmd::Focus, cx)
                .h(px(36.))
                .px_2()
                .rounded_md()
                .gap(px(10.))
                .child(icon("expand", 17.))
                .child(
                    div()
                        .text_size(px(15.))
                        .text_color(rgb(0xcccccc))
                        .child("Visualizer"),
                ),
        );
        let right = row()
            .flex_1()
            .justify_end()
            .gap(px(6.))
            .child(tool(
                if muted { "mute" } else { "speaker" },
                Cmd::Mute,
                20.,
                cx,
            ))
            .child(
                row()
                    .w(px(if compact { 80. } else { 110. }))
                    .child(self.slider(Bar::Volume, if muted { 0. } else { lib.volume }, cx)),
            );
        col()
            .w_full()
            .flex_none()
            .items_center()
            .px(px(if compact { 32. } else { 58. }))
            .pt(px(if stage { 5. } else { 16. }))
            .pb(px(if small { 15. } else { 27. }))
            .when(!stage, |d| d.border_t_1().border_color(rgb(LINE)))
            .child(title)
            .child(timeline)
            .child(
                row()
                    .w_full()
                    .mt(px(if small { 10. } else { 16. }))
                    .child(left)
                    .child(group)
                    .child(right),
            )
    }
}
fn gradient(a: u32, b: u32) -> Background {
    linear_gradient(
        180.,
        linear_color_stop(rgb(a), 0.),
        linear_color_stop(rgb(b), 1.),
    )
}
fn indicator() -> Div {
    div()
        .absolute()
        .bottom(px(-3.))
        .size(px(4.))
        .rounded_full()
        .bg(rgb(WHITE))
}
impl Render for Nocturne {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = col()
            .size_full()
            .bg(rgb(BLACK))
            .text_color(rgb(WHITE))
            .font_family(SANS)
            .text_size(px(15.))
            .track_focus(&self.input)
            .on_key_down(cx.listener(Self::key))
            .on_drop(cx.listener(|this, files: &ExternalPaths, _, cx| {
                this.import(files.paths().to_vec(), cx);
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if let Some((bar, _)) = this.drag {
                    this.slide(bar, ev.position.x, ev.pressed_button.is_none());
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseUpEvent, _, cx| {
                    if let Some((bar, _)) = this.drag {
                        this.slide(bar, ev.position.x, true);
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.drag = None;
                    cx.notify();
                }),
            );
        let w = f32::from(window.viewport_size().width);
        let h = f32::from(window.viewport_size().height);
        let left = w * 0.066;
        let small = h < 620.;
        let top = (h * 0.246).max(if small { 130. } else { 158. })
            + if cfg!(target_os = "macos") { 20. } else { 0. };
        let th = ((h - top - if small { 120. } else { 155. }) * 0.86).min(w * 0.36);
        let tw = (th * 1.13).min(w * 0.44);
        let middle = top + th * 0.48;
        if self.immersive {
            root = root.child(self.visual(cx));
        } else {
            root = root
                .child(
                    div()
                        .absolute()
                        .w_full()
                        .h(px(middle))
                        .bg(gradient(BLACK, 0x242424)),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(middle))
                        .w_full()
                        .h(px(th * 0.74))
                        .bg(gradient(0x3c3c3c, BLACK)),
                )
                .child(
                    div()
                        .absolute()
                        .w_full()
                        .top(px(middle - th * 0.87))
                        .h(px(th * 1.25))
                        .opacity(0.4)
                        .child(visual::art(0, self.phase * 0.67, self.beat, Some(top))),
                )
                .child(self.header(window, cx, left, top));
            if self.page == Page::Playing {
                root = root
                    .child(self.deck(window, cx, left, top, tw, th))
                    .child(div().flex_1());
            } else {
                root = root.child(self.list(left, top, cx));
            }
            root = root.child(self.transport(window, cx));
        }
        let message = if self.scanning {
            Some("Reading music…".into())
        } else {
            self.notice.as_ref().map(|(s, _)| s.clone())
        };
        if let Some(message) = message {
            root = root.child(
                row()
                    .absolute()
                    .w_full()
                    .top(px(82.))
                    .justify_center()
                    .child(
                        div()
                            .bg(rgb(OVER))
                            .max_w(relative(0.7))
                            .truncate()
                            .rounded_md()
                            .px_3()
                            .py_2()
                            .child(message),
                    ),
            );
        }
        if cfg!(target_os = "linux")
            && matches!(window.window_decorations(), Decorations::Client { .. })
            && !window.is_maximized()
            && !window.is_fullscreen()
        {
            root = resize_handles(root);
        }
        root
    }
}

fn resize_handles(mut root: Div) -> Div {
    use ResizeEdge::*;
    for (edge, cursor, handle) in [
        (
            Left,
            CursorStyle::ResizeLeftRight,
            div().left_0().h_full().w(px(5.)),
        ),
        (
            Right,
            CursorStyle::ResizeLeftRight,
            div().right_0().h_full().w(px(5.)),
        ),
        (
            Top,
            CursorStyle::ResizeUpDown,
            div().top_0().w_full().h(px(5.)),
        ),
        (
            Bottom,
            CursorStyle::ResizeUpDown,
            div().bottom_0().w_full().h(px(5.)),
        ),
        (
            TopLeft,
            CursorStyle::ResizeUpLeftDownRight,
            div().top_0().left_0().size(px(9.)),
        ),
        (
            TopRight,
            CursorStyle::ResizeUpRightDownLeft,
            div().top_0().right_0().size(px(9.)),
        ),
        (
            BottomLeft,
            CursorStyle::ResizeUpRightDownLeft,
            div().bottom_0().left_0().size(px(9.)),
        ),
        (
            BottomRight,
            CursorStyle::ResizeUpLeftDownRight,
            div().bottom_0().right_0().size(px(9.)),
        ),
    ] {
        root = root.child(handle.absolute().cursor(cursor).on_mouse_down(
            MouseButton::Left,
            move |_, w, cx| {
                cx.stop_propagation();
                w.start_window_resize(edge);
            },
        ));
    }
    root
}
impl Nocturne {
    fn list(&self, left: f32, top: f32, cx: &Context<Self>) -> Div {
        let lib = &self.library;
        let queue = self.page == Page::Queue;
        let browse = self.page == Page::Browse;
        let count = if browse {
            self.entries.len()
        } else if queue {
            lib.order.len()
        } else if !self.query.is_empty() {
            self.matches.len()
        } else {
            lib.tracks.len()
        };
        let mut head = row()
            .h(px(54.))
            .flex_none()
            .px(px(20.))
            .gap(px(12.))
            .bg(gradient(0x2a2a2a, 0x151515));
        if browse {
            head = head
                .child(pill("home", Cmd::Home, cx).child("Home"))
                .child(tool("up", Cmd::Parent, 17., cx))
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .child(self.directory.to_string_lossy().to_string()),
                )
                .child(
                    pill("import", Cmd::Import, cx)
                        .child(icon("plus", 14.))
                        .child("Add this folder"),
                );
        } else {
            head = head.child(mono(13., GREY).child(format!(
                "{count} track{}",
                if count == 1 { "" } else { "s" }
            )));
            if queue {
                head = head
                    .child(div().flex_1())
                    .child(pill("library", Cmd::Page(Page::Library), cx).child("Music Library"));
            } else {
                head = head.child(
                    button("search", Cmd::Search, cx)
                        .flex_1()
                        .min_w_0()
                        .justify_start()
                        .px_3()
                        .gap_2()
                        .h(px(34.))
                        .rounded_md()
                        .bg(rgb(0x101010))
                        .child(icon("search", 16.))
                        .child(
                            div()
                                .truncate()
                                .text_color(rgb(if self.search { WHITE } else { GREY }))
                                .child(if self.search {
                                    format!("{}│", self.query)
                                } else {
                                    "Search library".into()
                                }),
                        ),
                );
                if self.search {
                    head = head.child(tool("close", Cmd::Clear, 14., cx));
                }
                head = head.child(
                    pill("add", Cmd::Page(Page::Browse), cx)
                        .child(icon("plus", 14.))
                        .child("Add Music"),
                );
            }
        }
        let mut panel = col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .mx(px(left))
            .mt(px(top + 24. * self.entering))
            .mb(px(15.))
            .opacity(1. - self.entering)
            .bg(rgb(0x090909))
            .border_1()
            .border_color(rgb(0x3a3a3a))
            .rounded(px(6.))
            .child(head);
        if count == 0 {
            panel = panel.child(row().flex_1().justify_center().text_color(rgb(GREY)).child(
                if browse {
                    "No music here. Open another folder or drop audio files into the window."
                } else {
                    "No tracks found."
                },
            ));
        } else {
            panel = panel.child(
                uniform_list(
                    "tracks",
                    count,
                    cx.processor(move |this, range: std::ops::Range<usize>, window, cx| {
                        range
                            .map(|i| {
                                let base = row()
                                    .id(("entry", i))
                                    .w_full()
                                    .h(px(58.))
                                    .px(px(20.))
                                    .gap(px(16.))
                                    .cursor_pointer()
                                    .border_b_1()
                                    .border_color(rgb(0x212121))
                                    .hover(|el| el.bg(rgb(0x222222)));
                                if browse {
                                    let (path, is_dir) = &this.entries[i];
                                    return base
                                        .child(icon(if *is_dir { "folder" } else { "music" }, 18.))
                                        .child(
                                            div().flex_1().truncate().child(
                                                path.file_name()
                                                    .unwrap_or_default()
                                                    .to_string_lossy()
                                                    .to_string(),
                                            ),
                                        )
                                        .child(icon(if *is_dir { "right" } else { "plus" }, 16.))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.command(Cmd::Browse(i), cx)
                                        }));
                                }
                                let lib = &this.library;
                                let id = if queue {
                                    lib.order[i]
                                } else if !this.query.is_empty() {
                                    this.matches[i]
                                } else {
                                    i
                                };
                                let t = &lib.tracks[id];
                                let selected = id == lib.current();
                                let thumbnail = match this.covers.get(t, window, cx) {
                                    cover::Display::Picture(cover) => img(cover.image)
                                        .size(px(42.))
                                        .object_fit(ObjectFit::Cover)
                                        .rounded(px(3.))
                                        .into_any_element(),
                                    _ => row()
                                        .size(px(42.))
                                        .justify_center()
                                        .rounded(px(3.))
                                        .bg(rgb(OVER))
                                        .child(icon("music", 18.))
                                        .into_any_element(),
                                };
                                let mut line = base
                                    .when(selected, |d| d.bg(gradient(0x222222, 0x131313)))
                                    .child(
                                        row()
                                            .w(px(32.))
                                            .when(selected, |d| d.child(icon("waves", 19.)))
                                            .when(!selected, |d| {
                                                d.child(
                                                    mono(13., DIM).child(format!("{:02}", i + 1)),
                                                )
                                            }),
                                    )
                                    .child(thumbnail)
                                    .child(
                                        col()
                                            .flex_1()
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .truncate()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_size(px(17.))
                                                    .child(t.title.clone()),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_color(rgb(GREY))
                                                    .text_size(px(13.))
                                                    .child(t.artist.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w(relative(0.24))
                                            .truncate()
                                            .text_color(rgb(GREY))
                                            .child(t.album.clone()),
                                    )
                                    .child(mono(12., DIM).w(px(40.)).child(t.format.clone()))
                                    .child(mono(13., GREY).child(stamp(t.duration)));
                                line = line.child(
                                    row()
                                        .w(px(if queue { 36. } else { 115. }))
                                        .justify_end()
                                        .when(!selected, |d| {
                                            d.child(
                                                button(
                                                    ("edit", i),
                                                    Cmd::Edit(if queue { i } else { id }),
                                                    cx,
                                                )
                                                .h(px(32.))
                                                .px_2()
                                                .rounded_md()
                                                .text_size(px(13.))
                                                .text_color(rgb(GREY))
                                                .when(queue, |d| d.child(icon("close", 16.)))
                                                .when(!queue, |d| d.child("Play next")),
                                            )
                                        })
                                        .when(!queue && t.path.is_some(), |d| {
                                            d.child(
                                                button(("forget", i), Cmd::Forget(id), cx)
                                                    .size(px(30.))
                                                    .rounded_full()
                                                    .child(icon("minus", 16.))
                                                    .tooltip(hint("Remove from library")),
                                            )
                                        }),
                                );
                                line.on_click(cx.listener(move |this, _, _, cx| {
                                    this.command(Cmd::Choose(id), cx)
                                }))
                            })
                            .collect()
                    }),
                )
                .track_scroll(self.scroll.clone())
                .flex_1()
                .min_h_0(),
            );
        }
        panel
    }
}
struct Tip(&'static str);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(rgb(0x242424))
            .rounded_md()
            .text_color(rgb(WHITE))
            .text_size(px(13.))
            .px_2()
            .py_1()
            .child(self.0)
    }
}
fn hint(text: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyView {
    move |_, cx| cx.new(|_| Tip(text)).into()
}
