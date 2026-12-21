use lofty::{prelude::*, probe::Probe};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use walkdir::WalkDir;

pub static DEMOS: [&[u8]; 5] = [
    include_bytes!("../assets/0.mp3"),
    include_bytes!("../assets/1.mp3"),
    include_bytes!("../assets/2.mp3"),
    include_bytes!("../assets/3.mp3"),
    include_bytes!("../assets/4.mp3"),
];

#[derive(Serialize, Deserialize)]
pub struct Track {
    pub path: Option<PathBuf>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: Duration,
    pub format: String,
    pub rate: u32,
}

impl Track {
    fn read(path: PathBuf) -> Option<Self> {
        let file = Probe::open(&path).ok()?.read().ok()?;
        let tag = file.primary_tag().or_else(|| file.first_tag());
        let properties = file.properties();
        let clean = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let title = tag
            .and_then(|t| t.title())
            .map(|s| clean(&s))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| clean(&path.file_stem().unwrap_or_default().to_string_lossy()));
        Some(Self {
            format: path.extension()?.to_string_lossy().to_ascii_uppercase(),
            title,
            artist: tag
                .and_then(|t| t.artist())
                .map(|s| clean(&s))
                .filter(|s| !s.is_empty())
                .unwrap_or("Unknown artist".into()),
            album: tag
                .and_then(|t| t.album())
                .map(|s| clean(&s))
                .unwrap_or_default(),
            duration: properties.duration(),
            rate: properties.sample_rate().unwrap_or(0),
            path: Some(path),
        })
    }
}

pub fn supported(path: &Path) -> bool {
    matches!(
        path.extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase()
            .as_str(),
        "mp3" | "mp2" | "flac" | "ogg" | "oga" | "wav" | "aif" | "aiff" | "m4a" | "mp4" | "aac"
    )
}

pub fn scan(paths: Vec<PathBuf>, mut seen: HashSet<PathBuf>) -> Vec<Track> {
    let mut tracks = Vec::new();
    for root in paths {
        for entry in WalkDir::new(root).sort_by_file_name().into_iter().flatten() {
            if !entry.file_type().is_file() || !supported(entry.path()) {
                continue;
            }
            let Ok(path) = entry.path().canonicalize() else {
                continue;
            };
            if seen.insert(path.clone())
                && let Some(track) = Track::read(path)
            {
                tracks.push(track);
            }
        }
    }
    tracks
}

#[derive(Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

// Queue entries are indices into tracks. The current item is always in the queue.
#[derive(Serialize, Deserialize)]
pub struct Library {
    pub tracks: Vec<Track>,
    pub order: Vec<usize>,
    pub cursor: usize,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub volume: f32,
    pub scene: usize,
    #[serde(default)]
    pub discord_disabled: bool,
}

impl Default for Library {
    fn default() -> Self {
        let tracks = [
            ("Static Bloom", 76),
            ("Slipstream", 66),
            ("Low Satellite", 89),
            ("Night Current", 60),
            ("Glass Echo", 72),
        ]
        .into_iter()
        .map(|(title, seconds)| Track {
            path: None,
            title: title.into(),
            artist: "Phase Index".into(),
            album: "Slow Orbit".into(),
            format: "MP3".into(),
            rate: 44100,
            duration: Duration::from_secs(seconds),
        })
        .collect();
        Self {
            tracks,
            order: (0..DEMOS.len()).collect(),
            cursor: 0,
            shuffle: false,
            repeat: Repeat::Off,
            volume: 0.72,
            scene: 0,
            discord_disabled: false,
        }
    }
}

