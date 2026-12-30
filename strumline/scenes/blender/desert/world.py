"""The Blender world of this scene: dunes, with one person. Run by scripts/render_plates.py, which provides mat, mesh, box, grid, tube and person."""
LENS, CAMERA_HEIGHT, SHIFT = 28, 2.4, .12     # focal length in mm, metres above 0, and how far the view is shifted up
DISTANCE, WIDTH, MIDDLE = 46, 18.2, 12.7        # the figure: metres from the camera, metres wide, height of its middle
SKYLIGHT = (.02,.028,.05)               # faint light from everywhere, the only light besides the figure

def build():
    sand=mat('sand',(.30,.20,.12),.85,40,(.46,.33,.21),bump=.12)
    def H(x,y):
        q=y+5*noise.noise(Vector((x*.045,y*.03,5)));d=0
        for y0,w,h,ph in((15,7,1.5,.3),(27,9,2.6,1.7),(40,11,2.0,3.1),(66,16,6.5,.9),(100,24,11,2.2)):
            c=y0+w*.35*math.sin(x*.055+ph)+w*.2*math.sin(x*.13+ph*2);t=(q-c)/w;amp=h*(.62+.38*math.sin(x*.05+ph*3))
            d+=amp*(math.exp(-(t*2.0)**2) if t<0 else max(0,1-t*1.9)**1.1)
        rip=.035*math.sin(5.2*(y+.9*noise.noise(Vector((x*.35,y*.35,2)))+.25*x))*max(0,1-y/45)
        return d+rip+.5*noise.noise(Vector((x*.05,y*.05,8)))-.2
    ys=[];y=1.2
    while y<150:ys.append(y);y+=max(.03,.0042*y)
    grid(np.concatenate([np.linspace(-110,-22,70)[:-1],np.linspace(-22,22,560),np.linspace(22,110,70)[1:]]),ys,H,sand)
    px=2.6;py=max(np.arange(10,19,.1),key=lambda q:(H(px,q)-CAMERA_HEIGHT)/q);person(px,float(py),H(px,py)-.05,1.78,mat('coat',(.02,.02,.022),.75));print('person',py,H(px,py))
