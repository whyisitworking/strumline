---
name: strumline
description: Make a music video from a song with the strumline command on a Mac. Glowing lines follow the strums, alone on black for Shorts and Reels, or in a scene they light - lake, forest, hall, rainy window, desert or star chart. Use when the user wants a music video, visualiser or lyric-free visual for a song, wants several songs in one video, or mentions strumline.
---

# strumline

`strumline` listens to a song and saves a video of a glowing figure that follows the strums, with the sound of the song. On black the video is 1080 x 1920. In a scene, which the figure itself lights, it is 1920 x 1080. Everything runs on this Mac, and the song is not uploaded.

## Before the first video

Run `command -v strumline`. If it is missing, ask the user whether to install it, because this also adds Rust and ffmpeg with Homebrew when they are missing. It takes a few minutes and works only on a Mac:

```bash
curl -fsSL https://raw.githubusercontent.com/whyisitworking/strumline/main/install.sh | bash
```

If a setting below is refused as unknown, the command is old: `strumline update`.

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

Settings are written `name=value`, options start with `--`. **Where a setting stands matters:**

```bash
strumline hdr=on fps=30 "Song.mp3" visual=ring scene=lake part=0:40-1:20 --draft
#         whole video    song       the figure and its scene              options
```

| Before the song | Meaning |
|---|---|
| `width=1920 height=1080` | Another size, even numbers from 240 to 3840 |
| `fps=30` | Normally 60 |
| `hdr=on` | Light brighter than white, for HDR screens. Only when the user wants HDR |
| `out=FILE.mp4` | Another name or place. If the file is there, it needs `--force` |

| After the song | Meaning |
|---|---|
| `part=0:40-1:20` | Only this part. `part=0:40-end` goes to the end |
| `size=1.2` | Figure a fifth larger, in a scene. `x=` and `y=` (0 to 1) move its middle |
| `light=0.6` | How brightly the figure lights the scene, 0.3 to 2. Normally 1 |
| `haze=1.5` | How much mist, in a scene: 0 is clear air, 1 normal, 2 the most. Nothing in the star chart |
| `glow=0.5` | How much the figure brightens on a strum: 0 is a steady light, 1 normal, 1.5 the most. Also on black. In the lake, forest, hall and desert, high values darken quiet moments instead of brightening loud ones |
| `strums=guitar.wav` | Find the strums in a separate track of the same song |
| `title="Porch Light"` | Shown for about 7 seconds as the song starts, exactly as written. Latin letters only, with accents |
| `filename=on` | Shows the name of the file, without its ending, where there is no `title`. Normally `off`. Before the first song it is for all songs |

| Option | Meaning |
|---|---|
| `--still 0:50,1:10` | Save pictures of these moments instead of a video, and look at them. Not with `hdr=on` |
| `--draft` | Half size and 30 frames a second, for a quick look |
| `--preview` | Play it live in a window, with sound. It runs until the user closes the window, so start it in the background, and only when the user wants it |
| `--at 1:10` | With `--preview`: start at this moment of the song |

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
2. Run it without `--check`, in the background. It saves `<folder>-lake.mp4`, or `<folder>-mix.mp4` with several scenes, and `<folder>.playlist` next to the songs.
3. To change something, edit the `.playlist` file and run `strumline "<folder>.playlist" --force`. Only what changed is drawn again. A stopped run continues with the same command.

Settings before the first song are for all songs, others for the song before them. `join=6` sets the seconds of change into a song (1 to 20, normally 4, or 14.5 where the scene changes), `part=0:20-end` uses a part, `out=FILE` names the video. `width=1920 height=1080` before the first song sets the size, also on black, where the normal size is 1080 x 1920.

`scene=` after a song gives that song its own scene: `strumline "A.wav" scene=lake "B.wav" scene=forest`. One place fades into the other over the seconds of `join`, and both songs are heard for about a tenth of it. With the normal 14.5 seconds, a song between two changes of scene must be at least 16 seconds long, 4 to come and 12 to go. For short parts, write a smaller `join`. Either every song has a scene or none has.

If the command and the `.playlist` file disagree, `strumline` stops. `--force` then starts the file afresh and keeps the old one as `.playlist.bak` (then `.bak2`, and so on): ask the user first, because the file may hold their changes.

## Good to know

- Without `out=`, the video goes next to the song, and one of the same name is replaced without asking.
- `one-line` needs a part with at least 81 strums. If it refuses, use a longer part or another figure.
- In wide videos, figures that reach far (fern, unfurl, one-line) spread out and fade towards the sides. In tall and square videos they are cut at the sides of a tall page, with soft edges. In the hall the window frame hides the cut, in every shape.
- In 3D scenes the light comes from where the figure normally stands. Small moves look right; with a large change of `x` or `y` the light no longer fits. Check a still.
- In the forest, two thin trunks stand in front of the figure on purpose. Near things hide it in the other 3D scenes as well.
