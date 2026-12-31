# Tech debt

Things that work well enough for now and should be fixed later. Saving videos comes first in this project, so each entry says whether it touches saved videos.

**How to keep this up:** add an entry when you leave a known problem behind, with what is wrong, where, and what would fix it. Give it the next number and never use a number twice. When it is fixed, move it to "Fixed" with the date and commit.

## Open

| # | What | Touches saved videos | Since |
|---|---|---|---|
| 2 | Scenes are heavy at the full size of a laptop screen | Not measured | 30 December 2026 |
| 3 | A scene made large stays slow when it is shown small | No | 30 December 2026 |
| 4 | Speed was never measured on a quiet Mac | No | 30 December 2026 |
| 5 | Thin lines of the star chart may shimmer in a small window | No | 30 December 2026 |
| 6 | The ring in the lake can flicker just over the limit | Yes, kept on purpose | 30 December 2026 |
| 7 | A maximized preview is a little soft | No | 30 December 2026 |
| 8 | HDR has no tests, and its flicker is measured as on an ordinary screen | Yes, HDR | 30 December 2026 |
| 9 | Strums are counted for `one-line` before close ones are joined | Yes, the video can stop | 30 December 2026 |
| 11 | A real lack of graphics memory was never tried | Only when it happens | 31 December 2026 |
| 12 | Two loud whole songs can be too loud together where the scene changes | Yes, their sound | 31 December 2026 |
| 13 | The ring can flicker well over the limit in the desert | Yes, some songs | 31 December 2026 |
| 14 | Titles are only in Latin letters | Yes, a title in other letters is refused | 31 December 2026 |

### 2. Scenes are heavy at the full size of a laptop screen
- **Where:** `strumline/src/stage/`.
- **Seen at 3024 x 1701, on a Mac that was not quiet:** hall 85 to 87 pictures a second, star chart 84 to 85, forest 79 to 80, lake 65 to 66, desert 56 to 67, rain window 54. Memory at most 2 to 4.2 GB.
- **Matters when:** the preview draws at the full size of the screen, or on a Mac with little memory. Large videos use the same code, but were not measured.
- **To try:** fewer drawing threads. Each seems to keep its own working pictures, so this may save memory without losing speed. Not tested.

### 3. A scene made large stays slow when it is shown small
- **Where:** `Stage::draw` in `strumline/src/stage/mod.rs`. The `lights` shader always covers the size that the `Stage` was made for.
- **Seen:** made at 3024 x 1701 and shown at 1920 x 1080, lake gave 48 to 85 pictures a second and desert 54 to 61. Made at 1920 x 1080, desert gave 87 to 92. The Mac was not quiet.
- **Matters when:** the preview shows slow scenes smaller.
- **Fix:** light the scene at the size of the picture. Saved videos must stay the same: there both sizes are equal already.

### 4. Speed was never measured on a quiet Mac
- **Missing:** the six approved pairs in the preview window.
- **Measured on 31 December 2026**, on a quiet M5 with a song of 179 s: one still in each scene, in seconds. "Again" is with what the pass before drawing (`survey.rs`) found out kept from the first time. That pass is most of the first start, and longest for the fern.

  | Scene and figure | 0.3.0 | First time | Again |
  |---|---|---|---|
  | lake, ring | 5.1 | 4.2 | 1.7 |
  | hall, ring | 5.4 | 4.3 | 1.8 |
  | forest, ring | 5.7 | 4.6 | 2.4 |
  | desert, ring | 5.3 | 4.5 | 1.8 |
  | desert, fern | 11.1 | 10.2 | 1.8 |
  | star-chart, ring | 3.6 | 1.9 | 0.7 |
  | star-chart, curl | 4.4 | 3.0 | 0.7 |
  | rain-window, ring | 3.6 | 0.6 | 0.6 |
- **Fix:** run the benchmarks when nobody is using the Mac. Ask first.

### 5. Thin lines of the star chart may shimmer in a small window
- **Where:** `strumline/src/stage/star_chart.wgsl`, in a window much smaller than the video.
- **Seen:** noted in a review, not looked at on a screen.
- **Fix:** look first. If it shimmers, draw larger and make the picture smaller.

