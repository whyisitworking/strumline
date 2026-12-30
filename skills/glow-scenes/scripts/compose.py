#!/usr/bin/env -S uv run --quiet --script
# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.6.0", "opencv-python-headless>=5.1", "mlx>=0.29"]
# ///
"""Put a glowing figure on black into a scene that the figure itself lights."""
import argparse, collections, importlib.util, json, math, os, pathlib, queue, shutil, signal, subprocess, sys, tempfile, threading, time

HERE = pathlib.Path(__file__).resolve().parent; SCENES = HERE.parent / "scenes"
PUSH, BREATH = .035, 40         # the slow push in: 3.5%, and for clips over 20 s in and out again every 40 s

def stop(msg): raise SystemExit(f"compose: {msg}")
def scene_names(): return sorted(p.parent.name for p in SCENES.glob("*/scene.py"))
def load_scene(name):
    spec = importlib.util.spec_from_file_location("scene_" + name.replace("-", "_"), SCENES / name / "scene.py")
    m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m); return m
def seconds(t):
    try:
        v = 0
        for p in str(t).split(":"): v = v * 60 + float(p)
        return v
    except ValueError: raise argparse.ArgumentTypeError(f"'{t}' is not a time; write 75, 1:15 or 1:15.5")
def clock(t): return f"{int(t // 60)}:{int(t % 60):02d}" + (f"{t % 1:.2f}"[1:] if .005 <= t % 1 < .995 else "")
def rough(t): return clock(round(t))

def arguments():
    p = argparse.ArgumentParser(prog="compose", description=__doc__, epilog='Example: compose "Song-ring.mp4" --scene lake')
    p.add_argument("clip", nargs="?", help="the figure on black, a video from strumline")
    p.add_argument("--scene", metavar="NAME", help="one of: " + ", ".join(scene_names()))
    p.add_argument("--scenes", action="store_true", help="describe the scenes and stop")
    p.add_argument("--from", dest="start", type=seconds, default=0, metavar="TIME", help="start here, such as 0:40 (default: the beginning)")
    p.add_argument("--to", dest="end", type=seconds, metavar="TIME", help="stop here, such as 1:20 (default: the end)")
    p.add_argument("--fps", type=int, choices=(30, 60), default=30, help="frames a second (default 30; 60 takes about twice as long)")
    p.add_argument("--size", type=float, default=1, help="size of the figure; 1 is the scene's own, 1.2 is a fifth larger")
    p.add_argument("--x", type=float, help="middle of the figure across the picture, 0 left to 1 right")
    p.add_argument("--y", type=float, help="middle of the figure down the picture, 0 top to 1 bottom")
    p.add_argument("--still", metavar="TIMES", help="save pictures at these times instead of a video, such as 0:50,1:10")
    p.add_argument("--out", metavar="FILE", help="where to save (default: next to the clip, as CLIP-SCENE.mp4)")
    p.add_argument("--force", action="store_true", help="replace the file if it already exists")
    return p, p.parse_args()

def probe(clip):
    r = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=codec_type,codec_name,width,height,duration:format=duration", "-of", "json", clip], capture_output=True, text=True)
    if r.returncode: stop(f"cannot read {clip} as a video.")
    j = json.loads(r.stdout); v = next((s for s in j["streams"] if s["codec_type"] == "video"), None); a = next((s for s in j["streams"] if s["codec_type"] == "audio"), None)
    if not v: stop(f"{clip} has no picture in it.")
    return v["width"], v["height"], float(v.get("duration") or j["format"]["duration"]), a and a["codec_name"]

