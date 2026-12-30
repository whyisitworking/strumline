# Contributing

## Set up

You need a Mac with Rust and ffmpeg.

```bash
git clone https://github.com/whyisitworking/strumline.git
cd strumline
./install.sh    # installs your copy instead of the published one
```

`strumline update` puts the published version back.

## Where things are

| Path | What it holds |
|---|---|
| `strumline/src/` | The `strumline` command, in Rust, with one file for each figure |
| `strumline/tests/sketches/` | Pictures of the approved look, which the tests compare against |
| `strumline/src/stage/` | The scenes, with one `.rs` and one `.wgsl` file for each |
| `strumline/tests/scenes/` | Pictures of the approved scenes, for the tests |
| `strumline/scenes/` | The pictures and positions that the scenes are lit with |
| `strumline/scenes/blender/` | What the 3D scenes were built and photographed with in Blender, in Python |
| `skills/strumline/SKILL.md` | What coding agents read to use strumline |
| `TECH_DEBT.md` | Known problems left for later. Add to it when you leave one behind |

## Before you open a pull request

Run these in `strumline/`:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Two tests compare against a private song. Without it they print "Not checked" and pass.

If you change a figure on purpose, the picture tests fail. Look at the new pictures in `strumline/target/tmp/`. If they are right, copy them over the ones in `tests/sketches/`.

If you change a scene, make a video in it, and check that strumline reports at most 2% flicker.

## New scenes

There is no way to add a scene as a folder for now: each one is written in Rust and WGSL. Open an issue first if you have an idea for one.

## Songs

Do not add songs or videos to the repository. Git ignores the usual file types.
