# Song to glowing-line video: design

Status: approved 2026-12-29. Built in `strumline/`; see `HANDOVER.md` for where it stands.

## What it is for

A command-line tool, written in Rust, that takes a song and makes a finished vertical video for YouTube Shorts and Instagram Reels. The videos should give people something calm and absorbing to stare at instead of scrolling: one or a few glowing lines on black that visibly follow the music.

Five visuals are approved as sketches: **Unfurl, The curl, One line, The fern, Circles**. The sketches in `design/reference/sketches.js` are the source of truth for how each one looks and moves.

## What must be true

- Every strong strum has a visible effect at the moment it is heard.
- Motion is smooth and even. Nothing jerks, shakes or jumps.
- Pure black background, glowing lines, not crowded, always something the eye can follow.
- It works on any song with clear strums or plucks, not only the test song.

It has failed if the visuals look like a generic visualizer, if strums feel late or random, or if a new song needs hand-editing before it looks right.

**Not included:** uploading, titles or lyrics on screen, an app, checking music rights. Use music you own or have licensed. A window that plays a visual live was added later: see `2026-12-30-live-preview-design.md`.

## Using it

```
strumline song.m4a --visual one-line          makes song-one-line.mp4
strumline song.m4a --visual one-line --draft  half size, 30 fps, for a quick look
strumline listen song.m4a                     makes song-clicks.m4a and song.timing.json
```

`strumline` is a working name. The visuals are `unfurl`, `curl`, `one-line`, `fern` and `circles`.

- `listen` makes a copy of the song with a soft click on every strum it found, so you can judge the timing by ear.
- The timing file is saved beside the song and reused. Delete it, or add `--listen-again`, to start over. It can be edited by hand, but that should not be needed.
- `--from 0:20 --to 2:50` uses part of a song, with a short sound fade at each cut. The strums, sections and ending are all fitted to that part.
- Songs can be any length. A Short can be at most 3:00, so cut the song with `--from` and `--to` for one.
- `--strums-from guitar.wav` finds strums in a separate guitar track of the same song, if you have one. The video still uses the full song.
- `--colour 120` turns all the colours round the colour wheel by that many degrees, so videos of the same visual do not look identical. The default is 0, the approved colours.

## Approaches considered

| | Trade-off |
|---|---|
| **A. Redraw the visuals in Rust with Skia (picked by the user)** | Five short visuals to rewrite. No browser needed. Skia is the engine Chrome draws with, so a close match is realistic and can be measured. |
| B. Play the sketches in hidden Chrome and record them | Exact look straight away, but every video depends on Chrome and an update could break it. |
| C. Write our own graphics-chip drawing code | Most freedom, but the glow and line joins would have to be built and matched from nothing. |

## How it works

Three parts, each usable and testable alone:

1. **Listen:** song in, timing file out.
2. **Draw:** timing file, visual and a moment in the song in, one picture out. The same inputs always give the same picture.
3. **Save:** pictures and song in, MP4 out.

### 1. Listen

ffmpeg decodes the song, so any format ffmpeg reads will work. The timing file holds:

| Field | Meaning |
|---|---|
| `end` | length in seconds |
| `strums` | list of time and strength (0 to 1) |
| `energy` | how full the music is, 0 to 1, ten values a second |
| `height` | how high the leading notes sit, 0 to 1, ten values a second |

**Strums.** Port the method that made the approved timings (`strum.py` and `strums.py`, with helpers in `detect.py` and the steady-beat fit in `refine.py`): work from the audio alone: measure sudden rises in the 200-800 Hz and 1.5-5 kHz ranges, fit one steady beat, look for an attack near each quarter of a beat, and rate each one against its neighbours. If no steady beat fits, use the attacks alone. Running these steps in Python on the test song, without the saved timings, found 99.6% of the approved strums within 20 ms and 0.7% extra, so the method holds up on that song. It has not been tried on others. This finds any sharp attack, so drums are included; `--strums-from` is the answer when that matters.

**Energy.** Loudness and brightness together, smoothed over about 8 seconds and scaled to the song's own quiet and loud parts. It replaces the hand-named verses and choruses in the sketches.

**Height.** The strongest pitch between roughly 150 and 1,000 Hz, smoothed. Only One line uses it, as a gentle nudge, so a full melody finder is not worth building.

### 2. Draw

