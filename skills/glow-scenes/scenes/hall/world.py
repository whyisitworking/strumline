"""The Blender world of this scene: a concrete hall with a window at the far end. Run by scripts/render_plates.py, which provides mat, mesh, box, grid, tube and person."""
LENS, CAMERA_HEIGHT, SHIFT = 26, 1.55, .085     # focal length in mm, metres above 0, and how far the view is shifted up
DISTANCE, WIDTH, MIDDLE = 17, 5.1, 5.15        # the figure: metres from the camera, metres wide, height of its middle
SKYLIGHT = (.03,.035,.05)               # faint light from everywhere, the only light besides the figure

def build():
    con=mat('con',(.20,.19,.18),.75,1.3,(.42,.40,.37),bump=.35);flo=mat('floor',(.05,.05,.052),.07,1.6,(.12,.115,.11),rough2=.42,bump=.05)
    box(-9,9,-6,18,-.2,0,flo);box(-9,9,-6,18,11.6,12,con);box(-9.4,-9,-6,18,0,12,con);box(9,9.4,-6,18,0,12,con);box(-9,9,17.05,18,0,12,con)
    box(-2.56,2.56,17.01,17.04,.5,9.75,mat('dark',(0,0,0),1,spec=0))
    for sx in(-1,1):
        for y in(3.5,7,10.5,14):
            box(sx*5.1-.5,sx*5.1+.5,y-.5,y+.5,0,11.6,con);box(sx*5.1-.68,sx*5.1+.68,y-.68,y+.68,0,.35,con)
        box(sx*2.72-.17,sx*2.72+.17,16.75,17.1,.35,9.95,con)
    for y in(3.5,7,10.5,14):box(-9,9,y-.35,y+.35,10.8,11.6,con)
    box(-2.89,2.89,16.75,17.1,9.72,10.05,con);box(-2.89,2.89,16.6,17.1,.0,.55,con)
    person(1.0,9.2,0,1.76,mat('coat',(.02,.02,.023),.7))
