use gpui::{App, Asset, RenderImage, Window};
use image::{DynamicImage, Frame, ImageReader, Limits};
use lofty::{picture::PictureType, prelude::*, probe::Probe};
use std::{
    collections::VecDeque,
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::library::Track;

const MAX_BYTES: u64 = 24 * 1024 * 1024;

fn decode(data: &[u8]) -> Option<DynamicImage> {
    if data.len() as u64 > MAX_BYTES {
        return None;
    }
    let mut image = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    image.limits(limits);
    image.decode().ok()
}

fn embedded(path: &Path) -> Option<DynamicImage> {
    let file = Probe::open(path).ok()?.read().ok()?;
    let mut images = file
        .tags()
        .iter()
        .flat_map(|t| t.pictures())
        .collect::<Vec<_>>();
    images.sort_by_key(|pic| pic.pic_type() != PictureType::CoverFront);
    images.into_iter().find_map(|p| decode(p.data()))
}

fn sidecar(path: &Path) -> Option<DynamicImage> {
    let stem = path.file_stem()?.to_string_lossy().to_lowercase();
    let mut files = fs::read_dir(path.parent()?)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let p = entry.path();
            if !matches!(
                p.extension()?.to_str()?.to_ascii_lowercase().as_str(),
                "jpeg" | "jpg" | "png" | "webp" | "gif"
            ) {
                return None;
            }
            let name = p.file_stem()?.to_str()?.to_lowercase();
            let rank = [stem.as_str(), "cover", "folder", "front", "album"]
                .iter()
                .position(|&n| n == name)?;
            Some((rank, p))
        })
        .collect::<Vec<_>>();
    files.sort();
    files.into_iter().find_map(|(_, p)| {
        if !p.is_file() {
            return None;
        }
        let mut data = Vec::new();
        fs::File::open(p)
            .ok()?
            .take(MAX_BYTES + 1)
            .read_to_end(&mut data)
            .ok()?;
        decode(&data)
    })
}

#[derive(Clone)]
pub struct Cover {
    pub image: Arc<RenderImage>,
    pub backdrop: Arc<RenderImage>,
}

struct Artwork;
impl Asset for Artwork {
    type Source = PathBuf;
    type Output = Option<Cover>;

    fn load(path: PathBuf, _: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        load_cover(path)
    }
}

async fn load_cover(path: PathBuf) -> Option<Cover> {
    let photo = embedded(&path).or_else(|| sidecar(&path))?;
    let photo = if photo.width().max(photo.height()) > 640 {
        photo.thumbnail(640, 640)
    } else {
        photo
    };
    // Extend the palette into the wide tile without cropping the sleeve.
    let backdrop = photo.thumbnail_exact(32, 32).blur(4.);
    Some(Cover {
        image: texture(photo),
        backdrop: texture(backdrop),
    })
}

fn texture(photo: DynamicImage) -> Arc<RenderImage> {
    let mut pixels = photo.into_rgba8();
    // GPUI textures use BGRA.
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![Frame::new(pixels)]))
}

pub enum Display {
    Picture(Cover),
    Animation,
    Placeholder,
}

// GPUI loads each visible cover in the background. Limit both the number of
// retained jobs and the GPU textures when scrolling through large libraries.
#[derive(Default)]
pub struct Cache(VecDeque<(PathBuf, Option<Cover>)>);
impl Cache {
    pub fn get(&mut self, track: &Track, window: &mut Window, cx: &mut App) -> Display {
        // Bundled MP3s are known to have no embedded or folder artwork.
        let Some(source) = &track.path else {
            return fallback(&track.format);
        };
        if let Some(i) = self.0.iter().position(|(key, _)| key == source) {
            self.0.remove(i);
        }
        let loaded = window.use_asset::<Artwork>(source, cx);
        self.0
            .push_front((source.clone(), loaded.clone().flatten()));
        if self.0.len() > 40
            && let Some((key, image)) = self.0.pop_back()
        {
            cx.remove_asset::<Artwork>(&key);
            if let Some(cover) = image {
                let _ = window.drop_image(cover.image);
                let _ = window.drop_image(cover.backdrop);
            }
        }
        match loaded {
            Some(Some(image)) => Display::Picture(image),
            Some(None) => fallback(&track.format),
            None => Display::Placeholder,
        }
    }
}

fn fallback(format: &str) -> Display {
    if format.eq_ignore_ascii_case("mp3") {
        Display::Animation
    } else {
        Display::Placeholder
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lofty::{
        config::WriteOptions,
        picture::{MimeType, Picture},
        tag::{Tag, TagType},
    };

    #[test]
    fn only_a_coverless_mp3_animates() {
        for format in ["MP3", "mp3"] {
            assert!(matches!(fallback(format), Display::Animation));
        }
        for format in ["FLAC", "OGG", "AAC", "MP4", "MP2", "WAV", "M4A", "AIFF"] {
            assert!(matches!(fallback(format), Display::Placeholder));
        }
    }

    fn png(width: u32) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(width, 10)
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();
        buf.into_inner()
    }

    #[test]
    fn embedded_front_cover_precedes_other_embedded_images() {
        let root = tempfile::tempdir().unwrap();
        let track = root.path().join("Track.mp3");
        fs::write(&track, crate::library::DEMOS[0]).unwrap();
        assert!(embedded(&track).is_none());
        let mut tag = Tag::new(TagType::Id3v2);
        for (kind, width) in [(PictureType::CoverBack, 15), (PictureType::CoverFront, 20)] {
            tag.push_picture(Picture::new_unchecked(
                kind,
                Some(MimeType::Png),
                None,
                png(width),
            ));
        }
        tag.save_to_path(&track, WriteOptions::default()).unwrap();
        assert_eq!(embedded(&track).unwrap().width(), 20);
    }

    #[test]
    fn sidecar_selection_handles_case_and_skips_broken_art() {
        let root = tempfile::tempdir().unwrap();
        let track = root.path().join("Track.flac");
        let add = |name, width| fs::write(root.path().join(name), png(width)).unwrap();
        add("Unrelated.png", 4);
        assert!(sidecar(&track).is_none());
        add("FolDer.PNG", 8);
        fs::write(root.path().join("cover.jpg"), b"broken").unwrap();
        assert_eq!(sidecar(&track).unwrap().width(), 8);
        add("Cover.png", 16);
        assert_eq!(sidecar(&track).unwrap().width(), 16);
        add("track.png", 24);
        assert_eq!(sidecar(&track).unwrap().width(), 24);
    }
}
