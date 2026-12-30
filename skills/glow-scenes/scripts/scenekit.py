"""Everything a scene can use. Pictures are MLX arrays on the graphics chip, in linear light:
colour pictures are (3, H, W), maps such as depth or mist are (H, W), so they multiply together directly.

A scene.py holds a few settings and `setup(s)`, which returns `draw(F, L, t)`:
    F  the figure, already placed in the picture and hidden behind near things
    L  the 3D scene lit by the figure in this frame (None for scenes without 3D light pictures)
    t  seconds from the start of the clip, as an MLX value: use mx.sin(t), not math.sin(t)
`draw` is compiled once and then reused for speed. A scene that needs t as an ordinary number, for example to draw with
numpy, sets PLAIN_TIME = True; it is then a little slower.
`draw` returns (background ready for the screen, figure ready for the screen); see `tone` and `glow`.
"""
import json, math, os, subprocess
import cv2, numpy as np, mlx.core as mx

W, H = 1920, 1080
Yn, Xn = np.mgrid[0:H, 0:W].astype("f4")          # numpy pixel positions, for setting a scene up
X, Y = mx.array(Xn), mx.array(Yn)                  # the same on the graphics chip, for each frame


# ---------- small helpers ----------
def rgb(r, g, b): return mx.array([r, g, b], mx.float32).reshape(3, 1, 1)
def up(a):
    """numpy picture (H, W) or (H, W, 3) to the graphics chip."""
    a = np.ascontiguousarray(a, "f4")
    return mx.array(a if a.ndim == 2 else np.ascontiguousarray(a.transpose(2, 0, 1)))
def lum(x): return .2126 * x[0] + .7152 * x[1] + .0722 * x[2]
def tone(x): return (1 - mx.exp(-1.25 * mx.maximum(x, 0))) ** (1 / 2.2)     # light to screen, soft highlights
def glow(F): return mx.maximum(F, 0) ** (1 / 2.2)                           # the figure itself, unchanged
def screen(a, b): return 1 - (1 - mx.clip(a, 0, 1)) * (1 - mx.clip(b, 0, 1))
def smooth(t): t = np.clip(t, 0, 1); return t * t * (3 - 2 * t)


# ---------- noise and stars (numpy, once per scene) ----------
def fbm(h, w, cells, octs=5, seed=1, aspect=1):
    """Cloudy noise from 0 to 1 that repeats sideways."""
    r = np.random.default_rng(seed); o = np.zeros((h, w), "f4"); a = 1
    for k in range(octs):
        n = cells * 2 ** k; ch = max(2, int(n * h / w * aspect))
        g = np.pad(r.random((ch, n), "f4"), ((0, 3), (0, 3)), mode="wrap")
        y, x = np.meshgrid(np.arange(h) * ch / h, np.arange(w) * n / w, indexing="ij")
        o += a * cv2.remap(g, (x + 1).astype("f4"), (y + 1).astype("f4"), cv2.INTER_CUBIC, borderMode=cv2.BORDER_WRAP); a *= .5
    return np.clip((o - o.mean()) / o.std() * .2 + .5, 0, 1)

def stars(n, seed=3):
    r = np.random.default_rng(seed); s = np.zeros((H, W, 3), "f4")
    for _ in range(n):
        x, y = r.uniform(3, W - 3), r.uniform(3, H - 3); m = .05 / (r.random() + .02) ** .85
        c = np.float32([1, 1, 1]) + np.float32([.25, 0, -.25]) * r.uniform(-1, 1); rad = .55 + .25 * min(m, 2)
        x0, y0 = int(x) - 3, int(y) - 3; yy, xx = np.mgrid[y0:y0 + 7, x0:x0 + 7]
        g = np.exp(-((xx - x) ** 2 + (yy - y) ** 2) / (2 * rad * rad))[..., None] * c * min(m, 1.6)
        a = s[max(0, y0):y0 + 7, max(0, x0):x0 + 7]; a += g[max(0, -y0):, max(0, -x0):][:a.shape[0], :a.shape[1]]
    return s

N1, N2 = fbm(H, 2880, 4, 6, 11, 1.6), fbm(H, 2880, 7, 6, 12, 1.6)          # the two layers of mist
_n1, _n2 = mx.array(N1), mx.array(N2)
def _drift(n, s):
    s = mx.array(s); k = mx.floor(s); f = s - k; k = k.astype(mx.int32); i = mx.arange(W)
    return mx.take(n, (i - k) % 2880, 1) * (1 - f) + mx.take(n, (i - k - 1) % 2880, 1) * f
def mist(t, v1=16, v2=-9):
    """Slow mist, about 1 on average. v1 and v2 are the speeds of its two layers in pixels a second."""
    return _drift(_n1, v1 * t) * _drift(_n2, v2 * t) * 4


