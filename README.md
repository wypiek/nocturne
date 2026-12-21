# Nocturne

A local music player in Rust and GPUI, styled after the 2008 Xbox 360 NXE dashboard. Browse your own cover art, play local files offline, or switch to a full-screen ASCII visualizer. The five original instrumentals bundled with Nocturne are coverless MP3s.

![Nocturne playing Static Bloom on the Linux desktop](docs/dashboard.png)

## Install

Download the artifact for your system from the latest successful [Windows](https://github.com/wypiek/nocturne/actions/workflows/windows.yml), [macOS](https://github.com/wypiek/nocturne/actions/workflows/macos.yml) or [Linux](https://github.com/wypiek/nocturne/actions/workflows/linux.yml) build. GitHub requires a signed-in account for workflow downloads. Unzip the artifact, then follow the instructions for your system.

| Platform | Installation |
| --- | --- |
| Windows x64 | Run the Setup EXE. The installer adds Nocturne to your Start menu and installs it for your account. |
| macOS on Apple silicon or Intel | Open the universal DMG and drag Nocturne into Applications. |
| Ubuntu or Debian x86-64 | Run `sudo apt install ./nocturne_0.1.0-1_amd64.deb` in the download directory. |
| Fedora x86-64 | Run `sudo dnf install ./nocturne-0.1.0-1.x86_64.rpm` in the download directory. |

The Windows installer is unsigned. The macOS app has an ad hoc signature and has not been notarized by Apple. Your system may warn you when you first open these downloads.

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

## Building on Windows

Install stable Rust with the x64 MSVC toolchain, Visual Studio C++ Build Tools, a Windows SDK containing `fxc.exe` and Inno Setup 6.3 or later. Run `./package-windows.ps1` from PowerShell. It builds a release executable and compiles the installer in `target/release`. To run directly from source, use `cargo run --release --locked`.

## Building on Linux

You need a graphical desktop with Vulkan support and ALSA output. PipeWire or PulseAudio with an ALSA plugin works too.

For a source build, install current stable Rust with rustup. On Debian or Ubuntu, install the development packages and run the following from the source directory.

```sh
sudo apt install build-essential pkg-config libasound2-dev libxkbcommon-dev \
    libxkbcommon-x11-dev libxcb1-dev libxcb-xkb-dev libwayland-dev \
    libfontconfig1-dev libvulkan1
cargo build --release --locked
./target/release/nocturne "$HOME/Music"
```

Omit the Music path to start with the demo selection. GPUI supports X11 and Wayland. Systems without a working Vulkan driver may need the appropriate GPU vendor driver or Mesa Vulkan drivers.

To package a build on Debian or Ubuntu, install `desktop-file-utils`, `imagemagick` and `rpm`, then run `./package-linux.sh`. The script makes a DEB in `target/release` and adds an RPM when `rpmbuild` is available. The minimum glibc version depends on the build host.

## Building on macOS

Install stable Rust and Xcode. Select Xcode as your active developer directory and run the following commands. GPUI compiles the Metal shaders at runtime.

```sh
./package-macos.sh
open target/release/Nocturne.app
```

This creates an ad hoc signed app and a DMG for the current Mac. To build for both Apple silicon and Intel, run `rustup target add aarch64-apple-darwin x86_64-apple-darwin` followed by `./package-macos.sh --universal`.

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

The app keeps the library index, queue, selection, volume, repeat, shuffle, Discord preference and last scene in a local JSON file. It references the original paths. If you move a file, remove the old entry and import the new location. On Windows the file lives under `%LOCALAPPDATA%\nocturne\library.json`. On Linux it lives under `$XDG_DATA_HOME/nocturne/library.json`, normally `~/.local/share/nocturne/library.json`. On macOS it lives under `~/Library/Application Support/nocturne/library.json`. Local playback requires no account or internet connection.

```sh
cargo test --locked
cargo test --locked audio_device -- --ignored
```

The second command plays a short audio sample and needs a working output device. Keep Cargo.lock with the project. GPUI 0.2.2 pulls in xattr 0.2, which needs the older libc ENOATTR alias.

## Credits

The visual reference is the NXE section of [The Verge’s Xbox dashboard history](https://www.theverge.com/2020/2/26/21152674/xbox-design-history-360-one-series-x-console-dashboard). All interface artwork and music were made for this player. The included Space Grotesk static instances and IBM Plex Mono are distributed under their SIL Open Font Licenses in `assets`.
