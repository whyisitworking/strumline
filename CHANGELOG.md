# Changelog

## Unreleased

- Ten palettes for the figures, or your own colours: `strumline song.mp3 visual=ring colour=ember`, or `colour="#ff5a3c+#ffc9a8"`.
- Several songs in one video: `strumline scene=lake "Song A.wav" "Song B.wav"`. The figures change smoothly from song to song in one scene. The songs and their settings are kept in a `.playlist` file that you can change, only what changed is drawn again, and a stopped run continues.
- New settings: `join`, `part`, `strums` and `out`. `--check` shows what would be made, and `--force` replaces a video that is already there.
- Figures now die away gently after the end of their song.
- Videos of any size, on black or in a scene, for one song or several: `width=1920 height=1080`, each an even number from 240 to 3840.
- `--preview` also plays a figure in its scene.
- Settings such as `visual=ring` after the song. `--visual` and the other options work as before, but not together with settings.
- Without a figure, `strumline song.mp3` draws the ring.

## 0.1.0 - 2026-12-30

First public release.

- `strumline`: six figures that follow the strums of a song, saved as a 1080 × 1920 video at 60 fps or played live with `--preview`.
- `compose`: six scenes lit by the figure, 1920 × 1080.
- `glow-scenes`: a Claude Code skill for both commands.
- One line to install, and `strumline update` to update.
