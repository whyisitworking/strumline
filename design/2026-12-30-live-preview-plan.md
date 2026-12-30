# Live preview: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (recommended) or superpowers:subagent-driven-development to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `strumline song.mp3 --visual curl --preview` plays the visual with the song in a window.

**Architecture:** The sound device pulls samples from a `Transport`, which counts what was played and so is the clock. A `Painter` draws pictures a little ahead on several threads. The window loop on the main thread shows the newest picture due at the moment being heard.

**Tech stack:** as now, plus `minifb = "0.29"` (window) and `cpal = "0.18"` (sound; 0.19 renames much of it).

**Spec:** `design/2026-12-30-live-preview-design.md`

## Global constraints

- Pictures are 540 x 960 (`DRAFT` size), aimed at 60 a second, drawn with the existing `picture()`.
- The user's laptop screen has 949 points of usable height, so 960 does not fit. The window opens at 486 x 864 and can be resized; the picture is scaled to fit and keeps its shape.
- The sound never waits for a picture.
- Keys: Space, Left and Right (5 seconds), Esc. No video file is written. Timings are saved as now.
- Rendered videos and the pictures in `tests/sketches/` must not change.
- Do not commit: the user commits only when asked. Builds and tests go through `~/.claude/mac-queue/run`; run `cargo check` first.

## Review focus

1. Headphones unplugged or connected while it plays: it pauses and carries on from the same moment with the new device, or says why it cannot (Task 3).
2. A device that runs at 44.1 kHz, or has 1 or more than 2 channels: right speed and pitch (Tasks 1 and 3).
3. Bluetooth delay: pictures match what is heard, not what was sent (Task 1).
4. Jumping before the start, past the end, or many times quickly, also while paused: the right picture appears and nothing hangs (Tasks 1 and 2).
5. A visual too heavy for 60 pictures a second: fewer pictures, still in time (Task 2).

## Task 1: The clock

**Files:** create `src/transport.rs`, `tests/transport.rs`; modify `src/lib.rs`

**Produces:**
- `Transport::new(sound: Vec<f32>, rate: u32) -> Transport` (interleaved stereo, starts playing at 0)
- `fn fill(&mut self, out: &mut [f32], channels: usize, delay: f64)`: called by the sound device. `delay` is the seconds until these samples are heard.
- `fn heard(&self, since_fill: f64) -> f64`: the moment being heard, in seconds
- `fn toggle(&mut self)`, `fn pause(&mut self)`, `fn jump(&mut self, seconds: f64)`, `fn is_playing(&self) -> bool`, `fn end(&self) -> f64`
- `fn replace_sound(&mut self, sound: Vec<f32>, rate: u32)`: same moment, new rate

`heard` is the start of the last filled block, plus `since_fill`, minus `delay`. It is held between the last jump or start point and the end of what was filled, so it never runs backwards or ahead. While paused it is the position where it will resume.

- [ ] Write the tests, with a 10-second sound at 48,000 whose samples hold their own index:
  - `fill` of 480 frames, 2 channels, gives samples 0 to 959 in order; the next `fill` continues.
  - 1 channel gets the mean of left and right; 6 channels get left, right, then zeros.
  - After a fill at 1.0 s with delay 0.2: `heard(0.0)` is 0.8 and `heard(0.1)` is 0.9, within 1e-6.
  - `heard` never decreases over 1,000 fills with uneven `since_fill`, and right after a jump to 5 s with delay 0.2 it is 5.0, not 4.8.
  - Paused: `fill` gives zeros and `heard` stays put. `toggle` resumes at that moment.
  - `jump(-5.0)` at 2 s gives 0.0. `jump(5.0)` at 8 s gives the end and stops playing. `jump` while paused stays paused.
  - Reaching the end fills the rest with zeros and stops; `heard` settles at 10.0. `toggle` there starts again at 0.0.
  - `replace_sound` at 4 s with a 44,100 sound: still 4.0 s, and `end()` is still 10.0.
- [ ] Run `cargo test --release --test transport`: it fails to compile.
- [ ] Write `Transport`. Run again: all pass.

## Task 2: Drawing ahead

**Files:** create `src/painter.rs`, `tests/painter.rs`; modify `src/lib.rs`

**Consumes:** `picture(scene, t, size) -> Vec<u8>` and `DRAFT` from `video.rs`

