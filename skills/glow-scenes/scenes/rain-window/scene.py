from scenekit import *
ABOUT = "A rainy window over a city at night; every drop holds a small upside-down figure"
PLACE = (960, 458.97, 860 / 1080)       # middle of the figure, and its size: 1 = its own pixels
EDGE = (.10, .03)
PLAIN_TIME = True
TRAIL, TOP, BOTTOM = 330, -900, 1500    # a sliding drop starts again at TOP when its trail has left the picture

def disc(im, x, y, rad, c, top=0):
    """A soft out-of-focus lamp, added to im, whose first row is row `top` of the picture."""
    x0, x1, y0, y1 = max(0, int(x - rad - 3)), min(W, int(x + rad + 3)), max(0, int(y - rad - 3)), min(H, int(y + rad + 3))
    if x1 <= x0 or y1 <= y0: return
    d = np.hypot(Xn[y0:y1, x0:x1] - x, Yn[y0:y1, x0:x1] - y)
    im[y0 - top:y1 - top, x0:x1] += ((rad - d) / 9).clip(0, 1)[..., None] * (.75 + .35 * (d / rad) ** 4)[..., None] * c

def drop(x, y, rad, g, el=1.12):
    """Put one drop on the glass g = (look-up x, look-up y, shade, sparkle, cover). Returns the part it changed."""
    x0, x1, y0, y1 = max(0, int(x - rad * 1.3 - 2)), min(W, int(x + rad * 1.3 + 3)), max(0, int(y - rad * 1.4 - 2)), min(H, int(y + rad * 1.4 + 3))
    if x1 <= x0 or y1 <= y0: return None
    p = np.s_[y0:y1, x0:x1]; u = (Xn[p] - x) / rad; v = (Yn[p] - y) / (rad * el); d = np.hypot(u, v * (1 - .12 * v)); i = ((1 - d) * rad / 1.3).clip(0, 1)
    z = (1 - (d ** 2).clip(0, 1)) ** .5; k = (1.25 - z) * (260 + rad * 9); mx_, my_, shade, spark, cover = g
    mx_[p] = np.where(i > 0, (x - u * k).clip(0, W - 1), mx_[p]); my_[p] = np.where(i > 0, (y - v * k).clip(0, H - 1), my_[p])
    shade[p] = shade[p] * (1 - i) + i * (.35 + .85 * z); spark[p] = spark[p] * (1 - i) + i * np.exp(-((u + .36) ** 2 + (v + .42) ** 2) / .022) * .16
    cover[p] = np.maximum(cover[p], i); return p

def setup(s):
    r = np.random.default_rng(4); city = np.zeros((H, W, 3), "f4")
    pal = np.float32([[1, .55, .2], [1, .72, .42], [1, .35, .15], [.25, .6, 1], [.2, .85, .8], [1, .2, .3], [.95, .9, .8]])
    for _ in range(95):
        y = 660 + r.normal() * 150 - abs(r.normal()) * 70; x = r.uniform(-40, W + 40); rad = r.uniform(34, 92); side = .2 + .8 * min(1, abs(x - 960) / 620)
        disc(city, x, y, rad, pal[r.choice(7, p=[.27, .22, .13, .14, .08, .08, .08])] * r.uniform(.008, .075) * side)
    city += np.exp(-((Yn - 740) / 260) ** 2)[..., None] * np.float32([.028, .018, .022]) + np.float32([.004, .006, .012])
    cars = [(r.uniform(0, W), r.uniform(820, 900), r.choice([-1, 1]) * r.uniform(26, 60), r.uniform(26, 46)) for _ in range(9)]
    glass = [Xn.copy(), Yn.copy(), np.ones((H, W), "f4"), np.zeros((H, W), "f4"), np.zeros((H, W), "f4")]
    for _ in range(2600): drop(r.uniform(0, W), r.uniform(0, H), 1.2 + 2.2 * r.random() ** 2, glass)
    pts = []
    for _ in range(1500):
        x, y = r.uniform(0, W), r.uniform(0, H); rad = 4 + 15 * r.random() ** 3.2
        if all((x - a) ** 2 + (y - b) ** 2 > (rad + c + 2) ** 2 for a, b, c in pts): pts.append((x, y, rad)); drop(x, y, rad, glass, 1.05 + .3 * r.random())
    slides = [(r.uniform(80, W - 80), r.uniform(-900, 900), r.uniform(9, 14), r.uniform(45, 130), r.uniform(0, 9)) for _ in range(13)]
    fog = up(.7 + .6 * N1[:, :W]); base = up(city); top, low = 770, 950; work = [g.copy() for g in glass]

    def slide(t):
        """The glass with its sliding drops at time t. Only what the drops touched is put back afterwards."""
        dirty = []; mx_, my_, shade, spark, cover = work
        for n, (x, y, rad, v, ph) in enumerate(slides):
            q, y = divmod(y + v * t - TOP, BOTTOM - TOP); y += TOP + 18 * math.sin(t * 1.7 + ph)
            if q: x = 80 + (x - 80 + q * 617.3 + n * 131) % (W - 160)       # a new path each time round
            y0, y1 = int(max(0, y - TRAIL)), int(np.clip(y, 0, H))
            if y1 > y0 + 2:
                a_, b_ = int(max(0, x - 30)), int(min(W, x + 30)); p = np.s_[y0:y1, a_:b_]; rows = np.arange(y0, y1); cx = x + 5 * np.sin(rows * .013 + ph)
                a = ((rad * .62 - np.abs(Xn[p] - cx[:, None])) / 2).clip(0, 1) * ((rows - y + TRAIL) / TRAIL).clip(0, 1)[:, None]; on = a > .35
                mx_[p] = np.where(on, Xn[p], mx_[p]); my_[p] = np.where(on, Yn[p], my_[p]); shade[p] = shade[p] * (1 - a) + a * .9; spark[p] *= 1 - a; cover[p] *= 1 - a
                dirty.append(p)
            p = drop(x + 5 * math.sin(y * .013 + ph), y, rad, work, 1.35)
            if p: dirty.append(p)
        out = [mx.array(g) for g in work]
        for p in dirty:
            for g, o in zip(work, glass): g[p] = o[p]
        return out

    def draw(F, L, t):
        road = np.zeros((low - top, W, 3), "f4")
        for x, y, v, rad in cars: disc(road, (x + v * t) % (W + 120) - 60, y, rad, np.float32([1, .1, .06] if v > 0 else [1, .85, .6]) * .085, top)
        G = blur(F, 22) * .8 + blur(F, 120) * 2.2; view = base + mx.pad(up(road), ((0, 0), (top, H - low), (0, 0))) + G * .55 * fog
        mx_, my_, shade, spark, cover = slide(t); inside = remap(view * 1.5 + blur(F, 5, 2) * 2.2, mx_, my_)
        return tone(view * (1 - cover) + inside * shade * cover + spark * (.25 + 2.5 * lum(G)) * cover), glow(F) * (1 - .55 * cover)
    return draw
