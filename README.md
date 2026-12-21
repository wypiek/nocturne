# Nocturne

A local music player in Rust and GPUI, styled after the 2008 Xbox 360 NXE dashboard. Browse your own cover art, play local files offline, or switch to a full-screen ASCII visualizer. The five original instrumentals bundled with Nocturne are coverless MP3s.

![Nocturne playing Static Bloom on the Linux desktop](docs/dashboard.png)

## Start listening

Press **Space** to play. Click a cover to bring it forward and start that track. Use the stacked menu at the upper left to change sections. Select **Visualizer** for a full-window animation. Click the scene name to cycle through Drift, Orbit and Pulse.

Open **Add Music**, click a file, or navigate to a directory and choose **Add this folder**. You can also drop files or folders onto the window, or pass paths on the command line. Adding a folder searches its subdirectories. The first successful import replaces the demo selection. Removing the last local track restores it.

- In **Music Library**, click a track to play it. **Play next** moves it directly after the current track. The minus button forgets a library entry and leaves the original file alone.
- In **Play Queue**, × takes a track out of the queue. It remains in the library. Shuffle brings the current selection to the front and randomizes the rest. Turning it off restores library order.
- Drag the timeline to seek. Click the speaker to mute. Repeat cycles through off, all, and one. A small dot marks an enabled mode.
- Common formats include MP3, FLAC, WAV, Ogg Vorbis and compatible M4A files. Actual support depends on the container, codec, and available tags. Protected files are unsupported.

## Cover art

Now Playing, Music Library and Play Queue use embedded artwork, preferring the front cover. If there’s no readable picture, Nocturne looks beside the audio file for an image with the same base name, then checks `cover`, `folder`, `front` and `album` in order. Names are case-insensitive. JPEG, PNG, GIF and WebP files are supported.

Only an MP3 with no usable artwork gets an animated 3D ASCII cover in Now Playing. The shape rotates and reacts to the audio level. Other tracks without artwork get a static music note. The animated dashboard background and full-screen visualizer work with every format.

![An imported library with an embedded MP3 cover, animated MP3 fallback and FLAC folder artwork](docs/cover-art.png)

## Discord Rich Presence

With the Discord desktop app open, start a track to share **Listening to Nocturne**. Sharing is on by default. Press **D** to switch it off or back on. Nocturne remembers your choice. Discord’s Activity Privacy settings control who can see it.

- The activity shows the title, artist and playback timer. Hover over the large cover for the album name. The small badge is the `nocturne` asset from application `1584360934338728018`. No bot token or separate login is needed.
- Pausing, stopping or disabling sharing clears the activity. Nocturne reconnects if Discord starts later. Playback works with Discord closed.
- Discord needs a public image URL. While connected, Nocturne looks up the current artist and title with Apple’s iTunes Search API, compares artist, song and album tags and caches the result. A missing title can fall back to the filename. Set `NOCTURNE_COVER_LOOKUP=0` before launch to skip Apple lookups.
- Nocturne never uploads your audio, embedded pictures or folder art. A catalog image can differ from a local edition. If no public cover is available, Discord shows a music note. The five bundled tracks use stills of their own ASCII covers.

### Custom Discord artwork

For an exact match, put a public HTTPS image URL for the track or its album folder in `covers.json` next to `library.json` (see [Local data](#local-data-and-development)), then restart Nocturne. Use full paths as recorded in your library. The track entry takes priority over its folder. Either entry skips the Apple lookup. Only use URLs you want to share publicly.

```json
{
  "/home/lee/Music/Orbit": "https://example.org/album.jpg",
  "/home/lee/Music/Orbit/01.mp3": "https://example.org/single.jpg"
}
```

## Linux

For the prebuilt x86-64 archive, unpack it and run `./nocturne`. It was built on Debian 13 and requires glibc 2.39 or newer. You need a graphical desktop with Vulkan support, ALSA output (including PipeWire or PulseAudio through ALSA), libxcb, libxkbcommon and libxkbcommon-x11. Use a source build if your distribution ships an older glibc.

For a source build, install current stable Rust with rustup. On Debian or Ubuntu, install the development packages and run the following from the source directory.

```sh
sudo apt install build-essential pkg-config libasound2-dev libxkbcommon-dev \
    libxkbcommon-x11-dev libxcb1-dev libxcb-xkb-dev libwayland-dev \
    libfontconfig1-dev libvulkan1
cargo build --release --locked
./target/release/nocturne "$HOME/Music"
```

Omit the Music path to start with the demo selection. GPUI supports X11 and Wayland. Systems without a working Vulkan driver may need the appropriate GPU vendor driver or Mesa Vulkan drivers.

## macOS

Install current stable Rust and Xcode. Select Xcode as your active developer directory and check that `xcrun -sdk macosx metal -v` finds the Metal compiler. On versions of Xcode that distribute it separately, use `xcodebuild -downloadComponent MetalToolchain`.

```sh
./package-macos.sh
open target/release/Nocturne.app
```

The script builds for the Mac running it and creates a local, ad-hoc signed app you can copy to Applications. To run directly from a terminal, use `cargo run --release --locked`.

## Controls

| Key | Action |
| --- | --- |
| Space | Play or pause |
| ↑ / ↓ | Switch dashboard sections |
| ← / → | Previous or next track |
| Shift + ← / → | Seek five seconds |
| Shift + ↑ / ↓ | Adjust volume |
| S / R / M | Shuffle, repeat, mute |
| D | Toggle Discord Rich Presence |
| 1 / 2 / 3 | Now Playing, Music Library, Play Queue |
| Ctrl or Cmd + O | Add Music |
| / or Ctrl or Cmd + F | Search title, artist or album. Enter plays the first result |
| F | Toggle the visualizer from Now Playing |
| V | Open the visualizer or cycle scenes |
| Esc | Leave search or return to the dashboard |
| Ctrl or Cmd + Q | Quit |

## Local data and development

The app keeps the library index, queue, selection, volume, repeat, shuffle, Discord preference and last scene in a local JSON file. It references the original paths. If you move a file, remove the old entry and import the new location. On Linux the file lives under `$XDG_DATA_HOME/nocturne/library.json`, normally `~/.local/share/nocturne/library.json`. On macOS it lives under `~/Library/Application Support/nocturne/library.json`. Local playback requires no account or internet connection.

```sh
cargo test --locked
cargo test --locked audio_device -- --ignored
```

The second command plays a short audio sample and needs a working output device. Keep Cargo.lock with the project. GPUI 0.2.2 pulls in xattr 0.2, which needs the older libc ENOATTR alias.

## Credits

The visual reference is the NXE section of [The Verge’s Xbox dashboard history](https://www.theverge.com/2020/2/26/21152674/xbox-design-history-360-one-series-x-console-dashboard). All interface artwork and music were made for this player. The included Space Grotesk static instances and IBM Plex Mono are distributed under their SIL Open Font Licenses in `assets`.
