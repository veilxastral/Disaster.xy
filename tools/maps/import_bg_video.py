#!/usr/bin/env python3
"""Turn a looping background video (Google Flow, 16:9) into a moving map background.

Usage: import_bg_video.py <room> <video.mp4> [--frames 24] [--width 640] [--colors 256]

Takes <frames> evenly spaced frames over the whole clip, scales them to <width>
(16:9), stores them as palette PNGs next to the map's tiles and registers sprite
bgvid_<map>. When that sprite exists the game draws it in place of the map's
background layers behind the tiles: a little larger than the screen, sliding
with the camera, with a crossfade between frames (see Level::draw_bg_video).
Fog and anything drawn in front of the tiles stay as they are.
Needs ffmpeg on PATH.
"""
import json, os, sys, argparse, subprocess, tempfile, glob
from PIL import Image

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
A = os.path.join(ROOT, "assets")


def duration(path):
    out = subprocess.run(["ffmpeg", "-i", path], capture_output=True, text=True).stderr
    for line in out.splitlines():
        if "Duration:" in line:
            h, m, s = line.split("Duration:")[1].split(",")[0].strip().split(":")
            return int(h) * 3600 + int(m) * 60 + float(s)
    sys.exit("could not read the video length")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("room")
    ap.add_argument("video")
    ap.add_argument("--frames", type=int, default=24)
    ap.add_argument("--width", type=int, default=640)
    ap.add_argument("--colors", type=int, default=256)
    a = ap.parse_args()
    room = a.room if a.room.startswith("room_") else "room_" + a.room
    short = room[len("room_"):]
    M = json.load(open(f"{A}/sprites/sprite_manifest.json"))
    S, files, mods = M["sprites"], M["files"], M["file_modules"]
    r = json.load(open(f"{A}/world/rooms/{room}.json"))
    tl = r["tile_layers"][0]
    tile = S[tl["sprite"]]
    folder = os.path.dirname(files[tile["frames"][0][0]["file"]])
    module = tile["module"]
    dur = duration(a.video)
    w = a.width
    h = round(w * 9 / 16)
    n = a.frames
    fps_out = n / dur
    with tempfile.TemporaryDirectory() as td:
        subprocess.run(
            ["ffmpeg", "-v", "error", "-i", a.video, "-vf", f"fps={fps_out:.6f},scale={w}:{h}:flags=lanczos", "-frames:v", str(n), f"{td}/f%03d.png"],
            check=True,
        )
        got = sorted(glob.glob(f"{td}/f*.png"))
        if not got:
            sys.exit("no frames decoded")
        os.makedirs(f"{A}/sprites/{folder}/art", exist_ok=True)
        for old in glob.glob(f"{A}/sprites/{folder}/art/bgvid_{short}_*.png"):
            os.remove(old)
        frames = []
        total = 0
        for i, f in enumerate(got):
            im = Image.open(f).convert("RGB")
            if a.colors:
                im = im.quantize(colors=a.colors, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.FLOYDSTEINBERG)
            rel = f"{folder}/art/bgvid_{short}_{i:02d}.png"
            im.save(f"{A}/sprites/{rel}", optimize=True)
            total += os.path.getsize(f"{A}/sprites/{rel}")
            if rel in files:
                fi = files.index(rel)
            else:
                files.append(rel)
                mods.append(module)
                fi = len(files) - 1
            frames.append([{"file": fi, "w": w, "h": h, "dx": 0, "dy": 0, "sx": 0, "sy": 0}])
    name = f"bgvid_{short}"
    S[name] = {
        "module": module, "width": w, "height": h, "origin_x": 0, "origin_y": 0,
        "fps": round(len(frames) / dur, 4), "bbox": [0, 0, w - 1, h - 1], "frames": frames,
        "collision_kind": 1, "bbox_mode": 0, "mask": None,
    }
    with open(f"{A}/sprites/sprite_manifest.json", "w") as f:
        json.dump(M, f, separators=(",", ":"))
    ram = len(frames) * w * h * 4 / 1e6
    print(f"{name}: {len(frames)} frames {w}x{h} over {dur:.1f}s ({len(frames)/dur:.2f} fps), files {total/1e6:.2f} MB, RAM ~{ram:.1f} MB")


if __name__ == "__main__":
    main()
