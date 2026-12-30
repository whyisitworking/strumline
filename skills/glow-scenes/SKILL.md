---
name: glow-scenes
description: Use to make a music video from a song with strumline and compose - glowing lines that follow the strums, alone on black or in a scene they light, such as a lake, forest, hall, rainy window, desert or star chart. Also when a glowing figure on black needs a background, when the `strumline` or `compose` command is mentioned, or when a new background scene is wanted.
---

# Glow scenes

Two commands turn a song into a music video:

1. `strumline` listens to the song and draws a glowing figure on black that follows the strums, 1080 x 1920. That is already a finished video for Shorts and Reels.
2. `compose` puts the figure into a scene that the figure itself lights, 1920 x 1080, with the sound of the clip.

Both run on this Mac and work from any folder. If one is missing, see "Install or update". Blender is only used to build a new 3D scene.

## Make a video

```bash
strumline "Song.mp3" --visual ring          # saves Song-ring.mp4 next to the song
compose "Song-ring.mp4" --scene lake        # saves Song-ring-lake.mp4 next to the clip
```

Visuals: `unfurl`, `curl`, `one-line`, `fern`, `circles`, `ring`. `--draft` makes a quick half-size video, `--from 0:40 --to 1:20` only a part, `--preview` plays it live in a window for the user. `strumline --help` lists the rest.

| Scene | What it is | Figure in the sample |
|---|---|---|
| lake | Mountain lake under stars, figure mirrored in the water | ring |
| forest | Misty clearing at night | fern |
| hall | Concrete hall, figure in a far window, one person | unfurl |
| rain-window | Raindrops on glass over a city | one-line |
| desert | Dunes under the Milky Way | curl |
| star-chart | Gold ink on dark blue paper, turning slowly | circles |

Each has a picture in `scenes/<name>/sample.jpg`. **They are finished: use them as they are, and change one only when the user asks for that.** Any figure can go in any scene. `compose --scenes` lists them, with any added later.

| Option | Meaning |
|---|---|
| `--still 0:50,1:10` | Save pictures instead of a video. Takes seconds; use it first for any new pairing |
| `--from 0:40 --to 1:20` | Only this part. It looks the same as that part of the whole video. The times go into the file name |
| `--size 1.2` | Figure a fifth larger. `--x` and `--y` (0 to 1) move its middle |
| `--fps 60` | Smoother, larger file, about twice the time. Default 30 |
| `--out FILE`, `--force` | Where to save (a file or a folder); replace an existing file. Stills add their time to the name: `x.png` becomes `x-0m50.png` |

## Steps for a whole song

1. Agree on the visual and the scene. If the user has no wish, use a pairing from the table.
2. Make the figure with `strumline`, in the background: it draws the whole song at 60 frames a second.
3. For a pairing the user has not seen, make stills with `compose --still` at a quiet and a loud moment and look at them.
4. Start the video in the background; a 3-minute song takes about 3 minutes and 500 MB on a fast Mac.
5. Read the last lines. Flicker must be at most 2%. If it is more, tell the user and give the time it names.
6. Give the user the video to judge. Do not upload or commit songs and videos unless the user asks. Posting a song needs the rights to it.

## Several songs in one video

`strumline` does this alone, without `compose`:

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
- In 3D scenes the light comes from where the figure normally stands. Small moves look right; with a large `--x` or `--y` the light no longer fits. Check a still.
- In the forest, two thin trunks stand in front of the figure on purpose. Near things hide it in the other 3D scenes as well.
- Wide clips work too, and sit in the middle.

## New scene

Read `references/new-scene.md`. A scene is one folder in `scenes/`; the tool finds it by itself.

## Install or update

`strumline update` updates both commands and this skill. Scenes the user added stay. If `strumline` is missing, ask the user before running the installer from https://github.com/whyisitworking/strumline. `compose` needs a Mac with Apple silicon.
