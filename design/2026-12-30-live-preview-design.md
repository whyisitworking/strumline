# Live preview: short design

Status: approved 30 December 2026.

## Why
See and hear a visual with a song before spending time on a render. The tool stays a very easy command-line binary.

## What it does
`strumline "Song.mp3" --visual curl --preview` opens a window and plays the visual with the song. Without `--preview`, the same command renders the video, as now.

- `--from` and `--to` stay optional: without them, the whole song. `--colour` and `--strums-from` work too.
- Keys: Space pauses and plays, Left and Right jump 5 seconds, Esc or closing the window quits.
- At the end it stops on the last picture. Space plays it again from the start.
- No video is saved. The strum timings are saved as now, so the render that follows does not listen again.
- The terminal prints the keys once.

## Approaches
1. **Own window in the tool. Chosen by the user.** Full control over jumping, one binary, more work.
2. Pipe to ffplay. Little code, but no proper jumping, and not every ffmpeg install has it.
3. A browser page. Not the simple window asked for.

## How (my calls)
- The window is 540 x 960 and aims for 60 frames a second. It uses the same `picture()` as the render, so the look is the same apart from size.
- The sound is the clock: each picture is drawn for the moment being heard. If drawing falls behind, pictures are skipped and the sound never waits.
- Several threads draw a few pictures ahead. A jump throws those away.
- New code in `src/preview.rs`, with small libraries for the window and the sound. Exact ones are chosen in the plan, after reading their docs.
- `--preview` with `--draft` is refused, since a draft is a kind of render.
- If there is no sound device or no screen, it says so plainly and stops.

## Not included
Microphone or other apps' sound, sliders, changing the visual or colours while it plays, full screen, saving from the window. Tested on this Mac only.

The preview does not judge flicker, because it may skip pictures. That is still checked on the finished video.

## Done when
- All six visuals play in time with the sound, with pause, jump, end and quit working. Speed is measured for each one.
- Rendered videos and the picture tests are unchanged.
- Clock, jump and end-of-song logic have tests that need no window.

This replaces "a window" and "live playback" in the "Not included" line of the first design.
