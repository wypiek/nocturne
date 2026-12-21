use reqwest::{Url, blocking::Client};
use serde::Deserialize;
use std::{
    collections::VecDeque,
    io::Read,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Query {
    pub artist: String,
    pub title: String,
    pub album: String,
}

#[derive(Deserialize)]
struct Search {
    results: Vec<Song>,
}
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Song {
    artist_name: String,
    collection_artist_name: String,
    collection_name: String,
    track_name: String,
    artwork_url100: String,
}

fn normalize(value: &str) -> String {
    value
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn select(query: &Query, search: Search) -> Option<String> {
    let artist = normalize(&query.artist);
    let album = normalize(&query.album);
    let title = normalize(&query.title);
    if artist.is_empty() {
        return None;
    }
    search
        .results
        .into_iter()
        .filter_map(|row| {
            if normalize(&row.artist_name) != artist
                && normalize(&row.collection_artist_name) != artist
            {
                return None;
            }
            let same_album = !album.is_empty() && normalize(&row.collection_name) == album;
            let same_song = !title.is_empty() && normalize(&row.track_name) == title;
            if !same_album && !same_song {
                return None;
            }
            let url = Url::parse(&row.artwork_url100).ok()?;
            if url.scheme() != "https" || !url.host_str()?.ends_with(".mzstatic.com") {
                return None;
            }
            let score = u8::from(same_album) * 2 + u8::from(same_song);
            Some((score, row.artwork_url100.replace("100x100bb", "600x600bb")))
        })
        .max_by_key(|(score, _)| *score)
        .map(|(_, image)| image)
}

fn lookup(query: &Query) -> Option<String> {
    let client = Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .ok()?;
    let term = format!("{} {}", query.artist, query.title);
    let response = client
        .get("https://itunes.apple.com/search")
        .query(&[("term", term.as_str()), ("entity", "song"), ("limit", "10")])
        .send()
        .ok()?
        .error_for_status()
        .ok()?;
    let results = serde_json::from_reader(response.take(512 * 1024)).ok()?;
    select(query, results)
}

// Only one request may be outstanding. Results are keyed by tags, so an old
// result cannot replace the artwork after a skip. Cache misses as well as hits.
#[derive(Default)]
pub(super) struct Catalog {
    cache: VecDeque<(Query, Option<String>)>,
    pending: Option<mpsc::Receiver<(Query, Option<String>)>>,
    last: Option<Instant>,
}

impl Catalog {
    pub fn cover(&mut self, q: &Query) -> Option<&str> {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(result) => {
                    self.pending = None;
                    if self.cache.len() >= 128 {
                        self.cache.pop_front();
                    }
                    self.cache.push_back(result);
                }
                Err(mpsc::TryRecvError::Disconnected) => self.pending = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some((_, url)) = self.cache.iter().find(|(key, _)| key == q) {
            return url.as_deref();
        }
        if self.pending.is_none()
            && self
                .last
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(3))
        {
            let (send, recv) = mpsc::channel();
            let query = q.clone();
            self.pending = Some(recv);
            self.last = Some(Instant::now());
            thread::spawn(move || {
                let url = lookup(&query);
                let _ = send.send((query, url));
            });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_matching_album_and_checks_artist_and_host() {
        let tags = Query {
            title: "Get Lucky".into(),
            artist: "Daft Punk".into(),
            album: "Random Access Memories".into(),
        };
        let search:Search=serde_json::from_str(r#"{"results":[
            {"artistName":"Daft Punk","trackName":"Get Lucky","artworkUrl100":"https://is1.mzstatic.com/single.jpg"},
            {"artistName":"Daft Punk & others","collectionArtistName":"Daft Punk","trackName":"Get Lucky","collectionName":"Random Access Memories","artworkUrl100":"https://is1.mzstatic.com/album/100x100bb.jpg"},
            {"artistName":"Other","trackName":"Get Lucky","collectionName":"Random Access Memories","artworkUrl100":"https://is1.mzstatic.com/other.jpg"},
            {"artistName":"Daft Punk","trackName":"Get Lucky","collectionName":"Random Access Memories","artworkUrl100":"https://invalid.example/other.jpg"}
        ]}"#).unwrap();
        assert_eq!(
            select(&tags, search).unwrap(),
            "https://is1.mzstatic.com/album/600x600bb.jpg"
        );
    }
}
