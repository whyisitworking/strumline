# Review of the four new visuals (Unfurl, The curl, The fern, Circles)

Scope: `strumline/src/{unfurl,curl,fern,circles,draw,main}.rs` and `strumline/tests/{visuals,common}.rs`. Reviewed 2026-12-30. No project file was changed except this one. All experiments ran in a copy; no jobs of this review are left running or queued.

**Verdict: request changes.** Nothing crashes and no frame is corrupt. Fix 1 (The curl on short parts), and settle 2 (flashing in The curl) with a like-for-like measurement, before anyone judges the videos. If the user is only judging full three-minute songs, 1 does not affect them. 3 and 4 are visible but come from the approved sketch, so they are the user's choice. The rest can wait.

Counts: 0 critical, 1 high, 5 medium, 4 low. One of the mediums (2) is an open question.

## Fix or settle before judging

### 1. HIGH: The curl snaps open and shut on short parts that are full
- Where: `strumline/src/curl.rs:56` (`long = (0.08 * end).max(4.0)`), used at line 62.
- Input: energy 1.0 throughout, a strum every 0.24 s. The opening and closing eases last only 4 s for anything under 50 s.
- Wrong result, measured:

| Song | Fastest angle change | Fastest camera turn |
|---|---|---|
| Approved sketch | 9 deg/s | 41 deg/s |
| Four real songs, about 3:00 | 10 to 14 | 44 to 60 |
| 60 s, full | 30 | 106 |
| 10, 20 or 30 s, full | 36 | 114 |

- The design asks for easing over 8-10 seconds, and the project's own test calls 25 deg/s "snaps shut". That test only uses a 120 s song with a quiet start.
- At 5 s the two eases overlap, so a full part reaches only 37 degrees instead of 99.
- The camera turn mostly cancels the curve's own turn, so the speed seen on screen is less extreme: 238-252 units/s against 59 in the sketch.
- Confirmed by running.
- Fix: limit the speed, not just the time. For example, make `long` about 10 s or more where the song allows, and for shorter parts lower the angle that is reached so the rate stays below about 15 deg/s. Test 10, 30 and 60 s with energy 1.0.

### 2. MEDIUM, OPEN QUESTION: The curl may break the 2% flashing limit
- Where: `strumline/src/curl.rs:142-164` and the angles from `from_timing` (53-66).
- Measured by shrinking to 27 x 48 and counting a block as bad if it has more than three flashes (rise and fall of at least 0.1 in relative brightness) in any one second of the whole song:

| | Unfurl | The curl | The fern | Circles |
|---|---|---|---|---|
| Hum Tum | 0.08% | 9.6% | 0% | 2.6% |
| Say Jambo | 0.69% | 17.8% | 0% | 3.0% |
| Running Through The Night | 0.08% | 12.4% | 0% | 2.7% |
| test song | 0.93% | 14.8% | 0% | 3.2% |

- The numbers are confirmed, but **that the limit is broken is not**. The design does not say whether blocks are added up over the whole song, as here, or taken second by second. My count may be stricter than the one that gave the sketches 0.1-1.5%, and I did not run the sketch's own curl through it. The Circles figures, just over 2%, are therefore weak evidence.
- Next step: run the same counter on `Curl::new` with the sketch's angles and on `Curl::from_timing` for the test song. If only the second is high, the new angles are the cause. If both are, the counter is stricter. If the limit really is broken, soften the strum glow as the design says.
- No test covers this check for these visuals.

## Visible, but the approved sketch does the same

### 3. MEDIUM: Circles repaints trail already drawn, once a second, after each flower change
- Where: `strumline/src/circles.rs:75-77`.
- Each of the 20 trail pieces takes one hue from its newest point. When that point enters a new flower, the whole piece, about 1 s of line drawn in the old colour, changes colour in one frame. The next piece follows about a second later, all the way down the trail.
- Input and result: 60 s, no strums, flowers changing at 20 and 40 s. The frames at 41.00, 41.98, 42.97 and 43.93 s change 2.5 to 3 times as much as their neighbours. The four songs show the same kind of jump, 2.4 to 3.2 times. The timing in the 60 s run confirms the cause; I did not trace each jump in the songs.
- Fix: split a piece where it crosses a flower boundary and give each side its own hue.

### 4. MEDIUM: The fern's small leaves all appear in one frame
- Where: `strumline/src/fern.rs:74` (`r > 110.0`).
- Input and result: one strum at 1.0 s. Its 13 leaves appear at full size at 6.19 s, 5.19 s after the strum. 251 pixels change by more than 40 levels in that frame, against 35 to 45 in the frames around it. The longest leaf is about 15 units. Every strong strum does this.
- Confirmed by running.
- Fix: multiply leaf length by something like `ease((r - 100.0) / 30.0)` so they grow in. Check that the sketch comparison still passes, or ask the user, since this changes the approved look slightly.

### 5. LOW: Circles' wheel rings change size in one frame at each flower change
- Where: `strumline/src/circles.rs:41-50`.
- Result: from flower 1 to 2 the first ring goes from 154 to 141 units and the second from 55 to 59; their edges sit 12.3 and 8.3 units away at the change. The light itself jumps 2 to 4 units if a strum is sounding, because the stretch differs between flowers, and 0 if not.
- Confirmed by running. The rings are faint, so this is easy to miss.
- Fix: blend the wheel sizes over about half a second around the change, or fade the rings there.

