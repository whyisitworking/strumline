"""How much of the picture flashes faster than 3 times a second (a rise and fall of .1 in relative brightness)."""
import numpy as np

class Flicker:
    """Feed it one 27 x 48 grid of relative brightness (0 to 1) per frame."""
    def __init__(s, fps): s.fps, s.F, s.ref, s.total = fps, [], None, 0.
    def add(s, v):
        s.total += float(v.mean())
        if s.ref is None: s.ref, s.up = v.copy(), np.zeros(v.shape, bool); s.F.append(s.up.copy()); return
        rise = ~s.up & (v - s.ref >= .1); fall = s.up & (s.ref - v >= .1); s.F.append(fall); s.up = (s.up | rise) & ~fall
        s.ref = np.where(rise | fall, v, np.where(s.up, np.maximum(s.ref, v), np.minimum(s.ref, v)))
    def result(s):
        """(worst share of the picture in percent, the second where it ends, mean brightness)"""
        c = np.cumsum(np.concatenate([np.zeros((1, *s.F[0].shape), int), np.array(s.F, int)]), 0); n = min(s.fps, len(s.F))
        a = ((c[n:] - c[:-n]) > 3).mean((1, 2)); i = int(a.argmax()); return 100 * a[i], (i + n) / s.fps, s.total / len(s.F)

def srgb(x): return np.where(x <= .04045, x / 12.92, ((x + .055) / 1.055) ** 2.4) @ [.2126, .7152, .0722]
