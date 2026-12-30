"""Build a 3D scene in Blender and photograph it once for each of 40 light patches of the figure.

    Blender -b --python-exit-code 1 --python render_plates.py -- SCENE_FOLDER OUTPUT_FOLDER [SIZE_PERCENT] [SAMPLES]

SCENE_FOLDER holds world.py. The pictures are large (500 MB at 100%); shrink them with pack_plates.py, then delete them.
A quick trial: 50 percent and 32 samples. The approved scenes used 100 percent.
"""
import bpy, sys, os, math, random, time, json, numpy as np
from mathutils import noise, Vector
a = sys.argv[sys.argv.index('--') + 1:]
SCENE, OUT, PCT, SPP = a[0], a[1], int(a[2]) if len(a) > 2 else 100, int(a[3]) if len(a) > 3 else 128
NX, NY = 5, 8
os.makedirs(OUT, exist_ok=True); random.seed(7)
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene; C = sc.collection

# ---------- things a world can be built from ----------
def mat(name,col,rough=.8,nscale=None,col2=None,rough2=None,bump=0,stretch=(1,1,1),spec=.5):
    m=bpy.data.materials.new(name);m.use_nodes=True;n=m.node_tree.nodes;l=m.node_tree.links
    b=next(x for x in n if x.type=='BSDF_PRINCIPLED');b.inputs['Base Color'].default_value=(*col,1);b.inputs['Roughness'].default_value=rough
    b.inputs['Specular IOR Level'].default_value=spec
    if nscale:
        g=n.new('ShaderNodeNewGeometry');mp=n.new('ShaderNodeMapping');mp.inputs['Scale'].default_value=stretch;l.new(g.outputs['Position'],mp.inputs['Vector'])
        t=n.new('ShaderNodeTexNoise');t.inputs['Scale'].default_value=nscale;t.inputs['Detail'].default_value=9;t.inputs['Roughness'].default_value=.62;l.new(mp.outputs[0],t.inputs['Vector'])
        f=t.outputs[0]
        if col2:
            r=n.new('ShaderNodeValToRGB');r.color_ramp.elements[0].position=.35;r.color_ramp.elements[1].position=.68
            r.color_ramp.elements[0].color=(*col,1);r.color_ramp.elements[1].color=(*col2,1);l.new(f,r.inputs[0]);l.new(r.outputs[0],b.inputs['Base Color'])
        if rough2 is not None:
            q=n.new('ShaderNodeMapRange');q.inputs['From Min'].default_value=.42;q.inputs['From Max'].default_value=.6;q.inputs['To Min'].default_value=rough;q.inputs['To Max'].default_value=rough2
            t2=n.new('ShaderNodeTexNoise');t2.inputs['Scale'].default_value=nscale*.22;t2.inputs['Detail'].default_value=5;l.new(g.outputs['Position'],t2.inputs['Vector']);l.new(t2.outputs[0],q.inputs['Value']);l.new(q.outputs[0],b.inputs['Roughness'])
        if bump:
            u=n.new('ShaderNodeBump');u.inputs['Strength'].default_value=bump;u.inputs['Distance'].default_value=.05;l.new(f,u.inputs['Height']);l.new(u.outputs[0],b.inputs['Normal'])
    return m
def mesh(name,v,f,m,smooth=True):
    d=bpy.data.meshes.new(name);d.from_pydata(v,[],f);d.update();o=bpy.data.objects.new(name,d);C.objects.link(o);d.materials.append(m)
    if smooth:d.polygons.foreach_set('use_smooth',[True]*len(d.polygons))
    return o
def box(x0,x1,y0,y1,z0,z1,m):
    v=[(x,y,z) for x in(x0,x1) for y in(y0,y1) for z in(z0,z1)]
    return mesh('b',v,[(0,1,3,2),(4,6,7,5),(0,4,5,1),(2,3,7,6),(0,2,6,4),(1,5,7,3)],m,False)
