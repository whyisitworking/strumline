#!/usr/bin/env -S uv run --quiet --script
# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.6.0", "opencv-python-headless>=5.1"]
# ///
"""Shrink the pictures render_plates.py made (about 500 MB) into a scene folder (a few MB).

    pack_plates.py RENDERED_FOLDER SCENE_FOLDER [--crf 6]

light.mkv    the 40 light pictures and the ambient one, cube-root coded, 12-bit HEVC
mask.png     1 where the figure is visible, 0 where something stands in front of it
sky.png      1 where the camera sees nothing but sky
depth.png    distance from the camera, 16-bit, logarithmic
plates.json  where the figure stands in the picture, and the brightness scale of each light picture
"""
import argparse, glob, json, os, subprocess
import cv2, numpy as np

DEPTH_MAX = 1e4

def main():
    a = argparse.ArgumentParser()
    a.add_argument("src"); a.add_argument("dst"); a.add_argument("--crf", type=float, default=6)
    a = a.parse_args()
    tiles = sorted(glob.glob(f"{a.src}/tile*.npy")) + [f"{a.src}/ambient.npy"]
    geo = json.load(open(f"{a.src}/geo.json"))
    h, w = np.load(tiles[0], mmap_mode="r").shape[:2]
    os.makedirs(a.dst, exist_ok=True)
    enc = subprocess.Popen(
        ["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "gbrp16le", "-s", f"{w}x{h}", "-r", "1", "-i", "-",
         "-vf", "scale=out_color_matrix=bt709:out_range=pc:flags=accurate_rnd+full_chroma_int,format=yuv444p12le",
         "-c:v", "libx265", "-preset", "slow", "-crf", str(a.crf), "-x265-params", "log-level=error:range=full:colormatrix=bt709:aq-mode=3",
         "-color_range", "pc", "-colorspace", "bt709", f"{a.dst}/light.mkv"], stdin=subprocess.PIPE)
    scales = []
    for f in tiles:
        x = np.nan_to_num(np.load(f).astype("f4")).clip(0)
        s = max(float(x.max()), 1e-6); scales.append(s)
        v = (np.cbrt(x / s) * 65535 + .5).astype("<u2")
        enc.stdin.write(v[..., [1, 2, 0]].transpose(2, 0, 1).tobytes())
    enc.stdin.close()
    if enc.wait(): raise SystemExit("ffmpeg could not write light.mkv")
    one = lambda n: np.nan_to_num(np.load(f"{a.src}/{n}.npy").astype("f4"), posinf=DEPTH_MAX)[..., 0]
    for n in ("mask", "sky"): cv2.imwrite(f"{a.dst}/{n}.png", (one(n).clip(0, 1) * 255 + .5).astype("u1"))
    d = np.log1p(one("depth").clip(0, DEPTH_MAX)) / np.log1p(DEPTH_MAX)
    cv2.imwrite(f"{a.dst}/depth.png", (d * 65535 + .5).astype("u2"), [cv2.IMWRITE_PNG_COMPRESSION, 9])
    json.dump({**geo, "width": w, "height": h, "scales": scales}, open(f"{a.dst}/plates.json", "w"))
    mb = sum(os.path.getsize(f"{a.dst}/{n}") for n in ("light.mkv", "mask.png", "sky.png", "depth.png")) / 1e6
    print(f"{a.dst}: {mb:.1f} MB")

if __name__ == "__main__": main()
