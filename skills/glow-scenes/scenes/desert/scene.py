from scenekit import *
ABOUT = "Dunes under the Milky Way, one small person, the figure standing behind the far ridge"
LIGHT, AMBIENT, EDGE = .20, .8, (0, 0)

def setup(s):
    b = ((Xn - 960) * .55 + (Yn - 330)) / 260; way = up(np.exp(-b * b) * (N1[:, :W] * N2[:, :W] * 4) ** 2.2)
    grad = rgb(.004, .007, .018) + rgb(.02, .026, .045) * mx.clip(mx.exp((Y - s.horizon) / 170), 0, 1)
    sky = up(stars(2600)) * (1 + 1.5 * way) + way * rgb(.014, .012, .021) + grad * .45
    fog = (1 - mx.exp(-s.depth / 130)) * (1 - s.sky); twinkle = up(fbm(H, W, 240, 1, 9)) * 60

    def draw(F, L, t):
        G = blur(F, 40) * .7 + blur(F, 170, 16) * 1.6; behind = 1 - .75 * mx.clip(blur(F, 30) * 6, 0, 1).max(0)
        stars_ = sky * (1 + .35 * mx.sin(t * 2 + twinkle)) * behind * s.sky
        return tone(stars_ + L * (1 - .35 * fog) + rgb(.005, .007, .013) * fog + G * (.25 + .3 * fog)), glow(F)
    return draw
