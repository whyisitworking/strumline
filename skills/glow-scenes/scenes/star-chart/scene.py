from scenekit import *
ABOUT = "An old star chart on dark blue paper, gold ink that only shows where the figure lights it"
PLACE = (960, 548, .7431)       # middle of the figure, and its size: 1 = its own pixels
EDGE = (.04, .04)

def rings(seed=12, N=2400):
    """The chart as two discs, so that they can turn against each other."""
    r = np.random.default_rng(seed); c = N / 2; new = lambda: np.zeros((N, N), "u1")
    P = lambda a, q: (int((c + q * math.cos(a)) * 16), int((c + q * math.sin(a)) * 16))
    def circ(im, q, w=1, v=255): cv2.circle(im, (int(c * 16), int(c * 16)), int(q * 16), v, w, cv2.LINE_AA, 4)
    def line(im, a, b, w=1, v=255): cv2.line(im, a, b, v, w, cv2.LINE_AA, 4)
    font = cv2.FONT_HERSHEY_COMPLEX; wide = lambda ch, sz: cv2.getTextSize(ch, font, sz, 1)[0][0] + 3
    def text(im, s, a, q, sz, v=230):
        an = a - sum(wide(ch, sz) for ch in s) / 2 / q
        for ch in s:
            w = wide(ch, sz); m = an + w / 2 / q; x, y = c + q * math.cos(m), c + q * math.sin(m); t = np.zeros((90, 90), "u1")
            cv2.putText(t, ch, (45 - w // 2, 45 + int(11 * sz)), font, sz, int(v), 1, cv2.LINE_AA)
            t = cv2.warpAffine(t, cv2.getRotationMatrix2D((45, 45), -math.degrees(m) - 90, 1), (90, 90)); x, y = int(x) - 45, int(y) - 45
            if 0 <= x < N - 90 and 0 <= y < N - 90: im[y:y + 90, x:x + 90] = np.maximum(im[y:y + 90, x:x + 90], t)
            an += w / q
    out, inn = new(), new(); pi = math.pi
    for q, w in ((560, 2), (572, 1), (640, 1), (650, 3), (900, 1), (908, 1), (1010, 2), (1100, 1)): circ(out, q, w)
    for i in range(720):
        a = pi * i / 360; line(out, P(a, 560), P(a, 572 if i % 2 else 582 if i % 10 else 596))
        if i % 4 == 0: line(out, P(a, 900), P(a, 908 if i % 20 else 930))
    for i, name in enumerate("ARIES TAURUS GEMINI CANCER LEO VIRGO LIBRA SCORPIUS SAGITTARIUS CAPRICORNUS AQUARIUS PISCES".split()):
        a = 2 * pi * i / 12; line(out, P(a, 596), P(a, 1100), 1, 150); text(out, name, a + pi / 12, 617, .62)
        for k in range(1, 3): text(out, str(i * 30 + k * 10), a + k * pi / 18, 950, .42, 180)
    for q in (150, 262, 264, 380, 500, 540): circ(inn, q, 1 if q != 540 else 2)
    for i in range(24): a = 2 * pi * i / 24; line(inn, P(a, 264 if i % 2 else 150), P(a, 540), 1, 120)
    for i in range(6): cv2.ellipse(inn, (int(c), int(c)), (500, 190), math.degrees(2 * pi * i / 6) / 2, 0, 360, 130, 1, cv2.LINE_AA)
    for i in range(360): a = 2 * pi * i / 360; line(inn, P(a, 540), P(a, 532 if i % 5 else 522))
    for im, lo, hi, n in ((out, 665, 885, 34), (inn, 160, 520, 22)):       # constellations, then loose stars
        for _ in range(n):
            a = r.uniform(0, 6.28); q = r.uniform(lo, hi); prev = None
            for _ in range(r.integers(3, 7)):
                p = P(a, q); cv2.circle(im, p, int(r.uniform(2, 5.5) * 16), 255, -1, cv2.LINE_AA, 4)
                if prev: line(im, prev, p, 1, 170)
                prev = p; a += r.uniform(-.07, .09); q = np.clip(q + r.uniform(-60, 60), lo, hi)
        for _ in range(n * 22): a = r.uniform(0, 6.28); cv2.circle(im, P(a, r.uniform(lo, hi)), int(r.uniform(.7, 1.8) * 16), 200, -1, cv2.LINE_AA, 4)
    return up(out / 255), up(inn / 255), c

def setup(s):
    out, inn, c = rings(); r = np.random.default_rng(5); r.normal(size=7 * H * W)      # skip ahead: keeps the approved paper
    fibre = cv2.GaussianBlur(r.normal(0, 1, (H, W)).astype("f4"), (0, 0), 1.1); a, b = N1[:, :W], N2[:, :W]
    crease = 1 - .35 * np.exp(-np.abs(Xn - 640 - 24 * a) / 3) - .35 * np.exp(-np.abs(Xn - 1290 - 20 * b) / 3) - .3 * np.exp(-np.abs(Yn - 548 - 14 * b) / 3)
    paper = up((.55 + .9 * fbm(H, W, 5, 8, 31) + .10 * fibre) * crease) * rgb(.16, .19, .26); gold = rgb(1.25, .92, .48) * .85; wear = up(.45 + .9 * b)
    dx, dy = X - 960, Y - 548
    def turn(im, d):
        d = d * math.pi / 180; a, b = mx.cos(d), mx.sin(d); return remap(im, c + a * dx - b * dy, c + b * dx + a * dy, "black")

    def draw(F, L, t):
        light = blur(F, 16, 4) * 1.6 + blur(F, 60) * 3.4 + blur(F, 210, 16) * 7 + rgb(.05, .045, .04)
        ink = mx.clip(turn(out, -.5 * t) + turn(inn, 1.2 * t), 0, 1) * wear
        return tone(light * (paper * (1 - ink) + gold * ink)), glow(F)
    return draw
