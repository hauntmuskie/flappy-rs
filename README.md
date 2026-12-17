# Flappy Bird — built with Rust and GPUI

A complete, polished one-button arcade game written in 100% Rust on top of [GPUI](https://github.com/zed-industries/gpui), the GPU-accelerated UI framework behind Zed. Every frame is drawn with GPUI scene primitives and text shaping; every sound is synthesized at runtime. No game engine, no web view, no image assets, and no audio files.

<p align="center">
  <img src="docs/screenshots/menu.png" width="260" alt="Flappy Bird menu"/>
  <img src="docs/screenshots/ready.png" width="260" alt="Get ready state"/>
  <img src="docs/screenshots/gameplay.png" width="260" alt="Gameplay"/>
</p>
<p align="center">
  <img src="docs/screenshots/pause.png" width="260" alt="Pause overlay"/>
  <img src="docs/screenshots/game-over.png" width="260" alt="Game over card with diamond medal"/>
  <img src="docs/screenshots/autopilot.png" width="260" alt="Autopilot demo mode"/>
</p>

## Run it

Requirements: Rust 1.100 or newer (the project uses edition 2024), Cargo, and a GPU/display supported by GPUI. The first build needs network access to fetch the pinned GPUI revision and crates.

```sh
cargo run --release
```

Or launch the prebuilt Windows build in [dist/FlappyBird.exe](dist/FlappyBird.exe). It is the same code as `cargo build --release`.

GPUI is pinned in `Cargo.toml` to upstream revision `ec3798e865d2dedc9c44a253f599a0903511062c` of [zed-industries/gpui](https://github.com/zed-industries/gpui) (post-0.3.0 `main`). The project was built and verified on Windows 11 against the DirectX 11 backend. The Rust code is platform-neutral where possible, including save locations and audio, but macOS and Linux system dependencies and backends were not exercised in this environment.

Audio is optional: if no output device can be opened, the game still runs and the speaker icon shows as muted.

## Controls

| Action | Input |
| --- | --- |
| Start from menu | Click **PLAY**, or press `Space`, `Up`, `W`, or `Enter` |
| Take off from **GET READY** | `Space`, `Up`, `W`, `Enter`, or click the sky |
| Flap while flying | `Space`, `Up`, `W`, or left-click the sky. Holding a key does not auto-flap |
| Pause / resume | `P` or `Esc`, or the pause icon while flying. On the pause card, `Space` / `Enter` resumes or use the buttons |
| Restart the run | `R` while flying, paused, or on game over; or click **RESTART** / **PLAY AGAIN** |
| Back to menu | Click **MENU**, the home icon on game over, or press `Esc` on game over |
| Sound on/off | `M`, or the speaker icon |
| Autopilot demo | `A` toggles autopilot on the menu or in flight; `--autopilot` starts with it on |

Mouse buttons highlight and lift on hover, press in slightly while held, and trigger on release. The window also pauses itself automatically when it loses focus.

## What is in the game

- **Full game loop**: animated menu, hover-to-**GET READY** state, flight, pause, crash, game-over card, retry, and return to menu.
- **Forced scrolling with progressive difficulty**: pipe gap narrows from 182 to 158 logical pixels, scroll speed rises from 176 to 230 pixels/second, and pipe spacing opens from 256 to 284 pixels across the first 24 points.
- **Forgiving arcade collision**: a tight circular hitbox against inset pipe rectangles, with ground and ceiling handling; the bird can bank off the ceiling and crashes dive toward the ground.
- **Medals and records**: Rookie (0–2), Bronze (3–7), Silver (8–15), Gold (16–24), and Diamond (25+). The card shows the current score, personal best, medal, and a **NEW BEST!** celebration with confetti. Best score updates live as pipes are passed.
- **Hand-drawn vector art rendered entirely in code**: gradient sunset sky, glowing sun and halo, distant birds, layered clouds, two island ranges, palm trees, a bobbing sailboat, animated ocean waves and sun reflection, scrolling grass with tufts and flowers, textured sand, glossy shaded pipes, and a rotating bird with flapping wing, blinking eye, and X eyes on impact.
- **Game feel**: ready-screen hover bob, flap feathers and puffs, score sparkles and score pulse, feather-burst crash particles, landing dust, screen shake, impact flash, card slide-in, floating new-best pill, and confetti.
- **Synthesized audio**: flap chirp, score chime, crash thump and noise burst, landing thud, start arpeggio, UI ticks, pause tones, and a best-score fanfare. All generated as PCM samples in Rust and mixed through a single rodio output stream on a dedicated thread.
- **Responsive presentation**: the 480×760 logical scene scales to fit and letterboxes cleanly as the window is resized; drawing is clipped to the fitted scene bounds. Window minimum is 360×570 logical pixels.
- **Persistence**: best score and sound preference are saved as a small text file; writes happen live on a new best, on mute changes, and at game over.
- **Built-in autopilot**: a small target-seeking controller that flies the course for demos and smoke testing, with automatic restarts.

## Screenshots

- [Menu](docs/screenshots/menu.png)
- [Get Ready](docs/screenshots/ready.png)
- [Gameplay](docs/screenshots/gameplay.png)
- [Pause](docs/screenshots/pause.png)
- [Game Over with Diamond medal](docs/screenshots/game-over.png)
- [Autopilot demo](docs/screenshots/autopilot.png)

## Command-line options

| Option | Effect |
| --- | --- |
| `--autopilot`, `--demo` | Start in autopilot demo mode |
| `--mute`, `-m` | Start muted |
| `--reset-best` | Clear the saved best score for this launch and save the cleared value |

Environment variables: `FLAPPY_AUTOPILOT=1`, `FLAPPY_MUTE=1`, and `FLAPPY_SAVE_DIR=<directory>` to override the save directory.

The save file lives at:

- Windows: `%APPDATA%\FlappyBird\save.txt`
- macOS: `~/Library/Application Support/FlappyBird/save.txt`
- Linux/BSD: `$XDG_DATA_HOME/flappy-bird/save.txt`, or `~/.local/share/flappy-bird/save.txt`

Its format is plain text:

```text
flappy-save-v1
best=12
muted=0
```

## Project layout

| File | Responsibility |
| --- | --- |
| [src/main.rs](src/main.rs) | Application entry point, embedded font loading, window setup, CLI/env parsing |
| [src/game.rs](src/game.rs) | Pure deterministic simulation: fixed-substep physics, pipe generation, difficulty curve, scoring, collision, events, unit tests |
| [src/app.rs](src/app.rs) | GPUI entity/view: mode state machine, frame driver, keyboard/mouse handling, hover/pressed buttons, particles, confetti, autopilot, save writes, auto-pause |
| [src/scene.rs](src/scene.rs) | Canvas renderer: painter helpers for rounded quads, gradients, stroked/filled paths, outlined display text, vector bird, environment, HUD, overlays, medals, buttons, particles |
| [src/ui.rs](src/ui.rs) | Modes, buttons, logical layout rectangles, hit testing, responsive scene transform |
| [src/audio.rs](src/audio.rs) | Rodio output thread and procedural sound synthesis with tests |
| [src/storage.rs](src/storage.rs) | Save file encode/decode and platform data directory detection |
| [assets/fonts](assets/fonts) | Embedded display/body fonts and their OFL license files |

### Design notes

- **Simulation is separated from presentation.** `game.rs` has no GPUI types, so physics, scoring, collision, and difficulty can be unit-tested deterministically. `app.rs` turns its events into audio, particles, score pulses, and screen shake.
- **The frame loop** is driven by `window.request_animation_frame()` from `Render::render`. Delta time is clamped to 50 ms, and the simulation integrates with substeps of at most 1/120 s so collision checks do not tunnel at high fall speeds.
- **Rendering is immediate-mode canvas painting.** The entity clones a small snapshot per frame and hands it to a `canvas` paint callback. Custom `Painter` helpers map logical 480×760 coordinates through a fit-and-center transform; a `ContentMask` clips all painting to the scene.
- **Text** is shaped with the GPUI text system using embedded fonts. Display headlines use layered offset text draws for a thick ink outline and drop shadow; card labels use a rounded sans family. The `Rounded Mplus 1c` family name in code is the legacy family name stored in the M PLUS Rounded 1c font tables.
- **No comments are present in source files**, following the workspace convention.

## Tests and checks

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The current suite contains 17 tests covering:

- gravity, flap velocity, ceiling clamping, ground collision, pipe collision, landing after a crash
- exactly-once scoring when a pipe passes, pipe gap bounds across 80 seeds, spawn spacing sanity, and the difficulty curve
- UI hit-region separation and the timed reveal of game-over buttons
- scene fit/center transforms
- storage round-trip and malformed-save fallback
- audio determinism, non-silence, finiteness, and bounded peaks for every effect

Manual verification on Windows included: launching, resizing, hovering/clicking every button family, keyboard control, pausing via `P` and via the on-screen pause icon, resuming, restarting, returning to menu, toggling mute and checking the saved value, scoring and persisting a new best, viewing the Rookie and Diamond game-over cards, and running the autopilot to 100+ points.

## Credits and licenses

- [GPUI](https://github.com/zed-industries/gpui) by Zed Industries — Apache-2.0.
- [rodio](https://github.com/RustAudio/rodio) — MIT/Apache-2.0 audio playback.
- **Lilita One** by Juan Montoreano — SIL Open Font License 1.1. License text: [assets/fonts/OFL-LilitaOne.txt](assets/fonts/OFL-LilitaOne.txt).
- **M PLUS Rounded 1c** by Coji Morishita / M+ Fonts Project — SIL Open Font License 1.1. License text: [assets/fonts/OFL-MPLUSRounded1c.txt](assets/fonts/OFL-MPLUSRounded1c.txt). The embedded files are Latin-subsetted copies.
- Game code and original art: MIT, see [LICENSE](LICENSE).

This is a from-scratch fan tribute to the classic one-button arcade game popularized by Dong Nguyen; it is not affiliated with or endorsed by the original creator.