def main():
    p, a = arguments()
    if a.scenes:
        for n in scene_names(): print(f"{n:{max(map(len, scene_names()))}}  {load_scene_about(n)}")
        return
    if not a.clip or not a.scene: p.print_usage(); stop("give a clip and a --scene. The scenes are: " + ", ".join(scene_names()))
    if a.scene not in scene_names(): stop(f"there is no scene called '{a.scene}'. The scenes are: " + ", ".join(scene_names()))
    if not os.path.isfile(a.clip): stop(f"cannot find {a.clip}")
    for t in ("ffmpeg", "ffprobe"):
        if not shutil.which(t): stop(f"{t} is missing. Install it with: brew install ffmpeg")
    if not .1 <= a.size <= 4: stop("--size must be from 0.1 to 4.")
    if any(v is not None and not 0 <= v <= 1 for v in (a.x, a.y)): stop("--x and --y must be from 0 to 1.")
    cw, ch, length, audio = probe(a.clip); end = min(a.end or length, length)
    if end - a.start < .5 and not a.still: stop(f"the part from --from to --to must be at least half a second, inside a clip of {clock(length)}.")
    if not 0 <= a.start < end: stop(f"--from must be before --to, and the clip is {clock(length)} long.")
    try: stills = [seconds(t) for t in a.still.split(",")] if a.still else None
    except argparse.ArgumentTypeError as e: stop(str(e))
    if stills and max(stills) >= length: stop(f"the clip is only {clock(length)} long.")
    whole = a.start == 0 and end == length; src = pathlib.Path(a.clip); part = "" if whole or stills else f"-{clock(a.start)}-{clock(end)}".replace(":", "m")
    default = f"{src.stem}-{a.scene}{part}{'.png' if stills else '.mp4'}"; out = pathlib.Path(a.out).expanduser() if a.out else src.with_name(default)
    if out.is_dir(): out = out / default
    if out.suffix.lower() != (".png" if stills else ".mp4"): stop(f"--out must end in {'.png' if stills else '.mp4'}")
    if not os.access(out.parent, os.W_OK) and out.parent.is_dir(): stop(f"the folder {out.parent} cannot be written to; choose another with --out.")
    if out.resolve() == src.resolve(): stop("--out is the clip itself; choose another name.")
    if not out.parent.is_dir(): stop(f"there is no folder {out.parent}")
    names = [out.with_name(f"{out.stem}-{clock(t).replace(':', 'm')}.png") for t in stills] if stills else [out]
    for n in names:
        if n.exists() and not a.force: stop(f"{n} already exists. Add --force to replace it.")
    secs = end - a.start; need = 1e9 + (0 if stills else secs * a.fps / 30 * 4e6)
    if shutil.disk_usage(out.parent).free < need: stop(f"not enough free disk space: this may need {need / 1e9:.1f} GB.")

    print(f"Preparing {a.scene}...", flush=True); T0 = time.time()
    r = Renderer(a, a.clip, cw, ch, length)
    if stills:
        import cv2, numpy as np
        for t, n in zip(stills, names):
            r.restart(); x = None
            for i, f in r.frames(max(0, t - .3), min(length, t + 1 / a.fps)): x = r.draw(f, i / a.fps)
            if x is None: stop(f"the clip has no picture at {clock(t)}.")
            if not cv2.imwrite(str(n), np.array(x)[..., ::-1]): stop(f"could not write {n}")
            print(f"Saved {n}")
        return
    video(a, r, out, secs, whole, audio, T0)

def load_scene_about(n): sys.path.insert(0, str(HERE)); return load_scene(n).ABOUT