def grid(xs,ys,h,m):
    nx,ny=len(xs),len(ys);v=[(x,y,h(x,y)) for y in ys for x in xs]
    f=[(j*nx+i,j*nx+i+1,(j+1)*nx+i+1,(j+1)*nx+i) for j in range(ny-1) for i in range(nx-1)];return mesh('ground',v,f,m)
def tube(pts,rs,m,n=20,bark=0,seed=0):
    v=[];f=[]
    for k,(p,r) in enumerate(zip(pts,rs)):
        for i in range(n):
            t=2*math.pi*i/n;rr=r*(1+bark*(noise.noise(Vector((math.cos(t)*3+seed,math.sin(t)*3,p[2]*.5)))+.6*noise.noise(Vector((math.cos(t)*9+seed,math.sin(t)*9,p[2]*1.4)))))
            v.append((p[0]+rr*math.cos(t),p[1]+rr*math.sin(t),p[2]))
    for k in range(len(pts)-1):
        for i in range(n):f.append((k*n+i,k*n+(i+1)%n,(k+1)*n+(i+1)%n,(k+1)*n+i))
    f.append(tuple(range(n))[::-1]);f.append(tuple((len(pts)-1)*n+i for i in range(n)));return mesh('t',v,f,m)
def person(x,y,z,h,m):
    s=h/1.78;parts=[]
    def cap(p,q,r1,r2):
        P=Vector(p);Q=Vector(q);n=9
        for i in range(n):
            t=i/(n-1);bpy.ops.mesh.primitive_uv_sphere_add(segments=16,ring_count=10,radius=(r1+(r2-r1)*t),location=P.lerp(Q,t));parts.append(bpy.context.object)
    cap((-.10,0,.06),(-.09,0,.88),.065,.095);cap((.12,.03,.06),(.09,0,.88),.065,.095)
    cap((0,0,.70),(0,0,1.34),.185,.15);cap((-.10,0,1.38),(.10,0,1.38),.095,.095);cap((-.19,0,1.36),(-.235,.02,.80),.062,.047);cap((.19,0,1.36),(.235,.02,.80),.062,.047)
    cap((0,0,1.45),(0,0,1.56),.055,.055);cap((0,0,1.63),(0,0,1.68),.098,.1)
    for p in parts:p.select_set(True)
    bpy.context.view_layer.objects.active=parts[0];bpy.ops.object.join();o=bpy.context.object
    r=o.modifiers.new('r','REMESH');r.mode='VOXEL';r.voxel_size=.018;q=o.modifiers.new('s','SMOOTH');q.iterations=6
    for sl in list(o.data.materials):pass
    o.data.materials.clear();o.data.materials.append(m);o.scale=(s,s*.75,s);o.location=Vector((x,y,z))+Vector((0,0,0));
    # joined object origin is the first sphere: put the geometry back at the origin
    import mathutils
    o.data.transform(mathutils.Matrix.Translation(Vector((-.10,0,.06))));return o
# ---------- the world itself ----------
exec(compile(open(f'{SCENE}/world.py').read(), 'world.py', 'exec'), globals()); build()

cam = bpy.data.cameras.new('c'); cam.lens = LENS; cam.shift_y = SHIFT; cam.clip_end = 5000; co = bpy.data.objects.new('c', cam); C.objects.link(co)
co.location = (0, 0, CAMERA_HEIGHT); co.rotation_euler = (math.pi / 2, 0, 0); sc.camera = co       # always level, looking along +y

def emission(name):
    m = bpy.data.materials.new(name); m.use_nodes = True; nt = m.node_tree; nt.nodes.clear()
    e = nt.nodes.new('ShaderNodeEmission'); o = nt.nodes.new('ShaderNodeOutputMaterial'); nt.links.new(e.outputs[0], o.inputs[0]); return m, nt, e
