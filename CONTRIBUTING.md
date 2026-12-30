# Contributing

## Set up

You need a Mac with Rust, ffmpeg and [uv](https://docs.astral.sh/uv/).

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
| `skills/glow-scenes/scripts/` | The `compose` command, in Python |
| `skills/glow-scenes/scenes/` | One folder for each scene |
| `skills/glow-scenes/SKILL.md` | What Claude reads to use both commands |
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

For `compose`, make a still and a short video, and check that it reports at most 2% flicker.

## New scenes

Follow [the scene guide](skills/glow-scenes/references/new-scene.md), and add a picture to your pull request.

## Songs

Do not add songs or videos to the repository. Git ignores the usual file types.