# ---------- resizing and blurring as matrix products ----------
def _down(n, m): return cv2.resize(np.eye(n, dtype="f4"), (n, m), interpolation=cv2.INTER_AREA)
_blurs = {}
def blur(x, s, d=8):
    """Soft glow of radius s pixels. d is how much smaller it is worked out: larger is faster, for large s only."""
    if (s, d) not in _blurs:
        def axis(n):
            q = _down(n, n // d); k = cv2.getGaussianKernel(int(round(s / d * 8 + 1)) | 1, s / d, cv2.CV_32F)
            q = cv2.sepFilter2D(q, -1, np.ones((1, 1), "f4"), k)
            return mx.array(q), mx.array(cv2.resize(np.eye(n // d, dtype="f4"), (n // d, n), interpolation=cv2.INTER_CUBIC))
        (dy, uy), (dx, ux) = axis(H), axis(W); _blurs[s, d] = dy, uy, dx.T, ux.T
    dy, uy, dx, ux = _blurs[s, d]
    return mx.maximum(uy @ (dy @ x @ dx) @ ux, 0)

_look_up = mx.fast.metal_kernel(name="glow_look_up", input_names=["img", "mx_", "my_", "size", "black"], output_names=["out"], source="""
    uint p = thread_position_in_grid.y * uint(size[2]) + thread_position_in_grid.x, n = uint(size[2] * size[3]);
    int w = size[0], h = size[1]; float x = mx_[p], y = my_[p], fx = x - metal::floor(x), fy = y - metal::floor(y);
    int x0 = int(metal::floor(x)), y0 = int(metal::floor(y)), x1 = x0 + 1, y1 = y0 + 1;
    float4 k = float4((1 - fx) * (1 - fy), fx * (1 - fy), (1 - fx) * fy, fx * fy);
    if (black[0]) k *= float4((x0 >= 0 && x0 < w && y0 >= 0 && y0 < h), (x1 >= 0 && x1 < w && y0 >= 0 && y0 < h), (x0 >= 0 && x0 < w && y1 >= 0 && y1 < h), (x1 >= 0 && x1 < w && y1 >= 0 && y1 < h));
    x0 = metal::clamp(x0, 0, w - 1); x1 = metal::clamp(x1, 0, w - 1); y0 = metal::clamp(y0, 0, h - 1) * w; y1 = metal::clamp(y1, 0, h - 1) * w;
    for (int c = 0; c < size[4]; c++) {
        uint b = uint(c * w * h);
        out[uint(c) * n + p] = metal::dot(k, float4(img[b + y0 + x0], img[b + y0 + x1], img[b + y1 + x0], img[b + y1 + x1]));
    }""")
def remap(img, mx_, my_, border="edge"):
    """Look img up at the positions (mx_, my_), blending the 4 nearest pixels. border: 'edge' or 'black'."""
    h, w = img.shape[-2:]; H_, W_ = mx_.shape; n = 1 if img.ndim == 2 else img.shape[0]
    f = lambda a: a if a.dtype == mx.float32 else a.astype(mx.float32)
    return _look_up(inputs=[f(img), f(mx_), f(my_), mx.array([w, h, W_, H_, n], mx.int32), mx.array([border == "black"], mx.int32)],
                    grid=(W_, H_, 1), threadgroup=(16, 16, 1), output_shapes=[(*img.shape[:-2], H_, W_)], output_dtypes=[mx.float32])[0]

def zoom(x, z):
    """Enlarge about the middle of the picture."""
    return remap(x, (X - W / 2 * (1 - z)) / z, (Y - H / 2 * (1 - z)) / z)


# ---------- placing the figure ----------
class Placement:
    """Puts a clip of cw x ch pixels in the picture: `scale` picture pixels per clip pixel, centre at (cx, cy)."""
    def __init__(s, cw, ch, scale, cx, cy, edge, plane=None, NX=5, NY=8):
        s.w, s.h = cw * scale, ch * scale; s.x = cx - s.w / 2; s.y = cy - centre_height(cw, ch) * s.h
        s.cw, s.ch, s.plane, s.NX, s.NY = cw, ch, plane, NX, NY
        s.ax, s.ay = mx.array(s._axis(W, s.x, s.w, cw)), mx.array(s._axis(H, s.y, s.h, ch))
        s.edge = mx.array(np.outer(s._fade(ch, edge[1]), s._fade(cw, edge[0])).astype("f4")) if any(edge) else None
        s._tiles = {}
    @staticmethod
    def _fade(n, e): p = np.linspace(0, 1, n); return smooth(np.minimum(p, 1 - p) / e) if e else np.ones(n)
    @staticmethod
    def _axis(n, x0, size, src):
        """n x src weights: when shrinking, each picture pixel is the average of the clip pixels under it."""
        k = src / size; p = (np.arange(n) - x0) * k; m = np.zeros((n, src), "f4"); taps = max(1, math.ceil(k))
        for j in range(taps):
            q = p + ((j + .5) / taps - .5) * k if taps > 1 else p
            i = np.floor(q).astype(int); f = q - i
            for ii, ww in ((i, 1 - f), (i + 1, f)):
                ok = (ii >= 0) & (ii < src); m[np.arange(n)[ok], ii[ok]] += (ww[ok] / taps)
        return m
    def __call__(s, f): return s.ay @ (f * s.edge if s.edge is not None else f) @ s.ax.T
    def tiles(s, f):
        """The colour each light patch gets from the figure. Light outside the patches goes to the nearest one."""
        h, w = f.shape[-2:]
        if (h, w) not in s._tiles:
            px, py, pw, ph = s.plane
            def axis(n, a, size, b0, bsize, N):
                m = np.zeros((N, n)); e = (a + size * np.arange(n + 1) / n - b0) / bsize * N
                for t in range(N):
                    lo, hi = (-1e9 if t == 0 else t), (1e9 if t == N - 1 else t + 1); m[t] = np.clip(np.minimum(e[1:], hi) - np.maximum(e[:-1], lo), 0, None)
                return mx.array(m.astype("f4"))
            s._tiles[h, w] = axis(h, s.y, s.h, py, ph, s.NY), axis(w, s.x, s.w, px, pw, s.NX).T
        a, b = s._tiles[h, w]; return (a @ f @ b).reshape(3, -1)

def centre_height(cw, ch): return .447 if ch > cw else .5      # strumline puts the middle of a tall figure a little high


# ---------- 3D scenes ----------
def _raw(cmd):
    p = subprocess.run(cmd, capture_output=True)
    if p.returncode: raise SystemExit("Could not read a scene file: " + p.stderr.decode()[-300:])
    return p.stdout

_add_light = mx.fast.metal_kernel(name="glow_add_light", input_names=["B", "c"], output_names=["out"], source=f"""
    uint p = thread_position_in_grid.y * {W} + thread_position_in_grid.x;
    for (uint k = 0; k < 3; k++) {{
        float v = 0; uint b = (k * {W * H} + p) * N;
        for (uint i = 0; i < N; i++) v += float(B[b + i]) * c[k * N + i];
        out[k * {W * H} + p] = v;
    }}""")
class Plates:
    """The light pictures of a 3D scene: one per patch of the figure, added up with the colours of the patches."""
    def __init__(s, folder):
        lost = [f for f in ("plates.json", "light.mkv", "mask.png", "sky.png", "depth.png") if not os.path.exists(f"{folder}/{f}")]
        if lost: raise SystemExit(f"compose: the scene in {folder} is not finished, it has no {', '.join(lost)}. See references/new-scene.md.")
        g = s.geo = json.load(open(f"{folder}/plates.json")); w, h = g["width"], g["height"]; k = W / w
        if abs(h * k - H) > 1: raise SystemExit(f"{folder}: the pictures must be 16:9")
        fit = lambda a: a if w == W else cv2.resize(a, (W, H), interpolation=cv2.INTER_CUBIC)
        v = np.frombuffer(_raw(["ffmpeg", "-v", "error", "-i", f"{folder}/light.mkv", "-vf",
            "scale=in_color_matrix=bt709:in_range=pc:flags=accurate_rnd+full_chroma_inp,format=gbrp16le", "-f", "rawvideo", "-"]), "<u2").reshape(-1, 3, h, w)
        n = g["NX"] * g["NY"]; B = np.empty((3, H * W, n), "f2")
        for i in range(n + 1):
            for c in range(3):
                p = fit((v[i, (c + 2) % 3].astype("f4") / 65535) ** 3 * g["scales"][i]).clip(0)
                if i < n: B[c, :, i] = p.ravel()
                else: s.ambient = (s.ambient if c else []) + [p]
        s.B = mx.array(B); s.ambient = mx.array(np.stack(s.ambient))
        png = lambda f: cv2.imread(f"{folder}/{f}.png", cv2.IMREAD_UNCHANGED).astype("f4")
        s.mask, s.sky = (mx.array(fit(png(f) / 255).clip(0, 1)) for f in ("mask", "sky"))
        s.depth = mx.array(fit(np.expm1(png("depth") / 65535 * np.log1p(1e4))).clip(0, 1e4))
        s.plane = [g[q] * k for q in "xywh"]; s.horizon = g["horizon"] * k
    def light(s, c):
        """c: (3, patches) colours. Returns the picture (3, H, W)."""
        return _add_light(inputs=[s.B, c.astype(mx.float32)], template=[("N", c.shape[1])], grid=(W, H, 1), threadgroup=(16, 16, 1), output_shapes=[(3, H, W)], output_dtypes=[mx.float32])[0]
