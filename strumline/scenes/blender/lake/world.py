"""The Blender world of this scene: mountains around a lake; the water itself is drawn by strumline, in src/stage/water.wgsl. Run by render_plates.py, which provides mat, mesh, box, grid, tube and person."""
LENS, CAMERA_HEIGHT, SHIFT = 35, 2, .02     # focal length in mm, metres above 0, and how far the view is shifted up
DISTANCE, WIDTH, MIDDLE = 300, 82, 40        # the figure: metres from the camera, metres wide, height of its middle
SKYLIGHT = (.02,.03,.055)               # faint light from everywhere, the only light besides the figure

def build():
    rock=mat('rock',(.035,.036,.04),.95,.06,(.13,.135,.145),bump=.0)
    def H(x,y):
        v=noise.ridged_multi_fractal(Vector((x*.011,y*.011,4.2)),.82,2.15,10,1.0,2.0);side=min(1,(abs(x+12)/170)**1.25);shore=max(0,min(1,(y-150)/170))
        far=max(0,min(1,(y-330)/200))
        return -5+shore*(v*19*(.18+side*1.25)+30*side**1.2)+far*v*11
    grid(np.linspace(-420,420,1100),np.linspace(140,640,640),H,rock)
