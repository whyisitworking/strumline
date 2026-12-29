# Stage 2, One line to finished video: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `strumline song.m4a --visual one-line` makes a finished vertical MP4.

**Architecture:** A scene is built once from the timings and then draws any moment on a Skia canvas. Several threads draw frames; one writer sends them in order to ffmpeg. New visuals in stage 3 only add a scene.

**Tech stack:** as stage 1, plus `skia-safe` (processor drawing only).

**Spec:** `design/2026-12-29-music-video-tool-design.md`, sections 2 and 3. Source of truth for the look: `design/reference/sketches.js`.

## Global constraints

- Coordinates are the sketches' 540 x 960, centre (270, 430). Output is 1080 x 1920 at 60 fps; `--draft` is 540 x 960 at 30 fps.
- Background exactly #000000. Light adds up (Skia Plus).
- The same timings and moment always give the same picture.
- Fewer than 81 strums stops with a message suggesting another visual.

## Review focus

1. Strum counts just above or below a figure's size, and very many strums (Task 1).
2. A song whose last strum is at the very end, or long before it (Task 2).
3. ffmpeg failing part-way, or the disk filling: a message, no hang, no broken MP4 left under the final name (Task 3).
4. Sound and picture drifting apart over 3 minutes, or offset when `--from` is used (Task 3).
5. Very short parts, 20 to 40 seconds: camera moves must still be calm (Task 2).

## Task 1: The figure

**Files:** `src/figure.rs`
**Produces:** `struct Figure { points: Vec<[f64; 2]>, heads: usize }` with `fn steps()`; `fn choose(strums: usize) -> Option<(heads, order)>`; `fn build(heads, order) -> Figure`

- Heads are 1 or 3 to 24; orders 3 to 6 (27, 81, 243, 729 steps each). Up to 6 steps too many is allowed; otherwise the nearest below. Ties go to fewer heads.
- [ ] Tests: 726 gives (1, 6); 243 gives (1, 5); 80 gives none; 907 gives 11 heads of 81; every count from 81 to 2,000 has a figure no more than 6 over; rings close, every step has length 1, and no two points of a ring coincide except the first and last.

## Task 2: The scene

**Files:** `src/draw.rs` (shared pieces), `src/one_line.rs`, `tests/one_line.rs`, `tests/sketches/*.png`
**Produces:**
- `trait Scene: Sync { fn draw(&self, canvas: &Canvas, t: f64); }`
- `struct Pulse { hits, main, glow, sway }` with `fn new(&[Strum], end)`, `fn glow(t)`, `fn sway(t)`; `fn neon(...)`, `fn halo(...)`, `fn turn_hue(Color, degrees)`
- `struct Camera { zoom_for, out_from, out_for, last }`; `Camera::fit(end, figure)` scales to the song
- `OneLine::new(&[Strum], heights: &[f32], end, figure, Camera, hue)`; `OneLine::from_timing(&Timing, hue) -> Result<OneLine>`

- [ ] Test against the sketch: `notes.json` timings and the sketch's camera, at 3, 20, 45, 80, 110, 150, 168 and 178.5 s. Average difference under 2 levels of 255.
- [ ] Tests: the light never moves more than a small distance between frames at any strum density; the whole figure is drawn by the end and sits inside 80% of the width; a 25-second part and a last strum at the very end both work; the background stays #000000.

## Task 3: The video

**Files:** `src/video.rs`, `src/main.rs`, `tests/video.rs`
**Produces:** `fn save(scene: &dyn Scene, sound: &[f32], end: f64, Size, out: &Path, progress) -> Result<()>`

- H.264 (yuv420p, BT.709 labels, closed half-second groups), AAC, sound from the same decoded and faded samples as the click version.
- [ ] Tests: a scene that flashes white on known frames, with a beep at the same moments, at 1 s and at the end: picture and sound within one frame in the finished file, and also with `--from`. Frame count, size, rate and colour labels read back with ffprobe. An unwritable folder gives a message and leaves nothing behind.

## Finish

- [ ] Look at the halos for bands in the finished MP4; add fine grain if they show.
- [ ] Look at ring figures for the three real songs.
- [ ] Fresh reviewer; fix what matters. Make videos and stop for the user.
