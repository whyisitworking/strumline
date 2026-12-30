from scenekit import *
ABOUT = "A still mountain lake under stars, with the figure mirrored in the water"
LIGHT, AMBIENT, EDGE = .13, .9, (.10, 0)

def setup(s):
    hz = int(s.horizon) + 7; ground = 1 - s.sky; yy = np.maximum(Yn - hz, 1.5)
    sky = up(stars(1500, 8)) + rgb(.005, .009, .022) + rgb(.014, .018, .032) * mx.clip(mx.exp((Y - s.horizon) / 150), 0, 1)
    fog = 1 - mx.exp(-s.depth / 420); low = mx.exp(-((Y - s.horizon) / 60) ** 2)
    na, nb = up(fbm(1024, 1024, 16, 4, 21)), up(fbm(1024, 1024, 16, 4, 22))
    wx, wz = up((Xn - 960) / yy * 2.2), up(700 / yy)
    def wave(t, o, n, sx, sz): return remap(n, (wx * sx * 22 + (t * 9 + o)) % 1023, (wz * sz * 22 + (o * 3 - t * 26)) % 1023) - .5
    den = up(np.clip(yy / 60, .25, 1)); fade = up(.88 - .42 * np.clip((Yn - hz) / (H - hz), 0, 1)); water = up(np.clip(Yn - hz + 1, 0, 2) / 2)

    def draw(F, L, t):
        G = blur(F, 45) * .8 + blur(F, 170, 16) * 2.2; m = mist(t, 10, -6)
        behind = 1 - .7 * mx.clip(blur(F, 40) * 6, 0, 1).max(0)
        scene = sky * s.sky * behind + L * (1 - .5 * fog) * ground + G * (.25 + .55 * fog * m) + (G * .9 + rgb(.012, .016, .028)) * low * m * 1.2
        full = scene + F * 1.1; mirror = 0
        for o in (0, 170, 390):
            a = wave(t, o, na, 1, 1) + .6 * wave(t * 1.3, o + 77, nb, 2.3, 2.1); c = wave(t, o + 50, nb, 1, 1)
            mirror = mirror + remap(full, X + c * 34 * den, mx.clip(2 * hz - Y + a * 150 * den, 0, hz - 2))
        x = tone(scene) * (1 - water) + tone((mirror / 3 * fade + rgb(.002, .004, .007)) * 1.1) * water
        return x, glow(F) * (1 - water)
    return draw
