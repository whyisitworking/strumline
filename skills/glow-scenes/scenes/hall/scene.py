from scenekit import *
ABOUT = "A tall concrete hall, the figure in a window at the far end, one person watching"
LIGHT, AMBIENT, EDGE = .12, .45, (0, 0)
FRAMED = True       # the window frame hides the sides of the figure

def setup(s):
    fog = 1 - mx.exp(-s.depth / 60)

    def draw(F, L, t):
        G = blur(F, 40) * .9 + blur(F, 150, 16) * 1.6
        return tone(L + G * (.15 + fog) * (.6 + .5 * mist(t))), glow(F)
    return draw