**Produces:**
- `Painter::run<R>(scene: &dyn Scene, end: f64, body: impl FnOnce(&Painter) -> R) -> R`: starts the threads, runs `body`, then stops them, also when `body` panics
- `fn show(&self, t: f64) -> Option<Picture>`: the newest picture due by `t` that was not shown yet. Also tells the threads what to draw next.
- `fn jumped(&self, t: f64)`: throws away everything drawn or being drawn for the old place
- `struct Picture { pub number: usize, pub pixels: Vec<u32> }`

Picture `n` belongs to moment `n / 60`. Threads: as many as the render uses (move that line of `video.rs` into `pub(crate) fn workers() -> usize`). At most 12 pictures wait. Threads never start a picture earlier than now plus the average drawing time, which is how heavy visuals skip. The last picture is `floor(end * 60)`. After `jumped`, the picture for exactly that moment is drawn first, so a paused jump shows it. Bytes from `picture()` are blue, green, red, unused, so `u32::from_le_bytes` gives what minifb wants.

- [ ] Write the tests, with a scene whose colour encodes `t`:
  - Asking at 0, 1/60, 2/60... in real time for 2 seconds: at least 110 different pictures, numbers only rising, each colour right for its number.
  - A scene that sleeps 100 ms a picture: numbers still rise, and each picture shown is at most 0.3 s behind the moment asked for.
  - `jumped(5.0)`, then asking for 5.0 repeatedly: picture 300 within 1 second, and nothing from before the jump afterwards.
  - 200 jumps in a row, then the last one's picture arrives within 1 second.
  - At the end the last picture arrives, and `run` returns within 1 second.
  - A panic in `body` comes out of `run` instead of hanging.
- [ ] Run `cargo test --release --test painter`: it fails to compile.
- [ ] Write `Painter` with a mutex, a condition variable and scoped threads. Run again: all pass.

## Task 3: The window and the flag

**Files:** create `src/preview.rs`; modify `src/lib.rs`, `src/main.rs`, `Cargo.toml`, `tests/video.rs`

**Consumes:** Tasks 1 and 2, `decode(path, rate, channels, part)`, `fade_cuts`

**Produces:** `pub fn play(scene: &dyn Scene, end: f64, title: &str, sound_at: impl Fn(u32) -> Result<Vec<f32>>) -> Result<()>`

- `sound_at(rate)` decodes and fades the part at the device's own rate, so nothing is resampled here. Cut it to `end`, as `save` does.
- Sound: default output device, its default rate and channels, `f32`. The callback locks the `Transport` briefly and passes `playback - callback` as the delay. The window loop never holds that lock while drawing.
- On `StreamInvalidated`, `DeviceNotAvailable` or `DeviceChanged`: pause, open the default device again, call `sound_at` if the rate is new, and resume if it was playing. If that fails, stop with the message below.
- Window: `resize: true`, `ScaleMode::AspectRatioStretch`, `set_target_fps(60)`, black until the first picture. Keep calling an update when there is no new picture, or keys stop working.
- Title: `Song name - curl`. The terminal prints once: `Space: pause or play   Left and Right: jump 5 seconds   Esc: close`
- Errors: `There is no sound device to play on` and `Could not open a window (reason)`.
- `--preview` help: `Play it in a window instead of making a video`. It conflicts with `--draft`.

- [ ] Write the tests in `tests/video.rs`, running the built program: `--preview --draft` fails and names both; `--help` lists `--preview`.
- [ ] Run them: they fail. Add the flag, `play` and the dependencies. Run again: they pass.
- [ ] Add a hidden `--preview-seconds N` that closes the window after N seconds and prints pictures shown and the largest lag between sound and picture. Run it for all six visuals, 20 seconds each, and write the numbers down. Goal: at least 55 a second and lag under 50 ms. A visual that misses this is reported to the user, not hidden.
- [ ] Remove `--preview-seconds` once measured.
- [ ] Run the whole test suite through the queue. Nothing in `tests/sketches/` changes. `git status` shows no new video.
- [ ] By hand on this Mac: play, pause, both jumps, the end, play again, Esc, the close button, Cmd-Q, resizing, `--from` and `--to` together, alone and absent. The window fits the laptop screen.
- [ ] Ask the user to try unplugging headphones and a Bluetooth pair, since only they can.
- [ ] Update `HANDOVER.md` and the "Not included" line of the first design.

## Not known until it runs

The libraries' docs do not say how sharp the picture looks on a Retina screen, whether Cmd-Q closes the window cleanly, or what macOS does when headphones are unplugged. Task 3 checks each.