class Renderer:
    def __init__(s, a, clip, cw, ch, length):
        import mlx.core as mx, numpy as np
        sys.path.insert(0, str(HERE)); import scenekit as K
        s.mx, s.np, s.K, s.fps, s.clip, s.cw, s.ch, s.length = mx, np, K, a.fps, clip, cw, ch, length
        m = load_scene(a.scene); folder = SCENES / a.scene
        s.plates = P = K.Plates(folder) if not hasattr(m, "PLACE") else None
        tall = ch > cw; small = min(cw, ch); moved = a.size != 1 or a.x is not None or a.y is not None or not tall
        if P: x, y, w, h = P.plane; cx, cy, scale = x + w / 2, y + .447 * h, w / small
        else: cx, cy, scale = m.PLACE; scale *= 1080 / small
        cx, cy = K.W * a.x if a.x is not None else cx, K.H * a.y if a.y is not None else cy
        look = s.survey(); edge = list(m.EDGE); framed = getattr(m, "FRAMED", False) and not moved
        if edge[0] < .1 and look[1] > (.01 if edge[0] else .002) and not framed: edge[0] = .16     # a figure cut at the sides of its video: soften the cut
        if edge[1] < .1 and look[2] > .002 and moved: edge[1] = .12
        s.place = K.Placement(cw, ch, scale * a.size, cx, cy, edge, P and P.plane, *((P.geo["NX"], P.geo["NY"]) if P else ()))
        if P:
            c = np.percentile(np.array([np.array(s.place.tiles(mx.array(f))) for f in look[0]]), 80, axis=0).astype("f4")
            top = float(np.percentile(np.array(K.lum(P.light(mx.array(c)))), 96)); s.gain = m.LIGHT / top if top > 1e-7 else 0
            s.ambient = P.ambient * m.AMBIENT
        s.scene = m.setup(P)
        s.grain = [mx.array(g) for g in np.random.default_rng(5).normal(0, .0085, (7, K.H, K.W)).astype("f4")]
        s.vignette = mx.array(1 - .42 * (((K.Xn - 960) / 1250) ** 2 + ((K.Yn - 540) / 900) ** 2).clip(0, 1)); s.restart()
        s.plain = getattr(m, "PLAIN_TIME", False); s.frame = s.compiled(s.plain)

    def restart(s): s.colours = None; s.trouble = ""
    def survey(s):
        """Small frames from the whole clip: how bright it is, and how much light touches the sides, and the top and bottom."""
        np = s.np; w, h = max(2, round(s.cw / 10)), max(2, round(s.ch / 10)); fast = ["-skip_frame", "nokey"] if s.length > 60 else []
        r = subprocess.run(["ffmpeg", "-v", "error", *fast, "-i", s.clip, "-vf", ("" if fast else "fps=30,") + f"scale={w}:{h}:flags=area", "-fps_mode", "passthrough", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"], capture_output=True)
        s.damage = r.stderr.decode(errors="replace").strip()[-200:]
        x = np.frombuffer(r.stdout, "u1"); x = x[:len(x) // (w * h * 3) * w * h * 3].reshape(-1, h, w, 3)
        if not len(x): stop(f"cannot read the pictures in {s.clip}")
        if x.max() < 8: stop("the clip is completely black.")
        f = (x / np.float32(255)) ** np.float32(2.2); lit = lambda e: float(e.max(-1).mean(1).max())
        return f.transpose(0, 3, 1, 2), max(lit(f[:, :, 0]), lit(f[:, :, -1])), max(lit(f[:, 0]), lit(f[:, -1]))

    def frames(s, start, end):
        """(frame number from the start of the clip, picture bytes)"""
        first = round(start * s.fps); n = max(1, round((end - start) * s.fps)); size = s.cw * s.ch * 3; log = tempfile.TemporaryFile()
        p = subprocess.Popen(["ffmpeg", "-v", "error", "-ss", f"{first / s.fps:.6f}", "-i", s.clip, "-an", "-vf", f"fps={s.fps}", "-frames:v", str(n), "-pix_fmt", "rgb24", "-f", "rawvideo", "-"], stdout=subprocess.PIPE, stderr=log, bufsize=0)
        try:
            for i in range(n):
                b = bytearray(size); v = memoryview(b); k = 0
                while k < size and (g := p.stdout.readinto(v[k:])): k += g
                if k < size: break
                yield first + i, b
            p.stdout.close(); p.wait(); log.seek(0); s.trouble = log.read().decode(errors="replace").strip()[-200:]
        finally: p.kill(); p.wait(); log.close()

    def push(s, t):
        return 1 + PUSH * (t / s.length if s.length <= 20 else (1 - math.cos(2 * math.pi * t / BREATH)) / 2)

    def compiled(s, plain):
        """The maths of one frame, in the pieces that can be compiled."""
        mx, K = s.mx, s.K
        def start(raw, colours, k):
            f = (raw.transpose(2, 0, 1) / 255) ** 2.2; F = s.place(f)
            if not s.plates: return F, F, colours
            colours = k * colours + (1 - k) * s.place.tiles(f); return F * s.plates.mask, s.ambient + s.plates.light(colours) * s.gain, colours
        def finish(b, g, z, grain):
            x = K.zoom(K.screen(b * s.vignette, g), z) + grain; return (mx.clip(x, 0, 1) * 255 + .5).astype(mx.uint8).transpose(1, 2, 0)
        if plain:
            start, finish = mx.compile(start), mx.compile(finish)
            def frame(raw, colours, k, t, z, grain): F, L, c = start(raw, colours, k); return finish(*s.scene(F, L, t), z, grain), c
            return frame
        def frame(raw, colours, k, t, z, grain): F, L, c = start(raw, colours, k); return finish(*s.scene(F, L, t), z, grain), c
        return mx.compile(frame)

    def draw(s, raw, t):
        mx = s.mx; k = .55 ** (30 / s.fps) if s.colours is not None else 0.
        x, s.colours = s.frame(mx.array(s.np.frombuffer(raw, "u1").reshape(s.ch, s.cw, 3)), s.colours if s.colours is not None else mx.zeros((3, s.place.NX * s.place.NY)), mx.array(k),
                               t if s.plain else mx.array(t, mx.float32), mx.array(s.push(t), mx.float32), s.grain[int(t * 30 + 1e-6) % 7])
        return x

def video(a, r, out, secs, whole, audio, T0):
    mx, np = r.mx, r.np; from flicker import Flicker, srgb
    fps = a.fps; n = round(secs * fps); tmp = out.with_name(f".{out.stem}.part.mp4"); flick = Flicker(fps)
    sound = []
    if audio:
        sound = ["-map", "1:a:0"] + (["-c:a", "copy"] if whole and audio == "aac" else ["-c:a", "aac", "-b:a", "256k"])
        if not whole: sound += ["-af", f"afade=in:d=0.3,afade=out:st={max(0, secs - .6):.3f}:d=0.6"]
    enc = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{r.K.W}x{r.K.H}", "-r", str(fps), "-i", "-",
        "-ss", str(a.start), "-t", str(secs), "-i", a.clip, "-map", "0:v", *sound,
        "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709",
        "-c:v", "libx264", "-crf", "17", "-preset", "medium", "-movflags", "+faststart", str(tmp)], stdin=subprocess.PIPE)
    inn, done = queue.Queue(8), queue.Queue(8); bad = []
    def reader():
        try:
            for x in r.frames(a.start, a.start + secs): inn.put(x)
        except Exception as e: bad.append(e)
        inn.put(None)
    def writer():
        while (x := done.get()) is not None:
            if bad: continue
            try: enc.stdin.write(x)
            except Exception as e: bad.append(e)
    R, Wt = threading.Thread(target=reader, daemon=True), threading.Thread(target=writer, daemon=True); R.start(); Wt.start()
    wait = collections.deque(); shown = 0; count = 0; T1 = time.time()
    def finish():
        x, g = wait.popleft(); flick.add(srgb(np.array(g) / 255)); done.put(np.ascontiguousarray(x).tobytes())
    try:
        while (item := inn.get()) is not None and not bad:
            i, raw = item; x = r.draw(raw, i / fps); g = x.reshape(27, 40, 48, 40, 3).astype(mx.float32).mean((1, 3))
            mx.async_eval(x, g, *([r.colours] if r.colours is not None else [])); wait.append((x, g)); count += 1
            if len(wait) > 2: finish()
            if count * 10 // n > shown:
                shown = count * 10 // n; el = time.time() - T1; print(f"{shown * 10}% done, {rough(el / count * (n - count))} left", flush=True)
        while wait: finish()
        done.put(None); Wt.join(); enc.stdin.close(); code = enc.wait()
        if bad or code: stop(f"could not write the video{': ' + str(bad[0]) if bad else ''}.")
        if not count: stop("could not read any pictures from the clip.")
        os.replace(tmp, out)
    finally:
        if enc.poll() is None: enc.kill(); enc.wait()
        if tmp.exists(): tmp.unlink()
    if count < n - 2: print(f"WARNING: the pictures in the clip end at {clock(a.start + count / fps)}, before its sound does; the video does too.")
    if r.trouble or r.damage: print(f"WARNING: the clip seems damaged; look at the result with care. ffmpeg says: {(r.trouble or r.damage).splitlines()[-1]}")
    worst, at, mean = flick.result(); el = time.time() - T0
    print(f"Saved {out}\n{clock(secs)} of video, {out.stat().st_size / 1e6:.0f} MB, made in {rough(el)}{'' if audio else ', without sound: the clip has none'}")
    print(f"Flicker: at worst {worst:.1f}% of the picture flashes fast (limit 2%)" + ("" if worst <= 2 else f". TOO MUCH, around {rough(a.start + at)}"))

if __name__ == "__main__":
    signal.signal(signal.SIGTERM, lambda *_: (_ for _ in ()).throw(KeyboardInterrupt()))
    try: main()
    except KeyboardInterrupt: stop("stopped; nothing was saved.")