impl Library {
    fn file() -> Option<PathBuf> {
        Some(dirs::data_local_dir()?.join("nocturne/library.json"))
    }
    pub fn load() -> Option<Self> {
        let mut lib: Self = serde_json::from_slice(&fs::read(Self::file()?).ok()?).ok()?;
        if lib.cursor >= lib.order.len()
            || lib.order.iter().any(|&i| i >= lib.tracks.len())
            || lib
                .tracks
                .iter()
                .enumerate()
                .any(|(i, t)| t.path.is_none() && i >= DEMOS.len())
        {
            return None;
        }
        // Older libraries stored the format of the previous bundled recordings.
        for track in lib.tracks.iter_mut().filter(|t| t.path.is_none()) {
            track.format = "MP3".into();
        }
        lib.volume = lib.volume.clamp(0., 1.);
        lib.scene %= 3;
        Some(lib)
    }
    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::file().ok_or_else(|| anyhow::anyhow!("No data directory"))?;
        fs::create_dir_all(path.parent().unwrap())?;
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temp, serde_json::to_vec(self)?)?;
        fs::rename(temp, path)?;
        Ok(())
    }
    pub fn current(&self) -> usize {
        self.order[self.cursor]
    }
    pub fn track(&self) -> &Track {
        &self.tracks[self.current()]
    }
    pub fn add(&mut self, tracks: Vec<Track>) {
        if tracks.is_empty() {
            return;
        }
        if self.track().path.is_none() {
            self.tracks.clear();
            self.order.clear();
            self.cursor = 0;
        }
        let start = self.tracks.len();
        self.tracks.extend(tracks);
        self.order.extend(start..self.tracks.len());
        if self.shuffle {
            self.order[self.cursor + 1..].shuffle(&mut rand::rng());
        }
    }
    pub fn toggle_shuffle(&mut self) {
        self.shuffle = !self.shuffle;
        let current = self.current();
        if self.shuffle {
            self.order.swap(0, self.cursor);
            self.order[1..].shuffle(&mut rand::rng());
            self.cursor = 0;
        } else {
            self.order.sort_unstable();
            self.cursor = self.order.iter().position(|&i| i == current).unwrap();
        }
    }
    pub fn next(&mut self, automatic: bool) -> bool {
        if automatic && self.repeat == Repeat::One {
            return true;
        }
        if automatic && self.cursor + 1 == self.order.len() && self.repeat == Repeat::Off {
            return false;
        }
        self.cursor = (self.cursor + 1) % self.order.len();
        true
    }
    pub fn remove(&mut self, index: usize) {
        if index == self.cursor {
            return;
        }
        self.order.remove(index);
        if index < self.cursor {
            self.cursor -= 1;
        }
    }
    pub fn forget(&mut self, id: usize) {
        if self.tracks[id].path.is_none() {
            return;
        }
        self.tracks.remove(id);
        if self.tracks.is_empty() {
            let demo = Self::default();
            self.tracks = demo.tracks;
            self.order = demo.order;
            self.cursor = 0;
            return;
        }
        if let Some(i) = self.order.iter().position(|&n| n == id) {
            self.order.remove(i);
            if i < self.cursor {
                self.cursor -= 1;
            }
        }
        for i in &mut self.order {
            if *i > id {
                *i -= 1;
            }
        }
        if self.order.is_empty() {
            self.order.push(0);
        }
        self.cursor = self.cursor.min(self.order.len() - 1);
    }
    pub fn up_next(&mut self, id: usize) {
        if let Some(i) = self.order.iter().position(|&v| v == id) {
            if i == self.cursor {
                return;
            }
            self.remove(i);
        }
        self.order.insert(self.cursor + 1, id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queue_preserves_selection() {
        let mut lib = Library::default();
        lib.order.truncate(3);
        lib.cursor = 1;
        lib.up_next(0);
        assert_eq!(lib.order, [1, 0, 2]);
        lib.remove(2);
        lib.toggle_shuffle();
        lib.toggle_shuffle();
        assert_eq!(lib.current(), 1);
        assert!(!lib.next(true));
        lib.repeat = Repeat::All;
        assert!(lib.next(true));
        assert_eq!(lib.current(), 0);
        lib.repeat = Repeat::One;
        assert!(lib.next(true));
        assert_eq!(lib.current(), 0);
    }
}

#[cfg(test)]
mod import_tests {
    use super::*;
    #[test]
    fn importing_a_folder_and_file_deduplicates_and_replaces_samples() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let tracks = scan(vec![root.join("1.mp3"), root], HashSet::new());
        assert_eq!(tracks.len(), DEMOS.len());
        assert!(
            tracks
                .iter()
                .all(|t| t.path.is_some() && t.duration.as_secs() > 50)
        );
        let mut lib = Library::default();
        lib.add(tracks);
        assert_eq!(lib.tracks.len(), DEMOS.len());
        assert_eq!(lib.track().title, "1");
        lib.cursor = 1;
        lib.forget(0);
        assert_eq!(lib.track().title, "0");
        while lib.track().path.is_some() {
            lib.forget(lib.current());
        }
        assert_eq!(lib.order.len(), DEMOS.len());
    }
}
