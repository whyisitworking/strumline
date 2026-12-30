# Handover: song to glowing-line video

Folder: /Users/suhel/Documents/Projects/strumline-videos, public on GitHub as https://github.com/whyisitworking/strumline (MIT). Songs and videos are ignored by git and exist only on this Mac, so a fresh clone cannot run the tests that need `fractals3/track.mp3`. The old copy in the Claude scratch folder is no longer used.

## Goal
A Rust command-line tool, `strumline/`, that turns a song into a finished 1080 x 1920, 60 fps video for YouTube Shorts and Instagram Reels. Glowing lines on pure black that follow the strums.

## Read first
- `design/2026-12-29-music-video-tool-design.md`: the approved design.
- `design/reference/sketches.js`: the approved look. `strumline/src/`: the code, one file per visual.

## What the user approved
- Visuals: Unfurl, The curl, One line, The fern, Circles. Not wanted: Infinite, The sleeper, Echoes, The rings.
- Strum timing on four songs, by ear. One line videos, by eye, including the ring ending.
- Taste: hypnotic, not too bright, not crowded, always something the eye can follow, clear response to the music.

## State, 30 December 2026
- The user approved all six visuals by eye from 40-second clips: Sound ring (`--visual ring`), Unfurl, The curl, The fern, Circles, One line. They glow with `punch` (`loudness.rs`), how hard the sound hits; `Pulse` in `draw.rs` turns it into glow, beat and movement.
- After that The curl (beads 0.3, runs 0.5, centre glow 0.45) and Sound ring (cloud 0.45) were dimmed for flicker. The user saw the dimmed curl (Hum Tum, 0:40 to 1:20, flicker 0.15%) and approved it: keep these values.
- Flicker on test song and Hum Tum, whole songs at 60 fps: all six at most 1.85%.
- All tests pass. The pictures in `strumline/tests/sketches/` were redrawn by the tool in the new look, with Sound ring added. The old ones are in `tools/before-beat/sketches/`.
- Full videos: the user chose to SKIP them. Make one only for a song they have the rights to post.
- Live preview (`strumline song.mp3 --visual curl --preview`): built, and the user tried it and said it works fine. The user wants nothing further on it. Code: `transport.rs` (the sound as clock), `painter.rs` (draws ahead on several threads), `preview.rs` (window, keys, sound device). Measured for 20 seconds each, at 972 x 1728: Unfurl, One line, The fern, Circles and Sound ring 59.9 pictures a second, at most 17 ms behind the sound. The curl 57.0, with one stop of about a second while its window was being resized, otherwise 99% under 16 ms. All 79 tests pass. The 3:00 length limit is gone: the user did not want it. Do not add limits they did not ask for.
- Videos in `listening/` and `listening/phone/` are the OLD versions, from before all of this.

## Decisions and lessons
- Strum times are right (within 5 to 15 ms of the sound) but the strengths were only ranks among neighbours: 4 to 5 strums a second flashed almost alike, and 43% of the bass hits of Say Jambo had no strum. Hence glow from loudness.
- The reference's exact method is not known. Its burst on the left follows the bass (correlation 0.56); that every bar is one pitch is likely but not shown. Do not claim a perfect copy.
- The curl's flicker came from the bright beads at the heads of the travelling lights, not the centre glow. They are at 0.6 now. That was measured before the glow was added, so measure again.
- Flicker limit: at most 2% of the picture flashing at one moment. Half-speed drafts report far too little; measure at 60 fps. `tools/flicker.rs` draws and measures without making a video (put it in `strumline/examples/`); `tools/flash.py` checks a finished video.
- Analysis frames run at 100.227 a second, not 100. Use `frame_rate()`.
- Review findings (`REVIEW-visuals.md`): 1, 3, 4, 5, 7, 8 and the first half of 10 are fixed, and the energy fix of 10 too. 2 is settled: `flash.py` counts per moment, the review over the whole song. 6 is partly done. 9 is left as it is: it only concerns parts of 5 to 10 seconds.
- If a look changes on purpose and is approved, run the picture tests with `--no-fail-fast`, copy `strumline/target/tmp/<name>/*.png` over the pictures, look at them, and run again. Do not loosen the limits.
- A trial copy of `strumline/` needs `design/` and `fractals3/` beside it, or tests fail or do not compile.
- One line: up to 2% spare corners go after the last strum or into the longest pauses.
- Files over 30 MB do not reach the user's phone. Send phone copies; upload the originals.
- Preview: minifb scales pictures without smoothing, so they are drawn at twice the window's points (`fitting`). Its timer oversleeps, so the window looks for pictures 120 times a second. While an edge of the window is dragged the picture stops and the sound goes on.
- Preview, known and left: a key released while another window is in front is ignored once; Bluetooth delay comes from the system and may miss a part, which would show pictures ahead of the sound (`kAudioStreamPropertyLatency` is not counted). The keys and a change of sound device were tested by a scripted run, not by a kept test.
- Heavy jobs go through `~/.claude/mac-queue/run`. Waiting there takes most of the time, so put as much as possible in one job, and check that code compiles (`cargo check`) before queueing.
- Songs in `listening/` are private. Music rights matter: a Short over 1 minute with an active copyright claim is blocked.
- `tools/before-beat/` has the drawing code from before the beat changes, with the review fixes.

## Left
1. Ask what comes next, for example which song they have the rights to post. Then a full video, its phone copy, flicker and frames.

`tools/make-clips.sh` and `tools/make-eight-videos.sh` use temporary folders in `S` that may be gone: set `S` anew. The first also expects the songs in `$S/songs` and the code in `$S/m/strumline`.

Not tested: stopping a render with Ctrl-C.
