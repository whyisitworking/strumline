# Tech debt

Things that work well enough for now and should be fixed later. Saving videos comes first in this project, so each entry says whether it touches saved videos.

**How to keep this up:** add an entry when you leave a known problem behind, with what is wrong, where, and what would fix it. Give it the next number and never use a number twice. When it is fixed, move it to "Fixed" with the date and commit.

## Open

| # | What | Touches saved videos | Since |
|---|---|---|---|
| 1 | The preview shows blocks when maximized | No | 30 December 2026 |
| 2 | Scenes are heavy at the full size of a laptop screen | Not measured | 30 December 2026 |
| 3 | A scene made large stays slow when it is shown small | No | 30 December 2026 |
| 4 | Speed was never measured on a quiet Mac | No | 30 December 2026 |
| 5 | Thin lines of the star chart may shimmer in a small window | No | 30 December 2026 |
| 6 | The ring in the lake can flicker just over the limit | Yes, kept on purpose | 30 December 2026 |

### 1. The preview shows blocks when maximized
- **Where:** `strumline/src/preview.rs`, `fitting` and `play`.
- **Why:** `minifb` enlarges by repeating pixels and has no setting for it. `fitting` adds to it by drawing only one pixel a point in large windows.
- **Fix:** replace `minifb` with `winit` and `wgpu`. The design is approved: `design/2026-12-30-preview-window-design.md` (local, not in git). HDR needs this window too.
- **Smaller fix:** the new window with smooth scaling, drawing at most at the size of the video. A maximized window is then a little soft.
- **Found out already:**
  - `winit` 0.30.13 with its ordinary `run_app`, not `pump_events`. It kept going in a simulated drag. A real drag was not tried.
  - Maximizing sends dozens of sizes in 0.3 s. Change the size of the pictures only when it has settled.
  - A covered window takes no pictures. Keep the last one, and show it again when the window is uncovered.
  - `minifb` does not manage colours. With sRGB in `wgpu` the preview may look a little different from now.

### 2. Scenes are heavy at the full size of a laptop screen
- **Where:** `strumline/src/stage/`.
- **Seen at 3024 x 1701, on a Mac that was not quiet:** hall 85 to 87 pictures a second, star chart 84 to 85, forest 79 to 80, lake 65 to 66, desert 56 to 67, rain window 54. Memory at most 2 to 4.2 GB.
- **Matters when:** 1 is fixed with full sharpness, or on a Mac with little memory. Large videos use the same code, but were not measured.
- **To try:** fewer drawing threads. Each seems to keep its own working pictures, so this may save memory without losing speed. Not tested.

### 3. A scene made large stays slow when it is shown small
- **Where:** `Stage::draw` in `strumline/src/stage/mod.rs`. The `lights` shader always covers the size that the `Stage` was made for.
- **Seen:** made at 3024 x 1701 and shown at 1920 x 1080, lake gave 48 to 85 pictures a second and desert 54 to 61. Made at 1920 x 1080, desert gave 87 to 92. The Mac was not quiet.
- **Matters when:** 1 is fixed, because its rule for slow scenes shows them smaller.
- **Fix:** light the scene at the size of the picture. Saved videos must stay the same: there both sizes are equal already.

### 4. Speed was never measured on a quiet Mac
- **Missing:** the six approved pairs in the preview window, and how long the pass before drawing (`survey.rs`) takes. On a very busy Mac the window took about 55 s to open.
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

## Fixed

Nothing yet.
