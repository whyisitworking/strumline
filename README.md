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

- **Six figures, in their own colours, ten palettes or colours of your own**
- **Six scenes** that the figure really lights, from a mountain lake to a star chart
- **Any shape** for Shorts, Reels or YouTube, up to 3840 pixels a side, at 60 fps
- **Your own mood**: how brightly the figure lights its scene, how much mist there is, and how strongly it glows on each strum
- **Several songs in one video**, each in its own scene if you like, with a smooth change from each to the next
- **Titles** that show the name of each song as it starts
- **HDR**, for lines that shine brighter than white
- **A live preview** that plays the figure with its song, in its scene, before you save anything

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/whyisitworking/strumline/main/install.sh | bash
```

You need a Mac with [Homebrew](https://brew.sh). The installer uses it to add Rust and ffmpeg if they are missing, then builds strumline, which takes a few minutes the first time.

| You get | What it does |
|---|---|
| `strumline` | The command that makes the videos |
| `strumline` skill | Teaches Claude Code, Codex and other coding agents to make the videos for you |

To update both, run `strumline update`.

## Quick start

```bash
strumline song.mp3 visual=ring --preview   # play it live in a window
strumline song.mp3 visual=ring             # save song-ring.mp4
strumline song.mp3 visual=ring scene=lake  # save song-ring-lake.mp4
```

On black, videos are 1080 × 1920, for Shorts and Reels. In a scene they are 1920 × 1080, for YouTube. To choose another size, see [Settings](#settings).

## Use it with a coding agent

The skill comes with the normal install. Ask your agent:

> Make a music video of song.mp3 with the ring in the lake scene.

To add the skill alone:

```bash
npx skills add whyisitworking/strumline
```

The skill needs the `strumline` command to make videos.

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

Choose one with `scene=`. Any figure works in any scene.

| `lake` | `forest` | `hall` |
|:---:|:---:|:---:|
| <img src="docs/images/lake.jpg" width="270" alt="A mountain lake under stars that mirrors the figure"> | <img src="docs/images/forest.jpg" width="270" alt="A misty forest clearing at night"> | <img src="docs/images/hall.jpg" width="270" alt="A concrete hall with the figure in a far window"> |
| **`rain-window`** | **`desert`** | **`star-chart`** |
| <img src="docs/images/rain-window.jpg" width="270" alt="Raindrops on a window over a city"> | <img src="docs/images/desert.jpg" width="270" alt="Dunes under the Milky Way"> | <img src="docs/images/star-chart.jpg" width="270" alt="Gold ink on a dark star chart"> |

`size=1.2` makes the figure larger, and `x=0.4 y=0.5` moves its middle. `light=0.6` makes the scene darker, and `haze=1.5` mistier. `glow=0.5` calms how much the figure brightens on each strum.

In wide videos, large figures such as the fern reach across the scene and fade towards the sides. In the hall, the window frames them.

You cannot add your own scenes for now.

## HDR

```bash
strumline hdr=on song.mp3 visual=ring scene=lake             # save song-ring-lake-hdr.mp4
strumline hdr=on song.mp3 visual=ring scene=lake --preview   # play it live, on a screen with HDR
```

`hdr=on` stands before the song. The bright cores of the lines then shine up to about five times as bright as white, and keep their colour. The video is HDR10: H.265 with 10 bits. Without `hdr=on`, videos are H.264, which plays everywhere. `--still` cannot save HDR pictures.

## Several songs in one video

Give the songs in order. Each can have its own figure and colours, and the figures change smoothly from one song to the next.

```bash
cd "Night songs"
strumline scene=lake "Song A.wav" visual=ring colour=ember "Song B.wav" "Song C.wav" part=0:30-end
```

This saves `Night songs-lake.mp4` and `Night songs.playlist` next to the songs. Settings before the first song are for all songs, and settings after a song are for that song. A song without a figure or colours gets some that differ from its neighbours'.

Each song can also have its own scene. Where the scene changes, one place fades slowly into the other, together with its figure, and the picture gets darker while they mix:

```bash
strumline "Song A.wav" scene=lake "Song B.wav" scene=forest "Song C.wav" scene=forest
```

The change takes 14.5 seconds: the first song has 12 seconds to go, and the next one comes within 4. For 1.5 seconds between them both are heard. So each song needs about 16 seconds between two such changes. `join=` makes them shorter or longer.

With more than one scene, the video is called `Night songs-mix.mp4`. Give every song a scene, or none: black and scenes cannot be mixed in one video.

The playlist file is plain text, and you can change it:

```
scene=lake

