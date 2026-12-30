---
name: glow-scenes
description: Use to make a music video from a song with strumline - glowing lines that follow the strums, alone on black or in a scene they light, such as a lake, forest, hall, rainy window, desert or star chart. Also when the `strumline` command is mentioned.
---

# Glow scenes

`strumline` listens to a song and draws a glowing figure that follows the strums, with the sound of the song. On black the video is 1080 x 1920, for Shorts and Reels. In a scene, which the figure itself lights, it is 1920 x 1080.

It runs on this Mac and works from any folder. If it is missing, see "Install or update".

## Make a video

```bash
strumline "Song.mp3" visual=ring              # saves Song-ring.mp4 next to the song
strumline "Song.mp3" visual=ring scene=lake   # saves Song-ring-lake.mp4
```

Visuals: `unfurl`, `curl`, `one-line`, `fern`, `circles`, `ring`. Colours: `colour=` with `ember`, `coral`, `dusk`, `rose`, `violet`, `moonlight`, `frost`, `lagoon`, `moss`, `honey`, or codes such as `"#ff5a3c+#ffc9a8"`; without it the figure keeps its own.

| Scene | What it is | Figure in the sample |
|---|---|---|
| lake | Mountain lake under stars, figure mirrored in the water | ring |
| forest | Misty clearing at night | fern |
| hall | Concrete hall, figure in a far window, one person | unfurl |
| rain-window | Raindrops on glass over a city | one-line |
| desert | Dunes under the Milky Way | curl |
| star-chart | Gold ink on dark blue paper, turning slowly | circles |

Any figure can go in any scene. New scenes cannot be added for now: if the user wants one, say so.

Settings are written `name=value`, options start with `--`:

| Write | Meaning |
|---|---|
| `--still 0:50,1:10` | Save pictures instead of a video. Use it first for any new pairing |
| `--draft` | Half size and 30 frames a second, for a quick look |
| `--preview` | Play it live in a window for the user |
| `part=0:40-1:20` | Only this part. `part=0:40-end` goes to the end |
| `size=1.2` | Figure a fifth larger, in a scene. `x=` and `y=` (0 to 1) move its middle |
| `hdr=on` | Before the song. Light brighter than white, for HDR screens. Only when the user wants HDR |
| `fps=30`, `width=1920 height=1080`, `out=FILE` | Before the song. Normally 60 frames a second |

`strumline --help` lists the rest. If something is written wrongly, the message says how to write it.

## Steps for a whole song

1. Agree on the visual and the scene. If the user has no wish, use a pairing from the table.
2. For a pairing the user has not seen, make stills with `--still` at a quiet and a loud moment and look at them.
3. Start the video in the background; in a scene, a 3-minute song takes 3 to 4 minutes and 500 MB on a fast Mac.
4. In a scene, read the last lines. Flicker must be at most 2%. If it is more, tell the user and give the time it names.
5. Give the user the video to judge. Do not upload or commit songs and videos unless the user asks. Posting a song needs the rights to it.

## Several songs in one video

```bash
strumline scene=lake "Song A.wav" visual=ring colour=ember "Song B.wav" "Song C.wav" --check
```

1. Run it with `--check` first and show the user the table of times, figures and colours. `auto`, or no setting, picks figures and colours that differ between neighbours.
2. Run it without `--check`, in the background. It saves `<folder>-lake.mp4` and `<folder>.playlist` next to the songs.
3. To change something, edit the `.playlist` file and run `strumline "<folder>.playlist" --force`. Only what changed is drawn again. A stopped run continues with the same command.

Settings before the first song are for all songs, others for the song before them. `join=6` sets the seconds of change into a song (1 to 10), `part=0:20-end` uses a part, `out=FILE` names the video. `width=1920 height=1080` before the first song sets the size, also on black, where the normal size is 1080 x 1920.

If the command and the `.playlist` file disagree, `strumline` stops. `--force` then starts the file afresh and keeps the old one as `.playlist.bak` (then `.bak2`, and so on): ask the user first, because the file may hold their changes.

## Good to know

- Tall figures that are cut at the sides (fern, unfurl, one-line) get soft edges automatically, except in the hall, where the window frame hides the cut.
- In 3D scenes the light comes from where the figure normally stands. Small moves look right; with a large change of `x` or `y` the light no longer fits. Check a still.
- In the forest, two thin trunks stand in front of the figure on purpose. Near things hide it in the other 3D scenes as well.

## Install or update

`strumline update` updates the command and this skill. If `strumline` is missing, ask the user before running the installer from https://github.com/whyisitworking/strumline. Scenes need a graphics chip, which every Mac but some virtual ones has. There was a second command, `compose`, for scenes; it is gone, and the update moved scenes the user had added to `~/.cache/strumline-replaced/`.
