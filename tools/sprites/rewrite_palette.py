#!/usr/bin/env python3
"""Brings Rewrite in line with the other characters: 15 colours and clean
edges, and run/walk cycles without doubled frames.

Usage: rewrite_palette.py <assets/sprites>
"""
import json, os, sys
import numpy as np
from PIL import Image

SP = sys.argv[1]
COLORS = 15
man_path = os.path.join(SP, "sprite_manifest.json")
m = json.load(open(man_path))
files, sprites = m["files"], m["sprites"]

groups = {
    "normal": sorted(n for n in sprites if n.startswith("spr_rewrite_") and not n.startswith("spr_rewrite_bw_")),
    "bw": sorted(n for n in sprites if n.startswith("spr_rewrite_bw_")),
}


def palette(px, k):
    """k colours for these pixels. Each distinct colour counts by the log of
    how often it appears, so the big dark outline does not eat the palette."""
    cols, cnt = np.unique(px, axis=0, return_counts=True)
    cols = cols.astype(float)
    w = np.log1p(cnt)
    # start from colours far apart, then refine
    cen = [cols[np.argmax(w)]]
    for _ in range(k - 1):
        d = np.min([((cols - c) ** 2).sum(1) for c in cen], axis=0) * w
        cen.append(cols[np.argmax(d)])
    cen = np.array(cen)
    for _ in range(30):
        lab = ((cols[:, None, :] - cen[None]) ** 2).sum(-1).argmin(1)
        for i in range(k):
            sel = lab == i
            if sel.any():
                cen[i] = (cols[sel] * w[sel, None]).sum(0) / w[sel].sum()
    return np.round(cen).astype(int)


def atlas_files(names):
    out = set()
    for n in names:
        for fr in sprites[n]["frames"]:
            for p in fr:
                out.add(p["file"])
    return sorted(out)


for g, names in groups.items():
    fis = atlas_files(names)
    ims = {fi: np.asarray(Image.open(os.path.join(SP, files[fi])).convert("RGBA")).copy() for fi in fis}
    # One palette for the whole character, from every visible pixel.
    px = np.concatenate([a[a[..., 3] >= 128][:, :3] for a in ims.values()])
    pal = palette(px, COLORS)
    for fi, a in ims.items():
        rgb = a[..., :3].reshape(-1, 3).astype(int)
        d = ((rgb[:, None, :] - pal[None, :, :]) ** 2).sum(-1)
        near = pal[d.argmin(1)].reshape(a.shape[0], a.shape[1], 3)
        out = np.zeros_like(a)
        solid = a[..., 3] >= 128
        out[solid, :3] = near[solid]
        out[solid, 3] = 255
        Image.fromarray(out.astype(np.uint8), "RGBA").save(os.path.join(SP, files[fi]), optimize=True)
    print(g, len(names), "sprites,", len(fis), "atlases, palette", pal.tolist())


def frame_px(n, fr):
    s = sprites[n]
    can = Image.new("RGBA", (s["width"], s["height"]))
    for p in fr:
        a = Image.open(os.path.join(SP, files[p["file"]])).convert("RGBA")
        can.alpha_composite(a.crop((p["sx"], p["sy"], p["sx"] + p["w"], p["sy"] + p["h"])), (max(0, p["dx"]), max(0, p["dy"])))
    return np.asarray(can).astype(int)


# Run and walk loop: a frame that barely differs from the one before it
# reads as a stutter, so it goes, and the speed drops to keep the stride.
for n in [x for x in sprites if x.startswith("spr_rewrite_") and x.rsplit("_", 1)[-1] in ("run", "walk")]:
    s = sprites[n]
    fr = s["frames"]
    keep = [fr[0]]
    last = frame_px(n, fr[0])
    for f in fr[1:]:
        cur = frame_px(n, f)
        if np.abs(cur - last).mean() >= 15:
            keep.append(f)
            last = cur
    # the loop's seam: last frame against the first
    if len(keep) > 2 and np.abs(frame_px(n, keep[-1]) - frame_px(n, keep[0])).mean() < 15:
        keep.pop()
    if len(keep) < len(fr):
        s["fps"] = round(s["fps"] * len(keep) / len(fr), 1)
        s["frames"] = keep
        print(n, len(fr), "->", len(keep), "frames, fps", s["fps"])

json.dump(m, open(man_path, "w"), separators=(",", ":"))
