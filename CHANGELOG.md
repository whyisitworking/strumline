# Changelog

## Unreleased

- Videos of scenes, and all HDR videos, are encoded by the video chip of the Mac, which is several times as fast at 3840 x 2160. The files are larger. Where the chip can't be used, such as with an older ffmpeg, the processor does it as before. It also still does ordinary videos on black, because the chip leaves more bands in their soft glows.
- The graphics chip mixes the two scenes of a change, and makes the colours of HDR videos. Before, the processor did both, which held up large videos. The pictures are the same but for rounding.
- In scenes that are wider than tall, figures are no longer cut at the sides. The fern, unfurl and one line go on beyond their old tall page and fade towards the sides of the picture, and the light, the mist and the reflections follow. Figures keep their size and place. The hall stays as it was, because its window ends the figure, and so do tall and square videos and all videos on black. These videos and their preview need more memory.
- Scenes start sooner, in the preview, stills and videos. The scene is unpacked while the figure is looked at, the star chart and the rain window look only at what they need, and what was found out about a figure is kept in `~/.cache/strumline-light` for the next time, up to 50 MB. The pictures are the same.
- `--preview --at 1:10` starts the preview at that moment of the song, with the figure and the title as they are there in the video.
- The preview tells where it is: `Playing: 1:10 of 2:45` once a second, and `Paused: 1:12 of 2:45`.

## 0.3.0 - 2026-12-31

- Three settings for the mood, for one song or for each song of a playlist: `light` for how brightly the figure lights its scene, `haze` for how much mist there is, and `glow` for how much the figure brightens on each strum. At 1, or not written, everything looks as before.
- Each song of a playlist can have its own scene: `strumline "Song A.wav" scene=lake "Song B.wav" scene=forest`. One place fades slowly into the other, together with its figure, over 14.5 seconds. The picture gets darker while they mix.
- Titles: `title="Porch Light"` shows a line of text as a song starts, and `filename=on` shows the name of the file where there is no title. Both work on black and in scenes, for one song and for each song of a playlist, in stills, the preview and HDR.
- `join` can be up to 20 seconds. Normally it is 14.5 where the scene changes, and 4 as before where it does not.
- A song in a playlist that is cut with `part=` fades in and out at its joins, over up to 1.5 seconds at its start, and at its end over all of the join that lies in it: normally 2 seconds, or 12 where the scene changes. Before, it was 0.3 seconds.
- When the graphics chip runs out of memory in the middle of a video, `strumline` says so, and keeps the finished pieces of a playlist.
- The kept pieces of a playlist are in one folder whatever its scenes, such as `Night songs.parts`. Folders from before with a scene in their name, such as `Night songs-lake.parts`, are no longer used and can be deleted.

## 0.2.0 - 2026-12-30

- Scenes are part of `strumline` now: `strumline song.mp3 visual=ring scene=lake`, at 60 frames a second, with `size=`, `x=` and `y=` for the figure. They no longer need Python, and are about twice as fast.
- `compose` is gone, and updating removes it. Scenes that you added cannot be used for now; the update moves them to `~/.cache/strumline-replaced/`.
- HDR, in videos and in the preview: `strumline hdr=on song.mp3 visual=ring`.
- The preview is smooth in a large window, and no longer shows blocks.
- The skill is called `strumline` now, and works in Codex and other coding agents as well as Claude Code. For the skill alone: `npx skills add whyisitworking/strumline`.
- `--still 0:50,1:10` saves pictures instead of a video.
- Ten palettes for the figures, or your own colours: `strumline song.mp3 visual=ring colour=ember`, or `colour="#ff5a3c+#ffc9a8"`.
- Several songs in one video: `strumline scene=lake "Song A.wav" "Song B.wav"`. The figures change smoothly from song to song in one scene. The songs and their settings are kept in a `.playlist` file that you can change, only what changed is drawn again, and a stopped run continues.
- New settings: `join`, `part`, `strums`, `fps` and `out`. `--check` shows what would be made, and `--force` replaces a video that is already there.
- Figures now die away gently after the end of their song.
- Videos of any size, on black or in a scene, for one song or several: `width=1920 height=1080`, each an even number from 240 to 3840.
- `--preview` also plays a figure in its scene.
- Settings such as `visual=ring` after the song. `--visual` and the other options work as before, but not together with settings.
- Without a figure, `strumline song.mp3` draws the ring.
- `--version` says which version you have.
- Changes that you make to a `.timing.json` file by hand are never lost: listening again keeps every earlier version, as `.bak`, `.bak2` and so on.
- Two runs can listen to the same song at the same time. The second one waits, and uses the timings of the first if it asks for the same part.
- Fixed: for some parts, such as from 1:30.21, the saved timings were never used again.
- Ctrl-C while a video is being drawn always says that it was stopped. When the graphics chip refuses a scene, the message says why.

## 0.1.0 - 2026-12-30

First public release.

- `strumline`: six figures that follow the strums of a song, saved as a 1080 × 1920 video at 60 fps or played live with `--preview`.
- `compose`: six scenes lit by the figure, 1920 × 1080.
- `glow-scenes`: a Claude Code skill for both commands.
- One line to install, and `strumline update` to update.
