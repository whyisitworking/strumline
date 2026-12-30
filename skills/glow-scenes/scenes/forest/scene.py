from scenekit import *
ABOUT = "A misty forest clearing at night, trunks and grass lit from the middle"
LIGHT, AMBIENT, EDGE = .15, .7, (.16, 0)

def setup(s):
    fog = 1 - mx.exp(-mx.maximum(s.depth - 3, 0) / 22); far = 1 - mx.exp(-mx.maximum(s.depth - 9, 0) / 18)
    haze = rgb(.012, .02, .026) * .8; low = 1 + .9 * mx.exp(-((Y - s.horizon) / 190) ** 2)

    def draw(F, L, t):
        G = blur(F, 45) * .8 + blur(F, 190, 16) * 3.2
        return tone(L * (1 - .45 * far) + (G * .55 + haze) * fog * (.3 + .9 * mist(t)) * low + G * .07), glow(F)
    return draw