em, nt, e = emission('light'); e.inputs[1].default_value = NX * NY
TALL = WIDTH * 16 / 9; tiles = []
for j in range(NY):
    for i in range(NX):
        x0 = -WIDTH / 2 + WIDTH * i / NX; x1 = x0 + WIDTH / NX; z1 = MIDDLE + TALL / 2 - TALL * j / NY; z0 = z1 - TALL / NY
        t = mesh('tile', [(x0, DISTANCE, z0), (x1, DISTANCE, z0), (x1, DISTANCE, z1), (x0, DISTANCE, z1)], [(0, 1, 2, 3)], em, False)
        t.visible_camera = False; t.hide_render = True; tiles.append(t)
w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True; bg = next(n for n in w.node_tree.nodes if n.type == 'BACKGROUND'); bg.inputs[1].default_value = 1
sc.render.engine = 'CYCLES'; cy = sc.cycles; p = bpy.context.preferences.addons['cycles'].preferences; p.compute_device_type = 'METAL'; p.get_devices()
for d in p.devices: d.use = d.type == 'METAL'
cy.device = 'GPU'; cy.samples = SPP; cy.use_adaptive_sampling = False; cy.use_denoising = True; cy.max_bounces = 5; cy.diffuse_bounces = 3; cy.sample_clamp_indirect = 4 * NX * NY
r = sc.render; r.resolution_x = 1920; r.resolution_y = 1080; r.resolution_percentage = PCT; r.use_persistent_data = True
r.image_settings.file_format = 'OPEN_EXR'; r.image_settings.color_depth = '32'; sc.view_settings.view_transform = 'Raw'
def shot(n):
    r.filepath = f'{OUT}/tmp.exr'; bpy.ops.render.render(write_still=True); im = bpy.data.images.load(r.filepath, check_existing=False); im.colorspace_settings.name = 'Non-Color'
    W, Hh = im.size; b = np.empty(W * Hh * im.channels, np.float32); im.pixels.foreach_get(b)
    np.save(f'{OUT}/{n}.npy', b.reshape(Hh, W, -1)[::-1, :, :3].astype(np.float16 if n != 'depth' else np.float32)); bpy.data.images.remove(im); os.remove(r.filepath)
t0 = time.time(); bg.inputs[0].default_value = (*SKYLIGHT, 1); shot('ambient'); bg.inputs[0].default_value = (0, 0, 0, 1)
for k, t in enumerate(tiles):
    t.hide_render = False; shot(f'tile{k:02d}'); t.hide_render = True
print('light pictures took', round(time.time() - t0, 1), 'seconds')

# where near things hide the figure, where the sky is, and how far away everything is
cy.use_denoising = False; cy.samples = 24
om, nt, e = emission('data'); cd = nt.nodes.new('ShaderNodeCameraData'); g = nt.nodes.new('ShaderNodeMath'); g.operation = 'GREATER_THAN'
nt.links.new(cd.outputs['View Z Depth'], g.inputs[0]); g.inputs[1].default_value = DISTANCE - .06; nt.links.new(g.outputs[0], e.inputs[0])
sc.view_layers[0].material_override = om; bg.inputs[0].default_value = (1, 1, 1, 1); shot('mask')
g.inputs[1].default_value = 1e6; shot('sky'); nt.links.new(cd.outputs['View Z Depth'], e.inputs[0]); bg.inputs[0].default_value = (1e5,) * 3 + (1,); cy.samples = 1; shot('depth')
k = LENS / 36 * 1920; s = PCT / 100
json.dump(dict(x=(960 - k * WIDTH / 2 / DISTANCE) * s, w=k * WIDTH / DISTANCE * s, y=(540 + SHIFT * 1920 - k * (MIDDLE + TALL / 2 - CAMERA_HEIGHT) / DISTANCE) * s,
               h=k * TALL / DISTANCE * s, horizon=(540 + SHIFT * 1920) * s, NX=NX, NY=NY), open(f'{OUT}/geo.json', 'w'))
