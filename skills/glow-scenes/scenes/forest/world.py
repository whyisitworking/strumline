"""The Blender world of this scene: a forest clearing. Run by scripts/render_plates.py, which provides mat, mesh, box, grid, tube and person."""
LENS, CAMERA_HEIGHT, SHIFT = 30, 1.5, .07     # focal length in mm, metres above 0, and how far the view is shifted up
DISTANCE, WIDTH, MIDDLE = 15, 6.6, 3.3        # the figure: metres from the camera, metres wide, height of its middle
SKYLIGHT = (.02,.03,.05)               # faint light from everywhere, the only light besides the figure

def build():
    bark=mat('bark',(.035,.028,.022),.85,5,(.20,.17,.14),bump=.9,stretch=(1,1,.22));gr=mat('soil',(.025,.022,.014),.9,3,(.09,.085,.045),bump=.8);bl=mat('blade',(.05,.075,.03),.55)
    H=lambda x,y:.35*noise.fractal(Vector((x*.16,y*.16,3)),1,2,5)+.05*noise.noise(Vector((x*1.7,y*1.7,1)))+.012*abs(x)**1.35-.12
    grid(np.linspace(-26,26,330),np.linspace(-1,50,330),H,gr)
    placed=[(-2.05,8.2,.17),(1.55,10.6,.13),(-4.3,5.6,.33),(4.6,6.6,.29),(3.1,12.6,.16),(-3.3,13,.2),(-1.0,12.9,.085)]
    while len(placed)<150:
        y=random.uniform(5,46);x=random.uniform(-.75*y-3,.75*y+3)
        if y<15 and abs(x)<3.4+.05*y:continue
        if 15<=y<34 and abs(x)<.27*y:continue
        if all((x-p[0])**2+(y-p[1])**2>1.3 for p in placed):placed.append((x,y,random.uniform(.12,.34)))
    for i,(x,y,r) in enumerate(placed):
        lx,ly=random.uniform(-.5,.5),random.uniform(-.4,.4);zs=np.linspace(-.3,19,60)
        pts=[(x+lx*(z/19)+.12*noise.noise(Vector((z*.22,i,0))),y+ly*(z/19),H(x,y)+z) for z in zs];rs=[r*(1-.5*z/19)*(1+1.1*math.exp(-max(z,0)*2.6)) for z in zs]
        tube(pts,rs,bark,28,.16,i*3.1)
        for k in range(random.randint(1,4)):
            z=random.uniform(5,13);t=random.uniform(0,6.28);L=random.uniform(.7,2.6);p=pts[int(z/19*59)]
            tube([(p[0]+math.cos(t)*L*s,p[1]+math.sin(t)*L*s,p[2]+.55*L*s**1.4) for s in np.linspace(0,1,8)],[r*.24*(1-.85*s) for s in np.linspace(0,1,8)],bark,7)
    v=[];f=[]
    for i in range(110000):
        y=2.2+30*random.random()**2;x=random.uniform(-.72*y-1,.72*y+1)
        if noise.noise(Vector((x*.55,y*.55,9)))<-.12+.3*random.random()-.15:continue
        h=random.uniform(.06,.26)*(1+.5*noise.noise(Vector((x*.4,y*.4,2))));t=random.uniform(0,6.28);w=.006+.004*random.random();bx,by=random.gauss(0,.4)*h,random.gauss(0,.4)*h;z=H(x,y)-.01;c,s=math.cos(t)*w,math.sin(t)*w;k=len(v)
        v+=[(x-c,y-s,z),(x+c,y+s,z),(x+bx*.4+c*.7,y+by*.4+s*.7,z+h*.6),(x+bx*.4-c*.7,y+by*.4-s*.7,z+h*.6),(x+bx,y+by,z+h)];f+=[(k,k+1,k+2,k+3),(k+3,k+2,k+4)]
    mesh('grass',v,f,bl,False)