### 6. The ring in the lake can flicker just over the limit
- **Where:** the bars of the ring and their glow, in `scene=lake`.
- **Seen:** 2.1% in a whole song at 1920 x 1080, where the limit is 2%. It was over for one picture. `compose` gave 1.9% at the same moment.
- **Decided:** the user keeps the look as it is. The program still prints "TOO MUCH" for such a song.
- **Fix, if it matters later:** dim the ring a little in the lake only.

### 7. A maximized preview is a little soft
- **Where:** `fitting` in `strumline/src/preview.rs` never draws larger than the video. The window enlarges it smoothly.
- **Fix:** draw as many pixels as the window has. Needs 2 and 3 first.

### 8. HDR has no tests, and its flicker is measured as on an ordinary screen
- **Where:** `strumline/src/bright.rs`, and `write` in `strumline/src/video.rs`.
- **Why it matters:** in HDR a flash is brighter, so the limit of 2% may be too kind. The test song reached 3.9% in a 10-second part of the lake with the ring, where the ordinary video of that part had 2.8%.
- **Fix:** tests for the colours, the brightness and the file, and a limit of its own for HDR.

### 9. Strums are counted for `one-line` before close ones are joined
- **Where:** `visuals` in `strumline/src/pick.rs` and `plan` in `strumline/src/several.rs` count all strums. `OneLine::from_timing` in `strumline/src/one_line.rs` first joins those less than 0.03 s apart, and counts then.
- **Matters when:** a song in a playlist has just over 81 strums and some are very close. It passes the check, or `one-line` is picked for it, and the run stops only when that song is drawn.
- **Fix:** count the joined strums in all three places.

### 11. A real lack of graphics memory was never tried
- **Where:** `finish` in `strumline/src/stage/gpu.rs`, and `write` in `strumline/src/video.rs`.
- **Why it matters:** the run should end with a clear message and keep its finished pieces. The tests use an error made on purpose and a texture that is too large. The stamp was tried once by hand with a wrong number, and has no test of its own.
- **Fix:** try 3840 x 3840 in HDR with two scenes on a Mac with 8 GB, and look at the message.

### 12. Two loud whole songs can be too loud together where the scene changes
- **Where:** `write_sound` in `strumline/src/several.rs` adds the end of one song to the start of the next, for 1.5 s normally. Songs cut with `part=` fade there, whole songs do not.
- **Matters when:** a whole song is still loud at its very end and the next one starts loud. The sum can go over the loudest a file can hold, and crackle. Not heard so far. In the 12 songs of Side B it cannot happen: the loudest end and the loudest start together reach under half of what fits.
- **Fix:** turn both down only as far as needed while they overlap. Do not fade whole songs there: the user decided on 31 December 2026 that they stay as recorded.

### 13. The ring can flicker well over the limit in the desert
- **Where:** `visual=ring` with `scene=desert`, where the ring lights nearly the whole ground.
- **Seen:** 5.6% in "Foggy Pier After Dusk" in `violet`, in the trial with 11 songs of Side B. The limit is 2%. Version 0.2.0 has the same ring and desert. `glow=0.5` only brings it to 4.2%, but `light=0.5` to 0.9%, and `unfurl` in place of the ring gives 0.2%.
- **Matters when:** `strumline` picks the figures itself, so a playlist can get this pair. The program prints "TOO MUCH" with the time.
- **Fix:** soften how fast the light of the ring rises and falls in the desert, or do not pick the ring there. Both change how videos look, so ask first.

### 14. Titles are only in Latin letters
- **Where:** `set` in `strumline/src/title.rs`, the only function that knows the font.
- **Decided:** the user wants Latin letters for now, and Indian scripts to be easy to add.
- **Fix:** add the fonts, and let `set` choose one by the letters. `harfrust` already joins letters as such scripts need.

## Fixed

| # | What | When |
|---|---|---|
| 1 | The preview shows blocks when maximized | 30 December 2026, "Show HDR in a new preview window" |
| 10 | A playlist in a scene can run out of graphics memory after it has started | 31 December 2026, "Let each song of a playlist have its own scene" |
