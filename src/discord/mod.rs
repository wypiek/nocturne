mod artwork;
mod ipc;
#[cfg(windows)]
mod pipe;

use crate::library::Library;
use artwork::{Catalog, Overrides, Query};
use ipc::Client;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const APPLICATION_ID: &str = "1584360934338728018";
const LOGO: &str = "nocturne";
const COVERS: &str = "https://raw.githubusercontent.com/wypiek/nocturne/main/docs/covers";

struct Playing {
    tags: Query,
    path: Option<PathBuf>,
    start: u64,
    duration: u64,
    fallback: String,
    lookup: bool,
}

fn label(text: &str) -> String {
    let mut end = text.len().min(128);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

impl Playing {
    fn new(lib: &Library, position: Duration, now: Duration) -> Self {
        let track = lib.track();
        let tags = Query {
            title: label(&track.title),
            artist: label(&track.artist),
            album: label(&track.album),
        };
        Self {
            tags,
            path: track.path.clone(),
            start: now.saturating_sub(position).as_secs(),
            duration: track.duration.as_secs(),
            fallback: if track.path.is_none() {
                format!("{COVERS}/{}.png", lib.current())
            } else {
                format!("{COVERS}/music.png")
            },
            lookup: track.path.is_some()
                && track.artist != "Unknown artist"
                && std::env::var_os("NOCTURNE_COVER_LOOKUP").is_none_or(|v| v != "0"),
        }
    }

    fn activity(&self, cover: &str) -> Value {
        let mut activity = json!({
            "type":2,
            "status_display_type":2,
            "details":self.tags.title,
            "state":self.tags.artist,
            "assets":{
                "large_image":cover,
                "large_text":if self.tags.album.is_empty(){&self.tags.title}else{&self.tags.album},
                "small_image":LOGO,
                "small_text":"Nocturne",
            },
            "timestamps":{"start":self.start},
        });
        if self.duration > 0 {
            activity["timestamps"]["end"] = json!(self.start + self.duration);
        }
        activity
    }
}

// Playback never waits for the Discord socket or for a network request.
#[derive(Default)]
pub struct Presence {
    updates: Option<Sender<Option<Playing>>>,
}

impl Presence {
    pub fn update(&mut self, lib: &Library, position: Duration) {
        if lib.discord_disabled {
            self.clear();
            return;
        }
        let tx = self.updates.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel();
            thread::spawn(move || worker(rx));
            tx
        });
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let _ = tx.send(Some(Playing::new(lib, position, now)));
    }
    pub fn clear(&self) {
        if let Some(tx) = &self.updates {
            let _ = tx.send(None);
        }
    }
}

fn worker(rx: Receiver<Option<Playing>>) {
    let mut current: Option<Playing> = None;
    let mut catalog = Catalog::default();
    let covers = Overrides::load();
    let mut client: Option<Client> = None;
    let mut last_attempt = None::<Instant>;
    let mut published = None;
    loop {
        let delay = if current.is_none() {
            Duration::from_secs(60)
        } else {
            Duration::from_millis(250)
        };
        match rx.recv_timeout(delay) {
            Ok(mut update) => {
                // Only the last state matters if several skips or seeks arrived together.
                while let Ok(next) = rx.try_recv() {
                    update = next;
                }
                current = update;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if let Some(mut rpc) = client {
                    let _ = rpc.publish(Value::Null);
                }
                return;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        let Some(song) = &current else {
            if let Some(mut rpc) = client.take() {
                let _ = rpc.publish(Value::Null);
            }
            published = None;
            last_attempt = None;
            continue;
        };
        if client.is_none() && last_attempt.is_none_or(|t| t.elapsed() >= Duration::from_secs(5)) {
            last_attempt = Some(Instant::now());
            client = Client::connect();
            // Process a pause, opt-out or skip received during the handshake first.
            continue;
        }
        let Some(rpc) = &mut client else { continue };
        if rpc.poll().is_err() {
            client = None;
            published = None;
            continue;
        }
        let cover = song
            .path
            .as_deref()
            .and_then(|path| covers.get(path))
            .or_else(|| {
                if song.lookup {
                    catalog.cover(&song.tags)
                } else {
                    None
                }
            })
            .unwrap_or(&song.fallback);
        let activity = song.activity(cover);
        if published.as_ref() != Some(&activity) {
            if rpc.publish(activity.clone()).is_ok() {
                published = Some(activity);
            } else {
                published = None;
                client = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listening_activity_uses_song_clock_and_nocturne_badge() {
        let lib = Library::default();
        let song = Playing::new(&lib, Duration::from_secs(25), Duration::from_secs(1000));
        assert!(!song.lookup);
        assert!(song.fallback.ends_with("/0.png"));
        let activity = song.activity("https://example.com/song.jpg");
        assert_eq!(activity["details"], "Static Bloom");
        assert_eq!(activity["state"], "Phase Index");
        assert_eq!(activity["type"], 2);
        assert_eq!(
            activity["assets"],
            json!({
                "large_image":"https://example.com/song.jpg",
                "large_text":"Slow Orbit",
                "small_image":"nocturne",
                "small_text":"Nocturne"
            })
        );
        assert_eq!(activity["timestamps"], json!({"start":975,"end":1051}));
    }

    #[test]
    fn old_libraries_load_and_can_disable_sharing() {
        let mut json = serde_json::to_value(Library::default()).unwrap();
        json.as_object_mut().unwrap().remove("discord_disabled");
        let mut lib: Library = serde_json::from_value(json).unwrap();
        assert!(!lib.discord_disabled);
        lib.discord_disabled = true;
        let mut rpc = Presence::default();
        rpc.update(&lib, Duration::ZERO);
        assert!(rpc.updates.is_none());
    }

    #[test]
    fn truncate_long_metadata_on_character_boundaries() {
        assert_eq!(label(&"🎵".repeat(34)), "🎵".repeat(32));
        assert_eq!(label(&"猫".repeat(44)), "猫".repeat(42));
    }
}
