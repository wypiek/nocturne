#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod audio;
mod cover;
mod discord;
mod icons;
mod library;
mod reflection;
mod sculpture;
mod ui;
mod visual;

use audio::Player;
use gpui::{prelude::*, *};
use library::{Library, Repeat};
use std::{
    borrow::Cow,
    path::PathBuf,
    time::{Duration, Instant},
};

const MONO: &str = "IBM Plex Mono";
const SANS: &str = "Space Grotesk";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Playing,
    Browse,
    Queue,
    Library,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Bar {
    Time,
    Volume,
}
#[derive(Clone, Copy)]
enum Cmd {
    Page(Page),
    Toggle,
    Discord,
    Next,
    Prev,
    Shuffle,
    Repeat,
    Mute,
    Scene,
    Focus,
    Choose(usize),
    Edit(usize),
    Forget(usize),
    Browse(usize),
    Parent,
    Import,
    Home,
    Search,
    Clear,
}

struct Nocturne {
    input: FocusHandle,
    library: Library,
    audio: Player,
    covers: cover::Cache,
    page: Page,
    immersive: bool,

    motion: f32,
    entering: f32,
    phase: f32,
    beat: f32,
    notice: Option<(String, Instant)>,
    directory: PathBuf,
    entries: Vec<(PathBuf, bool)>,
    scanning: bool,
    search: bool,
    query: String,
    matches: Vec<usize>,
    scroll: UniformListScrollHandle,
    drag: Option<(Bar, f32)>,
    bars: [std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>; 2],
}

