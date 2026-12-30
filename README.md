# strumline

Turns a song into a music video of glowing lines that follow the strums, on your Mac.

| ![Lake](skills/glow-scenes/scenes/lake/sample.jpg) | ![Forest](skills/glow-scenes/scenes/forest/sample.jpg) | ![Hall](skills/glow-scenes/scenes/hall/sample.jpg) |
|---|---|---|
| ![Rain window](skills/glow-scenes/scenes/rain-window/sample.jpg) | ![Desert](skills/glow-scenes/scenes/desert/sample.jpg) | ![Star chart](skills/glow-scenes/scenes/star-chart/sample.jpg) |

- **`strumline`** draws the glowing figure on black: 1080 x 1920, 60 frames a second, for Shorts and Reels.
- **`compose`** puts that figure into a scene that it lights: 1920 x 1080, for YouTube.
- **`glow-scenes`** is a Claude Code skill, so you can just ask: "Make a music video of song.mp3 in the lake scene."

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/whyisitworking/strumline/main/install.sh | bash
```

This installs all three. You need [Homebrew](https://brew.sh); the installer uses it to add Rust, ffmpeg and uv if they are missing. `compose` needs Apple silicon; on an Intel Mac only `strumline` is installed.

## Update

```bash
strumline update
```

Scenes you added yourself stay.

## Use

```bash
strumline song.mp3 --visual ring --preview    # play it live in a window
strumline song.mp3 --visual ring              # save song-ring.mp4
compose song-ring.mp4 --scene lake            # save song-ring-lake.mp4
```

Visuals: `unfurl`, `curl`, `one-line`, `fern`, `circles`, `ring`.
Scenes: `lake`, `forest`, `hall`, `rain-window`, `desert`, `star-chart`.

Add `--from 0:20 --to 0:50` to either command for only a part. `strumline --help` and `compose --help` list every option. In the preview, space pauses, the left and right arrows jump, and Escape closes.

## Remove

```bash
rm -rf ~/.local/bin/strumline ~/.local/bin/compose ~/.claude/skills/glow-scenes ~/.cache/strumline ~/.cache/strumline-replaced
```

This also removes scenes you added.

## Licence

[MIT](LICENSE)
