<div align="center">

# strumline

**Turn a song into a music video of glowing lines that follow the strums.**

[![CI](https://github.com/whyisitworking/strumline/actions/workflows/ci.yml/badge.svg)](https://github.com/whyisitworking/strumline/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/whyisitworking/strumline)](https://github.com/whyisitworking/strumline/releases/latest)
[![License: MIT](https://img.shields.io/github/license/whyisitworking/strumline)](LICENSE)
![Platform: macOS](https://img.shields.io/badge/platform-macOS-lightgrey)

<img src="docs/images/hero.webp" width="860" alt="Six scenes in turn: a lake, a forest, a desert, a hall, a rainy window and a star chart, each lit by a glowing figure that moves with the music">

</div>

strumline listens to a song, finds the strums, and draws a figure that moves and glows with them. You can post that figure as it is, or place it in a scene where it is the light. Everything runs on your Mac, and no song leaves it.

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/whyisitworking/strumline/main/install.sh | bash
```

You need [Homebrew](https://brew.sh). The installer uses it to add Rust, ffmpeg and uv if they are missing.

| You get | What it does | Runs on |
|---|---|---|
| `strumline` | Draws the figure on black: 1080 × 1920, 60 fps, for Shorts and Reels | Any Mac |
| `compose` | Puts the figure in a scene that it lights: 1920 × 1080, for YouTube | Apple silicon |
| `glow-scenes` | A [Claude Code](https://claude.com/claude-code) skill that runs both for you | Apple silicon |

To update all three, run `strumline update`.

## Quick start

```bash
strumline song.mp3 visual=ring --preview   # play it live in a window
strumline song.mp3 visual=ring             # save song-ring.mp4
compose song-ring.mp4 --scene lake         # save song-ring-lake.mp4
```

Or ask Claude Code:

> Make a music video of song.mp3 with the ring in the lake scene.

## Figures

Choose one with `visual=`. Without it, you get `ring`.

| `ring` | `unfurl` | `curl` |
|:---:|:---:|:---:|
| <img src="docs/images/ring.webp" width="250" alt="A ring of red bars that jump with the sound"> | <img src="docs/images/unfurl.webp" width="250" alt="A pink and gold star pattern that unfolds"> | <img src="docs/images/curl.webp" width="250" alt="A blue line that curls up into a dragon curve"> |
| **`one-line`** | **`fern`** | **`circles`** |
| <img src="docs/images/one-line.webp" width="250" alt="One line that winds along and changes colour"> | <img src="docs/images/fern.webp" width="250" alt="A green spiral that grows small curls"> | <img src="docs/images/circles.webp" width="250" alt="A golden curve drawn by turning circles"> |

`one-line` turns a corner on every strum, so it needs a part of the song with at least 81 strums.

## Colours

Every figure has its own colours, and can be drawn in one of ten palettes instead.

<img src="docs/images/palettes.webp" width="860" alt="All six figures in ten palettes: ember, coral, dusk, rose, violet, moonlight, frost, lagoon, moss and honey">

```bash
strumline song.mp3 visual=ring colour=ember               # save song-ring-ember.mp4
strumline song.mp3 visual=fern colour="#ff5a3c+#ffc9a8"   # your own colours
```

Give one to five codes, joined with `+`. The first is the main colour, and the others follow through the figure. A code gives the colour, not the brightness: the figure keeps its glow, so black gives a grey figure.

In a scene, the figure lights everything around it in these colours. The sky keeps its own.

## Scenes

Choose one with `--scene`. Any figure works in any scene.

| `lake` | `forest` | `hall` |
|:---:|:---:|:---:|
| <img src="skills/glow-scenes/scenes/lake/sample.jpg" width="270" alt="A mountain lake under stars that mirrors the figure"> | <img src="skills/glow-scenes/scenes/forest/sample.jpg" width="270" alt="A misty forest clearing at night"> | <img src="skills/glow-scenes/scenes/hall/sample.jpg" width="270" alt="A concrete hall with the figure in a far window"> |
| **`rain-window`** | **`desert`** | **`star-chart`** |
| <img src="skills/glow-scenes/scenes/rain-window/sample.jpg" width="270" alt="Raindrops on a window over a city"> | <img src="skills/glow-scenes/scenes/desert/sample.jpg" width="270" alt="Dunes under the Milky Way"> | <img src="skills/glow-scenes/scenes/star-chart/sample.jpg" width="270" alt="Gold ink on a dark star chart"> |

You can also [build your own scene](skills/glow-scenes/references/new-scene.md). Updates keep it.

## Several songs in one video

Give the songs in order. Each can have its own figure and colours, and the figures change smoothly from one song to the next in the same scene.

```bash
cd "Night songs"
strumline scene=lake "Song A.wav" visual=ring colour=ember "Song B.wav" "Song C.wav" part=0:30-end
```

This saves `Night songs-lake.mp4` and `Night songs.playlist` next to the songs. Settings before the first song are for all songs, and settings after a song are for that song. A song without a figure or colours gets some that differ from its neighbours'.

The playlist file is plain text, and you can change it:

```
scene=lake

"Song A.wav"  visual=ring  colour=ember
"Song B.wav"  visual=fern  colour=moonlight
"Song C.wav"  visual=curl  colour=moss     part=0:30-end
```

Then run `strumline "Night songs.playlist" --force`, where `--force` replaces the old video. Only the parts that changed are drawn again. If you stop a run, the same command continues it.

| Setting | What it does |
|---|---|
| `join=6` | Seconds of change into this song, from 1 to 10. Normally 4. The sound of the songs does not overlap |
| `part=0:20-0:50` | Use only this part of the song. `part=0:20-end` goes to its end |
| `strums=guitar.wav` | Find the strums in a separate track of the same song |
| `out=evening.mp4` | Where to save the video. Stands before the first song |
| `width=1920 height=1080` | The size of the video, on black or in a scene. Stands before the first song |

`join`, `part` and `strums` can also stand before the first song. `part`, `strums`, `out`, `width` and `height` work for a single song too. Without a size, videos on black are 1080 × 1920 and those in a scene 1920 × 1080.

Add `--check` to see the times, figures and colours without drawing. Finished pieces are kept in a folder ending in `.parts`, which you can delete at any time.

## Useful options

`visual=` and `colour=` are settings: they describe the video, and stand after the song. Options start with `--`.

| Option | Command | What it does |
|---|---|---|
| `--from 0:20 --to 0:50` | both | Use only this part |
| `--draft` | `strumline` | Half size and 30 fps, for a quick look |
| `--colour 120` | `strumline` | Turn the figure's own colours round the colour wheel, in degrees |
| `--strums-from guitar.wav` | `strumline` | Find the strums in a separate track of the same song |
| `--still 0:50,1:10` | `compose` | Save pictures at these times instead of a video |
| `--size 1.2` | `compose` | Make the figure larger or smaller |
| `--fps 60` | `compose` | Smoother video; takes about twice as long |

In `strumline`, `--from`, `--to`, `--colour` and `--strums-from` cannot be used together with settings. Use `part=` and `strums=` instead: `strumline song.mp3 visual=ring part=0:20-0:50`.

`strumline --help` and `compose --help` list the rest. In the preview, space pauses, the left and right arrows jump, and Escape closes.

`strumline listen song.mp3` saves a copy of the song with a click on every strum, so you can hear what it found.

## How it works

1. **Listen.** strumline finds the beat, the strums and how hard the sound hits, and saves the timings next to the song.
2. **Draw.** Each figure is a curve worked out from those timings and drawn with [Skia](https://skia.org).
3. **Light.** The 3D scenes were photographed 40 times in Blender, each time lit by a different patch of the figure. For every frame, `compose` adds those pictures in the figure's current colours on the graphics chip, so the light on the water or the trees really comes from the music.

`compose` also measures flicker, and tells you if too much of the picture flashes fast.

## Uninstall

```bash
rm -rf ~/.local/bin/strumline ~/.local/bin/compose ~/.claude/skills/glow-scenes ~/.cache/strumline ~/.cache/strumline-replaced
```

This also removes scenes you added.

## Contributing

Bug reports and new scenes are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains the code and how to test it.

## License

[MIT](LICENSE). It covers the code and the scenes, not your music: to post a video, you need the rights to its song.