impl Nocturne {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.focus_handle();
        input.focus(window);
        let library = Library::load().unwrap_or_default();
        let mut this = Self {
            input,
            library,
            audio: Player::default(),
            covers: cover::Cache::default(),
            page: Page::Playing,
            immersive: false,
            motion: 0.,
            entering: 0.,
            phase: 0.,
            beat: 0.,
            notice: None,
            directory: dirs::audio_dir()
                .filter(|p| p.is_dir())
                .or_else(dirs::home_dir)
                .unwrap_or("/".into()),
            entries: vec![],
            scanning: false,
            search: false,
            query: String::new(),
            matches: vec![],
            scroll: UniformListScrollHandle::new(),
            drag: None,
            bars: Default::default(),
        };
        cx.on_app_quit(|this, _| {
            if let Err(e) = this.library.save() {
                eprintln!("Could not save library: {e}");
            }
            async {}
        })
        .detach();
        let paths = std::env::args_os()
            .skip(1)
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        if !paths.is_empty() {
            this.import(paths, cx);
        }
        cx.spawn(async move |view, cx| {
            let mut last = Instant::now();
            let mut interval = 33;
            loop {
                Timer::after(Duration::from_millis(interval)).await;
                let now = Instant::now();
                let dt = now.duration_since(last).as_secs_f32().min(0.25);
                last = now;
                if view
                    .update(cx, |this, cx| {
                        if this.audio.ended() {
                            this.audio.stop();
                            if this.library.next(true) {
                                if this.library.repeat != Repeat::One
                                    && this.library.order.len() > 1
                                {
                                    this.motion = 1.;
                                }
                                this.play();
                            }
                            cx.notify();
                        }
                        if this.notice.as_ref().is_some_and(|(_, when)| now > *when) {
                            this.notice = None;
                            cx.notify();
                        }
                        let stage = this.page == Page::Playing;
                        this.audio.check_playback_started(&this.library);
                        let playing = this.audio.playing();
                        this.phase += dt * if playing { 1. } else { 0.25 };
                        this.beat += (this.audio.level() - this.beat) * (dt * 9.).min(1.);
                        let moving = this.motion.abs() + this.entering > 0.;
                        this.motion = decay(this.motion, dt);
                        this.entering = decay(this.entering, dt);
                        interval = if moving {
                            20
                        } else if stage {
                            if playing { 33 } else { 65 }
                        } else {
                            125
                        };
                        if playing || stage || moving {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        this
    }

    fn inform(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now() + Duration::from_secs(4)));
    }
    fn check(&mut self, result: anyhow::Result<()>) {
        if let Err(e) = result {
            self.inform(format!("{e:#}"));
        }
    }
    fn play(&mut self) {
        let res = self.audio.start(&self.library, false);
        self.check(res);
    }
    fn seek(&mut self, pos: Duration) {
        let res = self.audio.seek(&self.library, pos);
        self.check(res);
    }
    fn volume(&mut self, v: f32) {
        self.audio.muted = false;
        self.library.volume = v.clamp(0., 1.);
        self.audio.volume(self.library.volume);
    }
    fn slide(&mut self, bar: Bar, x: Pixels, finish: bool) {
        let bounds = self.bars[bar as usize].get();
        let value = ((x - bounds.origin.x) / bounds.size.width).clamp(0., 1.);
        self.drag = (!finish).then_some((bar, value));
        if bar == Bar::Volume {
            self.volume(value)
        } else if finish {
            self.seek(self.library.track().duration.mul_f32(value));
        }
    }
    fn page(&mut self, page: Page) {
        if self.page != page {
            self.entering = 1.;
            self.motion = 0.;
        }
        self.drag = None;
        self.page = page;
        self.immersive = false;
        self.query.clear();
        self.search = false;
        self.scroll = UniformListScrollHandle::new();
        if page == Page::Queue {
            self.scroll
                .scroll_to_item(self.library.cursor, ScrollStrategy::Center);
        }
        if page == Page::Browse {
            self.folder(self.directory.clone());
        }
    }
    fn folder(&mut self, path: PathBuf) {
        let Ok(entries) = path.read_dir() else {
            self.inform("Cannot open this folder");
            return;
        };
        self.directory = path;
        self.entries = entries
            .flatten()
            .filter_map(|e| {
                if e.file_name().to_string_lossy().starts_with('.') {
                    return None;
                }
                let p = e.path();
                let dir = p.is_dir();
                (dir || library::supported(&p)).then_some((p, dir))
            })
            .collect();
        self.entries.sort_by_cached_key(|(p, dir)| {
            (!dir, p.file_name().unwrap_or_default().to_ascii_lowercase())
        });
        self.scroll = UniformListScrollHandle::new();
    }
    fn import(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if self.scanning {
            self.inform("An import is already in progress");
            return;
        }
        self.scanning = true;
        let seen = self
            .library
            .tracks
            .iter()
            .filter_map(|t| t.path.clone())
            .collect();
        let scan = cx.background_spawn(async move { library::scan(paths, seen) });
        cx.spawn(async move |view, cx| {
            let tracks = scan.await;
            let _ = view.update(cx, |this, cx| {
                this.scanning = false;
                if tracks.is_empty() {
                    this.inform("No new supported tracks found");
                } else {
                    let n = tracks.len();
                    if this.library.track().path.is_none() {
                        this.audio.stop();
                    }
                    this.library.add(tracks);
                    this.page(Page::Library);
                    this.inform(format!("Added {n} track{}", if n > 1 { "s" } else { "" }));
                    let res = this.library.save();
                    this.check(res);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn command(&mut self, cmd: Cmd, cx: &mut Context<Self>) {
        if matches!(cmd, Cmd::Toggle | Cmd::Next | Cmd::Prev | Cmd::Choose(_)) {
            self.notice = None;
        }
        let lib = &mut self.library;
        match cmd {
            Cmd::Page(p) => self.page(p),
            Cmd::Toggle => {
                let res = self.audio.toggle(lib);
                self.check(res);
            }
            Cmd::Next => {
                if lib.order.len() > 1 {
                    self.motion = 1.;
                }
                lib.next(false);
                self.play();
            }
            Cmd::Prev => {
                if lib.order.len() == 1 {
                    self.seek(Duration::ZERO)
                } else {
                    self.motion = -1.;
                    lib.cursor = (lib.cursor + lib.order.len() - 1) % lib.order.len();
                    self.play();
                }
            }
            Cmd::Shuffle => lib.toggle_shuffle(),
            Cmd::Repeat => {
                lib.repeat = match lib.repeat {
                    Repeat::Off => Repeat::All,
                    Repeat::All => Repeat::One,
                    Repeat::One => Repeat::Off,
                }
            }
            Cmd::Discord => {
                lib.discord_disabled = !lib.discord_disabled;
                self.audio.sync_presence(lib);
                let message = if lib.discord_disabled {
                    "Discord Rich Presence off"
                } else {
                    "Discord Rich Presence on"
                };
                let save = lib.save();
                self.inform(message);
                self.check(save);
            }
            Cmd::Mute => {
                self.audio.muted = !self.audio.muted;
                self.audio.volume(lib.volume);
            }
            Cmd::Scene => {
                if self.immersive {
                    lib.scene = (lib.scene + 1) % visual::SCENES.len();
                } else {
                    self.page(Page::Playing);
                    self.immersive = true;
                }
            }
            Cmd::Focus => {
                let show = !self.immersive;
                self.page(Page::Playing);
                self.immersive = show;
            }
            Cmd::Choose(id) => {
                if let Some(i) = lib.order.iter().position(|&i| i == id) {
                    self.motion =
                        ((i + lib.order.len() - lib.cursor) % lib.order.len()).min(4) as f32;
                    lib.cursor = i;
                } else {
                    lib.up_next(id);
                    lib.cursor += 1;
                }
                self.play();
                self.page(Page::Playing);
            }
            Cmd::Edit(i) => {
                if self.page == Page::Queue {
                    lib.remove(i);
                } else {
                    lib.up_next(i);
                    self.inform("Queued to play next");
                }
            }
            Cmd::Forget(id) => {
                if id == lib.current() {
                    self.audio.stop();
                }
                lib.forget(id);
                self.page(Page::Library);
                self.inform("Removed from library. File kept on disk.");
            }
            Cmd::Parent => {
                if let Some(p) = self.directory.parent() {
                    self.folder(p.to_owned());
                }
            }
            Cmd::Home => {
                if let Some(p) = dirs::home_dir() {
                    self.folder(p);
                }
            }
            Cmd::Browse(i) => {
                let (p, dir) = self.entries[i].clone();
                if dir {
                    self.folder(p);
                } else {
                    self.import(vec![p], cx);
                }
            }
            Cmd::Import => self.import(vec![self.directory.clone()], cx),
            Cmd::Search => {
                self.search = true;
            }
            Cmd::Clear => {
                self.query.clear();
                self.matches.clear();
                self.search = false;
            }
        }
        cx.notify();
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let cmd = key.modifiers.platform || key.modifiers.control;
        if cmd && matches!(key.key.as_str(), "q" | "w") {
            window.remove_window();
            return;
        }
        if cmd && key.key == "o" {
            self.command(Cmd::Page(Page::Browse), cx);
            return;
        }
        if cmd && key.key == "f" {
            self.page(Page::Library);
            self.command(Cmd::Search, cx);
            return;
        }
        if self.search {
            match key.key.as_str() {
                "escape" => self.command(Cmd::Clear, cx),
                "backspace" => {
                    self.query.pop();
                }
                "enter" => {
                    if self.query.is_empty() {
                        self.command(Cmd::Choose(0), cx);
                    } else if let Some(&id) = self.matches.first() {
                        self.command(Cmd::Choose(id), cx);
                    }
                    return;
                }
                "space" => self.query.push(' '),
                _ => {
                    if !cmd && let Some(s) = &key.key_char {
                        self.query.push_str(s)
                    }
                }
            }
            let q = self.query.to_lowercase();
            self.matches = self
                .library
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    format!("{} {} {}", t.title, t.artist, t.album)
                        .to_lowercase()
                        .contains(&q)
                })
                .map(|(i, _)| i)
                .collect();
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
            cx.notify();
            return;
        }
        let action = match key.key.as_str() {
            "space" => Cmd::Toggle,
            "right" if !key.modifiers.shift => Cmd::Next,
            "left" if !key.modifiers.shift => Cmd::Prev,
            "left" | "right" => {
                let pos =
                    self.audio.position().as_secs_f64() + if key.key == "right" { 5. } else { -5. };
                self.seek(Duration::from_secs_f64(pos.max(0.)));
                cx.notify();
                return;
            }
            "up" | "down" if !key.modifiers.shift && !self.immersive => {
                let delta = if key.key == "up" { 3 } else { 1 };
                Cmd::Page(PAGES[(self.page as usize + delta) % 4])
            }
            "up" | "down" => {
                self.volume(self.library.volume + if key.key == "up" { 0.05 } else { -0.05 });
                cx.notify();
                return;
            }
            "s" => Cmd::Shuffle,
            "r" => Cmd::Repeat,
            "m" => Cmd::Mute,
            "d" if !cmd && !event.is_held => Cmd::Discord,
            "v" => Cmd::Scene,
            "f" if self.page == Page::Playing => Cmd::Focus,
            "escape" | "1" => Cmd::Page(Page::Playing),
            "2" => Cmd::Page(Page::Library),
            "3" => Cmd::Page(Page::Queue),
            "/" => {
                self.page(Page::Library);
                Cmd::Search
            }
            _ => return,
        };
        self.command(action, cx);
    }
}

impl Drop for Nocturne {
    fn drop(&mut self) {
        if let Err(e) = self.library.save() {
            eprintln!("Could not save library: {e}");
        }
    }
}

const PAGES: [Page; 4] = [Page::Playing, Page::Browse, Page::Queue, Page::Library];
fn decay(x: f32, dt: f32) -> f32 {
    let y = x * (-11. * dt).exp();
    if y.abs() < 0.01 { 0. } else { y }
}

#[cfg(target_os = "macos")]
actions!(nocturne, [Quit]);

fn main() {
    Application::new().with_assets(icons::Icons).run(|cx| {
        cx.text_system()
            .add_fonts(vec![
                Cow::Borrowed(include_bytes!("../assets/PlexMono.ttf")),
                Cow::Borrowed(include_bytes!("../assets/Space-400.ttf")),
                Cow::Borrowed(include_bytes!("../assets/Space-500.ttf")),
                Cow::Borrowed(include_bytes!("../assets/Space-700.ttf")),
            ])
            .expect("Could not register fonts");
        #[cfg(target_os = "macos")]
        {
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
            cx.set_menus(vec![Menu {
                name: "Nocturne".into(),
                items: vec![MenuItem::action("Quit Nocturne", Quit)],
            }]);
        }
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1120.), px(744.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(720.), px(510.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Nocturne".into()),
                    appears_transparent: !cfg!(windows),
                    traffic_light_position: Some(point(px(18.), px(29.))),
                }),
                window_decorations: Some(WindowDecorations::Client),
                app_id: Some("Nocturne".into()),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Nocturne::new(window, cx)),
        )
        .expect("Could not open Nocturne");
        cx.activate(true);
    });
}