Skia's ordinary processor drawing, through the `skia-safe` library. No graphics chip is needed, and frames can be drawn on several processor cores at once. Pictures are drawn in the sketches' 540 x 960 coordinates and scaled up to 1080 x 1920, so lines stay sharp. Overlapping light adds up (Skia's "plus" blending), as in the sketches.

Shared pieces come across from the sketches unchanged: the strum glow, its slower smooth version, the list of strong strums, the three-layer neon stroke and the soft halo.

**What has to change so each visual fits any song**

- **The fern:** nothing.
- **Unfurl:** nothing, beyond reading `energy` instead of section names for its size.
- **The curl:** its angles are hand-set to the test song. Instead, the angle follows `energy`: about 12° in the quietest parts, about 55° in the middle, 90-99° in the fullest, always easing over 8-10 seconds. It opens almost straight and lets go at the end.
- **Circles:** each flower lasts six bars, so the last one is cut off. Instead, divide the song into equal parts as close to 23 seconds as possible, so the last flower closes as the song ends.
- **One line:** the test song has 726 strums and its figure has 729 steps, which was luck. The rule for other songs:
  - The figure is either one Sierpinski arrowhead, or a ring of 3 to 24 smaller ones joined end to end along the sides of a regular polygon, pointing outward. An arrowhead has 27, 81, 243 or 729 steps, so there is a figure close to almost any strum count.
  - Use the figure closest to the strum count. If it has up to 6 steps too many, draw those after the last strum. Otherwise choose the nearest smaller one, and let the weakest strums light the line without turning a corner.
  - When several figures have the same number of steps, use the one with the fewest, largest arrowheads. The test song therefore gets the single arrowhead from the sketch.
  - Fewer than 81 strums: stop with a message suggesting another visual.
  - The final view fits the whole figure inside 80% of the width, clear of the app's buttons. The sketch used about 91%, so its ending becomes slightly smaller.
  - The camera times scale with the song: the slow zoom out takes the first three quarters, and the pull-back lasts 12% of the song (at least 8 seconds, at most 17), finishing 3 to 5 seconds before the end. On the test song this matches the sketch closely.

The ring figures are new and have not been seen yet. They need approval by eye.

### 3. Save

- 1080 x 1920, 60 frames a second, H.264 with AAC sound, made by ffmpeg from raw frames sent straight to it. No picture files on disk.
- High quality, since YouTube compresses it again. Standard HD colour labels, so the colours do not shift.
- Soft glows on black can show visible bands. Turn on Skia's dithering, look at the halos in the finished MP4, and add very fine grain if bands still show.
- Write to a temporary name and rename at the end, so a stopped run never leaves a broken video that looks finished.
- If ffmpeg is missing, say so and how to install it.

## How we will know it works

| Check | Pass |
|---|---|
| Strum finder on the test song | at least 95% of the 726 approved strums found within 20 ms, and no more than 5% extra |
| Strums on three more songs | the user listens to the click versions; about three clearly wrong clicks a minute or fewer |
| Each visual against its sketch | same timings, eight moments each at 540 x 960; average difference under 2 levels out of 255, and no difference visible side by side |
| The curl, Circles and ring figures on new songs | approved by eye, because their rules are new |
| Sound and picture | a strum at the start and one at the end both line up within one frame in the finished MP4 |
| Flicker | flashing faster than three times a second covers no more than 2% of the picture |

For the sketch comparison, The curl takes the sketch's angles, Circles its six-bar length and One line its camera times and final size as test inputs. Section levels and melody also come from `notes.json`, so the drawing is tested apart from the new rules.

A flash is counted the way the sketches were measured: shrink the picture to 27 x 48, and count a rise and fall in relative brightness of at least 0.1 each. By that measure the five sketches scored between 0.1% and 1.5%. If a new song goes over 2%, soften that visual's strum glow for every song and check it by eye again.

The sketch pictures are made once in Chrome and stored with the tests; the tool never needs Chrome.

## Order of work

1. **Listen**, with the click version. *Stop: the user picks three more songs and checks the timing on all four.*
2. **One line**, from song to finished MP4, including ring figures. *Stop: the user watches it on a phone.*
3. The other four visuals. *Stop: the user watches each on two songs.*

Listening comes first because every visual depends on it. If it is not good enough on real songs, that has to be fixed before anything else is worth polishing.

## Left to the builder

File layout, error wording, video quality number, how many frames to draw at once, and the exact smoothing used for energy and height. Heavy runs on this Mac go through `~/.claude/mac-queue/run`.

## Reference files

`design/reference/`: `sketches.js` (the approved visuals; it also contains Echoes and The rings, which are not wanted), `notes.json` (the approved timings), and four Python scripts from the original analysis. `strum.py` and `strums.py` made the strum list, but read a beat and a saved analysis made earlier; the beat comes from `grid` in `refine.py`. The sections and melody in `notes.json` were made separately and are not needed by the tool. The matching song is `fractals3/track.mp3`; keep it private.
