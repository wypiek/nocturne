use crate::library::{DEMOS, Library};
use anyhow::{Context, Result};
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink, Source, source::SeekError};
use std::{
    fs::File,
    io::Cursor,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

type Audio = Box<dyn Source<Item = f32> + Send>;

fn decode(lib: &Library) -> Result<Audio> {
    if let Some(path) = &lib.track().path {
        Ok(Box::new(Decoder::try_from(File::open(path)?)?))
    } else {
        let data = DEMOS[lib.current()];
        Ok(Box::new(
            Decoder::builder()
                .with_data(Cursor::new(data))
                .with_byte_len(data.len() as u64)
                .with_hint("mp3")
                .build()?,
        ))
    }
}

// One atomic write per short window, no locking or allocation in the meter.
struct Meter {
    source: Audio,
    level: Arc<AtomicU32>,
    sum: f32,
    count: usize,
}
impl Iterator for Meter {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let s = self.source.next()?;
        self.sum += s * s;
        self.count += 1;
        if self.count == 1024 {
            self.level
                .store((self.sum / 1024.).sqrt().to_bits(), Ordering::Relaxed);
            self.count = 0;
            self.sum = 0.;
        }
        Some(s)
    }
}
impl Source for Meter {
    fn current_span_len(&self) -> Option<usize> {
        self.source.current_span_len()
    }
    fn channels(&self) -> u16 {
        self.source.channels()
    }
    fn sample_rate(&self) -> u32 {
        self.source.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.source.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.source.try_seek(pos)
    }
}

#[derive(Default)]
pub struct Player {
    sink: Option<Sink>,
    stream: Option<OutputStream>,
    level: Arc<AtomicU32>,
    pub muted: bool,
    presence: crate::discord::Presence,
    awaiting_playback: bool,
}

impl Player {
    pub fn playing(&self) -> bool {
        self.sink
            .as_ref()
            .is_some_and(|s| !s.is_paused() && !s.empty())
    }
    pub fn ended(&self) -> bool {
        self.sink.as_ref().is_some_and(Sink::empty)
    }
    pub fn level(&self) -> f32 {
        if self.playing() {
            (f32::from_bits(self.level.load(Ordering::Relaxed)) * 4.).min(1.)
        } else {
            0.
        }
    }
    pub fn position(&self) -> Duration {
        self.sink.as_ref().map(Sink::get_pos).unwrap_or_default()
    }
    pub fn volume(&self, v: f32) {
        if let Some(s) = &self.sink {
            s.set_volume(if self.muted { 0. } else { v * v });
        }
    }
    pub fn sync_presence(&mut self, lib: &Library) {
        self.awaiting_playback = false;
        if !self.playing() || lib.discord_disabled {
            self.presence.clear();
            return;
        }
        // Some devices fill the initial output buffer, then stall briefly while
        // opening. Wait for continuous playback before setting Discord's clock.
        let position = self.position();
        if position < Duration::from_millis(400).min(lib.track().duration / 2) {
            self.awaiting_playback = true;
        } else {
            self.presence.update(lib, position);
        }
    }
    pub fn check_playback_started(&mut self, lib: &Library) {
        if self.awaiting_playback {
            self.sync_presence(lib);
        }
    }
    pub fn stop(&mut self) {
        self.sink = None;
        self.awaiting_playback = false;
        self.presence.clear();
    }
    pub fn start(&mut self, lib: &Library, paused: bool) -> Result<()> {
        self.sink = None;
        let result = self.load(lib, paused);
        self.sync_presence(lib);
        result
    }
    fn load(&mut self, lib: &Library, paused: bool) -> Result<()> {
        let source = decode(lib).context("Cannot read this track")?;
        if self.stream.is_none() {
            let mut stream =
                OutputStreamBuilder::open_default_stream().context("No audio output available")?;
            stream.log_on_drop(false);
            self.stream = Some(stream);
        }
        let sink = Sink::connect_new(self.stream.as_ref().unwrap().mixer());
        if paused {
            sink.pause();
        }
        self.sink = Some(sink);
        self.volume(lib.volume);
        self.level = Arc::default();
        self.sink.as_ref().unwrap().append(Meter {
            source,
            level: self.level.clone(),
            sum: 0.,
            count: 0,
        });
        Ok(())
    }
    pub fn toggle(&mut self, lib: &Library) -> Result<()> {
        match &self.sink {
            Some(s) if !s.empty() => {
                if s.is_paused() {
                    s.play()
                } else {
                    s.pause()
                }
            }
            _ => return self.start(lib, false),
        }
        self.sync_presence(lib);
        Ok(())
    }
    pub fn seek(&mut self, lib: &Library, pos: Duration) -> Result<()> {
        if self.sink.is_none() || self.ended() {
            self.start(lib, true)?;
        }
        let end = lib
            .track()
            .duration
            .saturating_sub(Duration::from_millis(50));
        self.sink
            .as_ref()
            .unwrap()
            .try_seek(pos.min(end))
            .map_err(|e| anyhow::anyhow!("Cannot seek this track ({e})"))?;
        self.sync_presence(lib);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_music_decodes_and_seeks() {
        let mut lib = Library::default();
        for n in 0..DEMOS.len() {
            lib.cursor = n;
            let mut src = decode(&lib).unwrap();
            assert_eq!(src.sample_rate(), lib.track().rate);
            src.try_seek(Duration::from_secs(8)).unwrap();
            assert!(src.take(44100).any(|s| s.abs() > 0.03));
        }
    }
    #[test]
    #[ignore = "requires audio output"]
    fn audio_device() {
        let lib = Library {
            discord_disabled: true,
            ..Library::default()
        };
        let mut p = Player::default();
        p.start(&lib, false).unwrap();
        std::thread::sleep(Duration::from_millis(480));
        assert!(p.position() > Duration::ZERO && p.level() > 0.);
        p.toggle(&lib).unwrap();
        assert!(!p.playing());
        p.seek(&lib, Duration::from_secs(40)).unwrap();
        p.toggle(&lib).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert!(p.position() >= Duration::from_secs(40));
    }
}
