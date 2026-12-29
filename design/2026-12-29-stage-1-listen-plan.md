# Stage 1, Listen: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `strumline listen song.m4a` finds the strums in a song, saves them, and makes a copy of the song with a click on each one.

**Architecture:** One Rust crate, `strumline/`, a library plus a thin command line. ffmpeg decodes and encodes; everything between is plain functions on sample and frame arrays. The strum method is a port of `design/reference/`.

**Tech stack:** Rust 1.100, `realfft`, `clap`, `serde`, `serde_json`, `anyhow`; ffmpeg and ffprobe on the PATH.

**Spec:** `design/2026-12-29-music-video-tool-design.md`

## Global constraints

- Analysis runs at 22,050 Hz mono, frame step 220 samples (100.227 frames a second), as in the reference.
- A song or part longer than 3:00 stops with a message asking for `--from` and `--to`.
- Output files are written under a temporary name and renamed when complete.
- The test song and its click version stay private. Tests that need it read `../fractals3/track.mp3`.
- Builds and full-song tests go through `~/.claude/mac-queue/run`. No commits: this folder is not a repository.

## Review focus

1. A song whose tempo drifts, or has no steady beat: strums must still be found, from attacks alone (Task 3).
2. Triplet or swung strumming, which falls between quarter-beat slots: strong attacks there must not be lost (Task 3).
3. Silence at the start or end, or an entirely silent file: no strums in silence, no crash, a clear message when nothing is found (Tasks 3 and 5).
4. The song file is replaced, or a different part is asked for, while an old timing file exists: never reuse the wrong timings (Task 5).
5. File names with spaces, quotes or a leading dash; missing files; files without sound: work, or a one-line message (Tasks 1 and 5).

## Task 1: Sound in and out

**Files:** `Cargo.toml`, `src/lib.rs`, `src/audio.rs`, `tests/audio.rs`

**Produces:**
- `struct Part { from: f64, to: Option<f64> }`
- `fn parse_time(&str) -> Result<f64>`: `"1:05.5"` is 65.5, `"20"` is 20; rejects negatives, letters and seconds of 60 or more after a colon
- `fn duration(&Path) -> Result<f64>`
- `fn decode(&Path, rate: u32, channels: u16, &Part) -> Result<Vec<f32>>`: interleaved
- `fn encode_m4a(samples: &[f32], rate: u32, channels: u16, out: &Path) -> Result<()>`: AAC 256k, temporary name then rename

- [ ] Tests: `parse_time` cases above; a 2-second 440 Hz tone survives `encode_m4a` then `decode` with length within 0.05 s, including to a path named `-a 'b' c.m4a`; `Part { from: 0.5, to: Some(1.5) }` gives 1.0 s; a missing file and a text file each give an error naming the file.
- [ ] Implement. Decoding uses the average of left and right for one channel, as the reference does.
- [ ] `cargo test --test audio` passes.

## Task 2: Spectra and attack curves

**Files:** `src/spectrum.rs` with unit tests

**Produces:**
- `const RATE: u32 = 22050; const STEP: usize = 220;`
- `struct Spectrum { bins: usize, hz: f32, data: Vec<f32> }` (magnitudes by frame) with `fn frames()`, `fn frame(i) -> &[f32]`
- `fn spectrum(samples: &[f32], size: usize) -> Spectrum`: Hann window, padded by `size/2` at both ends, like `spec` in `detect.py`
- `fn rise(&Spectrum, gain: f32, full: f32, lo: f32, hi: f32, delay: usize) -> Vec<f32>`: mean over the band of `max(0, L[i+1]-L[i-1])` with `L = ln(1 + gain*A/full)`, written at frame `i` when `delay` is 0 and `i+1` when it is 1. `detect.py` uses 0, `strum.py` uses 1.
- `fn percentile(&[f32], f32) -> f32`: linear interpolation, as numpy

- [ ] Tests: a 1 kHz tone peaks in the 1 kHz bin; `percentile([0,1,2,3], 50)` is 1.5; a click at 1.0 s gives its largest rise within 2 frames of 1.0 s.
- [ ] Implement, pass.