## Can wait

### 6. MEDIUM: Several tests pass when the thing they should check is broken
I broke the copy one way at a time and ran `visuals` and `one_line`. **All tests still passed** with each of these:

| Broken on purpose | Why nothing noticed |
|---|---|
| Unfurl ignores the song's energy | no test looks at `Unfurl::from_timing` with changing energy |
| `Curl::from_timing` drops every strum | its test checks only angles |
| Circles without strum rings | sketch difference is only 0.08-0.11, far under the limit of 2 |
| The fern without any leaves | difference 1.3-1.9 at the moments I printed, still under 2 |
| Flowers aimed at 60 s instead of 23 s | the test accepts any whole number of flowers |
| `colour()` and `hsl()` ignore the turn | no test checks `--colour` |
| The fern ignores the turn | the same |

- The cause for the sketches is `tests/common.rs:88`: `worst < 2.0` on mostly black pictures. An entirely black picture scores only 1.6 against the curl's sketch at 20 s. Real differences are at most about 0.01, so use `worst < 0.05`; that catches the missing rings and leaves.
- Add: flower length near 23 s; Unfurl larger at energy 1 than 0; a `from_timing` picture that differs with and without strums; and a colour test. For colour, a turn of 120 must equal the picture with red, green and blue swapped round. That holds exactly today for all four visuals.
- Caught properly: Unfurl without travelling lights, the curl without lights or with a broken camera, strums 0.1 s late, a black picture.

### 7. MEDIUM: The curl's easing test misses short and loud songs
- Where: `strumline/tests/visuals.rs:78-91`. With 60 s of energy 1.0 the rate is 29.7 deg/s, over the test's own limit of 25. Same root cause as 1; add those cases with that fix.

### 8. LOW: The number of flowers is not always the closest to 23 seconds
- Where: `strumline/src/circles.rs:29`. Rounding `end / 23` is not the same as choosing the length nearest 23.
- 34 s gives one flower of 34 s; two of 17 s are closer. 56 s gives two of 28 s; three of 18.7 s are closer. It affects about 30.7-34.5 s and 55.2-57.5 s.
- Confirmed by running. Fix: compare the two neighbouring counts by `(end / n - 23).abs()`.

### 9. LOW: Circles is very fast on parts of 5 to 10 seconds
- Where: `strumline/src/circles.rs:28-31`. One whole flower is squeezed in, so the light moves up to 27 units a frame at 5 s and 16 at 10 s, against 9 for a three-minute song.
- Confirmed by running. It follows the design's rule, so it is a design choice: for example, a minimum length for this visual, or fewer wheels for short parts.

### 10. LOW: Small edge cases
- A strum in the first moments makes `sway(0)` greater than 0, while `sway` of any negative time is 0 (`draw.rs:125-131`). The curl's creases (`curl.rs:102`) and Unfurl's forks (`unfurl.rs:52`) look back in time, so each gives a small jolt in the opening second. The size, about 106 units/s or 2 units a frame at 0.1 s, was measured in the curl; the cause, and Unfurl, are by reading. Fix: use `sway(t.max(0.0))` for the look-back, or fade the sway in.
- Energy shorter than the song leaves the curl at its last angle, so it never lets go: 10 s of energy in a 60 s song ends at 99 degrees. Empty energy gives a straight line. This needs a hand-edited timing file; a normal run always writes enough. Confirmed by running. Fix: apply the opening and closing eases by time in the angle function, not per energy value.

## Checked and fine
- **Sketches:** all 32 comparisons repeat, at 0.0093 or less.
- **Crashes:** 226,560 frames, four visuals, no panic. Lengths 1 to 30 s; no strums, strums at both ends, 100 strums a second; energy empty, one value, all 0, all 1, flickering; colour 0 and -725. No frame came out dark.
- **The curl's camera:** no flips. The curve stays clearly longer one way than the other at every angle from 4 to 104, so the 180-degree unwrapping is safe over three minutes. It stays inside the sides, apart from reaching 271 of 270 units on the last frame of a 30 s full part.
- **Colour:** exact on all four. 360 equals 0, and -90 equals 270.
- **The fern:** curls are well off the picture when they are dropped.
- **Command line:** 5 s parts of all four with `--colour=-90 --draft`, and a 1 s Circles, gave valid files with the right frame count and equal sound and picture length.
- **Speed:** 7 to 20 ms for a full-size frame with 20 strums a second.

## Not checked
- Nobody has watched these videos as part of this review; jumps were measured, at 270 x 480.
- `figure.rs`, `one_line.rs` and `video.rs` belong to the other reviewer.
- Type checks came from the compiler; no separate lint was run.

The measuring program and its full output are in `/var/folders/33/sz56lfn16v1809q_6bjq04j80000gn/T/tmp.O0AZ1XmTZx/strumline/examples/diag.rs` and `/var/folders/33/sz56lfn16v1809q_6bjq04j80000gn/T/tmp.O0AZ1XmTZx/out.txt` (temporary; macOS may clear them).