"Song A.wav"  visual=ring  colour=ember
"Song B.wav"  visual=fern  colour=moonlight
"Song C.wav"  visual=curl  colour=moss     part=0:30-end
```

Then run `strumline "Night songs.playlist" --force`, where `--force` replaces the old video. Only the parts that changed are drawn again. In a scene, these are also all parts after a song that now starts sooner or later, for example because the scene changes before it. If you stop a run, the same command continues it.

Add `--check` to see the times, figures and colours without drawing. Finished pieces are kept in a [folder](#files) ending in `.parts`.

## Titles

```bash
strumline song.mp3 visual=ring scene=lake title="Porch Light"
strumline filename=on scene=lake "Song A.wav" "Song B.wav" title="Another name"
```

<img src="docs/images/title.jpg" width="560" alt="The title Porch Light in small letters at the bottom left of the lake scene">

`title=` shows a line of text as the song starts, exactly as you write it. With `filename=on`, each song without a title shows the name of its file, without the ending. The title fades in when the change into the song is over, or after a second in the first song, and is gone about 7 seconds later. It stands small at the bottom left, in the palest colour of the song's palette, or a soft white where the figure keeps its own colours.

A long title goes on to a second line. Titles are in Latin letters, with accents. If a title has other letters, strumline says which before it draws anything.

## Settings

Settings describe the video, and are written `name=value`. With one song, those in the first table stand after it.

| Setting | What it does |
|---|---|
| `visual=fern` | The [figure](#figures) |
| `colour=ember` | A [palette or your own colours](#colours). `colour=original` keeps the figure's own |
| `scene=lake` | The [scene](#scenes). With several songs, before the first it is for all of them |
| `size=1.2` | In a scene, how large the figure is. 1 is normal. In tall and square videos, large figures end at the sides of a tall page |
| `x=0.4 y=0.5` | In a scene, where the middle of the figure is: 0 is the left or top edge, 1 the right or bottom |
| `light=0.6` | In a scene, how brightly the figure lights it, from 0.3 to 2. 1 is normal. The figure itself stays as bright as it is |
| `haze=1.5` | In a scene, how much mist there is, from 0 for clear air to 2. 1 is normal. The star chart has none |
| `glow=0.5` | How much the figure brightens on each strum, from 0 for a steady light to 1.5. 1 is normal. It moves the same. In the lake, forest, hall and desert, a high value makes the quiet moments darker instead of the loud ones brighter |
| `part=0:20-0:50` | Use only this part of the song. `part=0:20-end` goes to its end |
| `strums=guitar.wav` | Find the strums in a separate track of the same song |
| `title="Porch Light"` | A [title](#titles) as the song starts. `title=` is the same as no title |
| `filename=on` | Show the name of the file where there is no title. Normally `off`, which also hides the name of one song when `filename=on` stands before the first |
| `join=6` | With several songs, the seconds of change into this song, from 1 to 20. Normally 4, or 14.5 where the scene changes. In one scene or on black, half of it is before the song and half after, and the sound does not overlap. Where the scene changes, both songs are heard for about a tenth of it. A song that is cut with `part=` fades in and out there, and a whole song keeps its own beginning and end |

These are for the whole video, and always stand before the first song:

| Setting | What it does |
|---|---|
| `width=1920 height=1080` | The size of the video, each an even number from 240 to 3840 |
| `fps=30` | 30 frames a second instead of 60 |
| `hdr=on` | [Light brighter than white](#hdr), for screens that can show it |
| `out=evening.mp4` | Where to save the video |

For example, a wide video on black of one part of a song:

```bash
strumline width=1920 height=1080 song.mp3 visual=curl colour=frost part=0:20-0:50
```

## Options

Options start with `--` and say what to do with the video.

| Option | What it does |
|---|---|
| `--preview` | Play one song live in a window. Space pauses, the left and right arrows jump, and Escape closes |
| `--at 1:10` | With `--preview`: start at this moment of the song. The figure and the title are as they are there in the video |
| `--draft` | Half size and 30 fps, for a quick look |
| `--still 0:50,1:10` | Save pictures of one song at these times instead of a video. Not with `hdr=on` |
| `--check` | Show what would be made, without drawing |
| `--force` | Replace a video that is already there. Needed with `out=` and for several songs. The video of one song under its normal name is replaced without it |

`strumline --help` lists the rest. Some of them, such as `--visual` and `--from`, do the same as a setting and cannot be used together with settings.

The preview tells where it is, once a second and whenever it pauses or goes on: `Playing: 1:10 of 2:45` or `Paused: 1:12 of 2:45`. When another program reads this, each one is a line of its own.

`strumline listen song.mp3` saves a copy of the song with a click on every strum, so you can hear what it found.

## Files

Videos and pictures are saved next to the song, unless `out=` says otherwise. strumline also keeps these, so that the next run starts sooner:

| File | What it is |
|---|---|
| `song.timing.json` | The strums it found, next to the song |
| `Night songs.parts` | The finished pieces of a [video with several songs](#several-songs-in-one-video), next to the songs |
| `~/.cache/strumline-light` | How each figure lights a scene, 50 MB at most |

You can delete them at any time, and strumline makes them again when it needs them. Changes you made to a timing file by hand are lost with it.

Videos in a scene are large, because the video chip of the Mac encodes them. In a test with the ring in the lake, a minute at 1920 × 1080 took about 380 MB, and a minute of the ring on black at 1080 × 1920 about 65 MB. `--draft` is much smaller.

## How it works

1. **Listen.** strumline finds the beat, the strums and how hard the sound hits, and saves the timings next to the song.
2. **Draw.** Each figure is a curve worked out from those timings and drawn with [Skia](https://skia.org).
3. **Light.** The 3D scenes were photographed 40 times in Blender, each time lit by a different patch of the figure. For every frame, strumline adds those pictures in the figure's current colours on the graphics chip, so the light on the water or the trees really comes from the music.
4. **Save.** The video chip of the Mac encodes scenes and HDR videos. Ordinary videos on black are encoded by the processor, which keeps their soft glows smoother.

The rainy window and the star chart are not photographed: strumline draws them itself.

In a scene, strumline also measures flicker, and tells you if too much of the picture flashes fast.

## Uninstall

```bash
rm -rf ~/.local/bin/strumline ~/.claude/skills/strumline ~/.agents/skills/strumline ~/.cache/strumline ~/.cache/strumline-light ~/.cache/strumline-replaced
```

If the installer added this line to `~/.zshrc` or `~/.bash_profile`, you can delete it too, unless other programs in `~/.local/bin` need it:

```bash
export PATH="$HOME/.local/bin:$PATH"
```

## Contributing

Bug reports are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains the code and how to test it, [TECH_DEBT.md](TECH_DEBT.md) lists the known problems, and [CHANGELOG.md](CHANGELOG.md) what is new.

## License

[MIT](LICENSE). It covers the code and the scenes, not your music: to post a video, you need the rights to its song. The titles are set in [Jost](https://github.com/indestructible-type), under the [SIL Open Font License](strumline/fonts/OFL.txt).