## Task 3: Beat and strums

**Files:** `src/beat.rs`, `src/strums.rs`, `tests/strums.rs`

**Consumes:** Task 2. **Produces:**
- `struct Beat { bpm: f64, offset: f64 }`; `fn find_beat(&[f32] samples) -> Option<Beat>`: tempo guess from `beats`, refined by `grid`. `None` when the beat is weak or its phase wanders by more than 35 ms between 20-second stretches.
- `struct Strum(pub f64, pub f64)`: time, strength
- `fn find_strums(samples: &[f32]) -> Vec<Strum>`: rules of `strums.py` when there is a beat, plus strong attacks between the slots; attacks alone otherwise

- [ ] Tests on made-up plucks: steady eighth notes at 100 bpm, all found within 20 ms with none extra; triplets at 90 bpm, at least 95% found; tempo drifting from 90 to 110 bpm, at least 95% found; 3 s of silence either side holds no strums; an all-silent input gives an empty list; strengths lie in 0 to 1.
- [ ] Test on the test song: at least 95% of `notes.json` strums within 20 ms, at most 5% extra.
- [ ] Implement, pass.

## Task 4: Energy and height

**Files:** `src/curves.rs`, `tests/curves.rs`

**Produces:** `fn energy(&[f32]) -> Vec<f32>` and `fn height(&[f32]) -> Vec<f32>`: ten values a second, each 0 to 1.

- [ ] Tests: energy of 20 s quiet then 20 s loud noise rises from under 0.2 to over 0.8, with no step above 0.05; a rising scale gives a rising height; silence gives finite values. On the test song, mean energy of every chorus in `notes.json` is above that of the intro, break and outro.
- [ ] Implement, pass.

## Task 5: Timing file, clicks and command

**Files:** `src/timing.rs`, `src/clicks.rs`, `src/main.rs`, `tests/listen.rs`

**Produces:**
- `struct Timing { song, from, to, strums_from, end, bpm, strums, energy, height }` as JSON, with `fn listen(song: &Path, &Part, strums_from: Option<&Path>, again: bool) -> Result<(Timing, bool)>`; the flag says whether a saved file was reused. A saved file is reused only when the fingerprint of the song file, the part and the strum track match.
- Names: `song.timing.json` and `song-clicks.m4a`; for a part, `song-0m20-2m50.timing.json` and so on.
- `fn add_clicks(song: &mut [f32], rate: u32, channels: u16, &[Strum])`: song at 60%, a 12 ms click on each strum, louder for stronger strums, never clipping
- `strumline listen <song> [--from] [--to] [--strums-from] [--listen-again]`, printing the strum count, whether a steady beat was found, and the files made

- [ ] Tests: a saved file is reused, and a changed song, part or `--listen-again` is not; a hand-edited strum survives a second run; a 200 s song stops and mentions `--from` and `--to`; a silent song says no strums were found; a strum track over 1 s different in length is refused; clicks start within 1 ms of the strum and samples stay within -1 to 1.
- [ ] Implement, pass. Run on the test song and check the click file's length matches the song within 0.05 s.

## Finish

- [ ] A fresh reviewer checks the crate against this plan and the spec; fix what matters.
- [ ] Make click versions for the user and stop for their ear.

## Result, 2026-12-29

- Tasks 1 to 5 built in `strumline/`. Reviewed by a separate agent; its seven findings are fixed and tested. 26 tests pass.
- Test song: 714 of 726 approved strums within 20 ms, 7 extra. Limits (`SHARP`, `RISES`, `STEADY`) were set from measurements on the test song and made-up sounds, so other real songs may need them adjusted.
- A computer-made track with a steady 120 bpm is reported as "no steady beat". Its strums are then found from attacks alone.
- For stage 3: `energy` rates the test song's break at 0.79, where the sketch of The curl treated it as quiet (0.2). The curl will not relax there unless its rule is adjusted.
- Waiting for the user's ear on the test song and three more songs.
