# Add a scene

A scene is a folder in `~/.claude/skills/glow-scenes/scenes/`. Its folder name is what `--scene` takes.

| File | Needed for |
|---|---|
| `scene.py` | Every scene: how it looks in each frame |
| `world.py` | 3D scenes: what Blender builds |
| `light.mkv`, `mask.png`, `sky.png`, `depth.png`, `plates.json` | 3D scenes: made by the tools in steps 3 and 4 |
| `sample.jpg` | Every scene, once the user has approved it |

## Taste
Dark, uncrowded, hypnotic, one thing for the eye to follow. The figure is always the hero, and the scene clearly answers the music because the figure is its light.

## How the light works
Light adds up. Blender photographs the scene 40 times, each time lit by one patch (5 x 8) of a tall figure. For each video frame the tool shrinks the figure to those 40 colours, multiplies each picture by its colour and adds them. So one set of pictures serves every song.

## Drawn or 3D?
Flat things (paper, glass, wall, fabric) are drawn: start from `scenes/star-chart/scene.py`. Places with depth are 3D: start from `scenes/hall` (simplest) or `scenes/forest`. Do not touch the approved scenes; copy the folder.

## Steps
1. Agree on the idea with the user in a sentence or two. Then write the files under the new name.
2. **Drawn scene:** write `scene.py` with `ABOUT`, `PLACE` (middle of the figure in pixels of the 1920 x 1080 picture, then its size, where 1 = the clip's own pixels), `EDGE` and `setup`. Go to step 5.
3. **3D scene:** write `world.py`, then photograph it. A quick trial first, half size with few samples:
   ```bash
   /Applications/Blender.app/Contents/MacOS/Blender -b --python-exit-code 1 --python ~/.claude/skills/glow-scenes/scripts/render_plates.py -- ~/.claude/skills/glow-scenes/scenes/NAME /tmp/plates-NAME 50 32
   ```
4. Shrink the pictures into the scene folder, and copy a `scene.py` from a similar scene:
   ```bash
   ~/.claude/skills/glow-scenes/scripts/pack_plates.py /tmp/plates-NAME ~/.claude/skills/glow-scenes/scenes/NAME
   ```
5. Look at stills with a real clip, at a quiet and a loud moment: `compose CLIP --scene NAME --still 0:50,1:10`. For a 3D scene change `LIGHT` first, then the rest. For a drawn scene change the numbers after the `blur`s (how strongly the figure lights the surface) and the faint light. `scene.py` changes need no new Blender run.
6. For a 3D scene, repeat steps 3 and 4 at `100 128` when the trial looks right (a few minutes, 500 MB in `/tmp`; delete that folder afterwards).
7. Make 10 seconds as a video, check flicker (at most 2%), and show the user.
8. Once approved: save a 960 x 540 still as `sample.jpg` and add a row to the table in `SKILL.md`.

## scene.py
```python
from scenekit import *                  # everything it offers is described in scripts/scenekit.py
ABOUT = "One line for compose --scenes"
LIGHT, AMBIENT, EDGE = .12, .45, (0, 0)  # 3D only: how bright the lit scene is, the faint light, soft edges (sides, top and bottom)

def setup(s):                           # once. s has depth (metres), sky, mask, horizon (row); None for drawn scenes
    fog = 1 - mx.exp(-s.depth / 60)
    def draw(F, L, t):                  # every frame: figure, lit scene, seconds
        G = blur(F, 40) * .9 + blur(F, 150, 16) * 1.6              # the figure's glow in the air
        return tone(L + G * (.15 + fog) * (.6 + .5 * mist(t))), glow(F)
    return draw
```
A drawn scene has no `s` or `L`; the light on a surface is the blurred figure times the colour of the surface:
```python
from scenekit import *
ABOUT = "Dark plaster wall"
PLACE = (960, 548, .74)
EDGE = (.04, .04)

def setup(s):
    wall = up(.5 + fbm(H, W, 6, 8, 31)) * rgb(.16, .17, .20)
    def draw(F, L, t):
        light = blur(F, 16, 4) * 1.6 + blur(F, 60) * 3.4 + blur(F, 210, 16) * 7 + rgb(.05, .045, .04)   # near, middle, far, faint light
        return tone(light * wall), glow(F)
    return draw
```
Afterwards the tool adds the figure, the slow push in, darker corners and grain. Colour pictures are (3, H, W) in linear light, maps are (H, W). Anything that moves must keep going for a whole song: work it out from `t`, and let it start again when it leaves the picture. Prepare slow things in `setup`.

`t` is an MLX value, because each frame's maths is compiled: write `mx.sin(t)`, not `math.sin(t)`. If the scene must draw with numpy in each frame, set `PLAIN_TIME = True`, as `rain-window` does.

## world.py
`LENS, CAMERA_HEIGHT, SHIFT` set the camera, which stands at (0, 0) and looks level along +y. `DISTANCE, WIDTH, MIDDLE` say where the figure stands, `SKYLIGHT` is the faint light from everywhere, and `build()` makes the objects from `mat`, `box`, `grid`, `tube`, `mesh` and `person`.

## Lessons from the first six
- An update replaces the files of the six scenes that come with the tool, so give a changed copy its own name.
- First drafts were too bright. `LIGHT`: lake .13, forest .15, hall .12, desert .20.
- Leave a clearing behind the figure. A lit trunk right behind it ruined the forest.
- Put something black behind a figure in a window, or the light patches show as blocks on the wall.
- Busy lights compete with a thin line; keep them dim and away from the middle.
- The middle of a tall figure is at 0.447 of its height.
- `EDGE` softens the sides where a tall figure is cut. If something in the scene hides the sides, set `FRAMED = True`.
