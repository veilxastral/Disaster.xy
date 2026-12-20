#!/usr/bin/env python3
"""Turn the full-body character pictures (flat magenta or green background)
into clean cut-outs for the character select screen and register them in
the sprite manifest as spr_full_<name> (one frame, module "menus").

Usage: fullbody.py <src_dir> <assets_dir>
  src_dir holds spr_menu_<name>.jpg/png files.
"""
import json, os, sys
from collections import deque
import numpy as np
from PIL import Image

BOX_W, BOX_H = 392, 352          # drawn size in pixels on the 960x540 menu frame
KEYS = {}                        # name -> key colour for pictures not made on magenta
MAGENTA = (255, 0, 255)


def cut(path, key):
    im = Image.open(path).convert("RGB")
    a = np.asarray(im).astype(np.float32)
    h, w, _ = a.shape
    d = np.sqrt(((a - np.array(key, np.float32)) ** 2).sum(2))
    # Background = everything reachable from the border through key-like colour.
    near = d < 150
    bg = np.zeros((h, w), bool)
    q = deque()
    for x in range(w):
        for y in (0, h - 1):
            if near[y, x] and not bg[y, x]:
                bg[y, x] = True; q.append((y, x))
    for y in range(h):
        for x in (0, w - 1):
            if near[y, x] and not bg[y, x]:
                bg[y, x] = True; q.append((y, x))
    while q:
        y, x = q.popleft()
        for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            ny, nx = y + dy, x + dx
            if 0 <= ny < h and 0 <= nx < w and near[ny, nx] and not bg[ny, nx]:
                bg[ny, nx] = True; q.append((ny, nx))
    # Closed pockets of background (between arms and legs): strict match only.
    bg |= d < 60
    # Soft edge: alpha ramps with the distance to the key colour on background pixels.
    alpha = np.ones((h, w), np.float32)
    ramp = np.clip((d - 60.0) / 90.0, 0.0, 1.0)
    alpha[bg] = ramp[bg]
    # Remove the key colour spill from half-transparent edge pixels.
    k = np.array(key, np.float32)
    al = np.maximum(alpha, 1e-3)[..., None]
    col = np.clip((a - (1 - al) * k) / al, 0, 255)
    col[alpha >= 0.999] = a[alpha >= 0.999]
    rgba = np.dstack([col, alpha * 255]).astype(np.uint8)
    img = Image.fromarray(rgba, "RGBA")
    bb = img.getchannel("A").point(lambda v: 255 if v > 24 else 0).getbbox()
    return img.crop(bb)


def fit(img):
    s = min(BOX_W / img.width, BOX_H / img.height)
    nw, nh = max(1, round(img.width * s)), max(1, round(img.height * s))
    # Resize premultiplied so edges do not pick up dark halos.
    a = np.asarray(img).astype(np.float32) / 255.0
    pm = a.copy(); pm[..., :3] *= pm[..., 3:4]
    r = np.dstack([np.asarray(Image.fromarray((pm[..., c] * 255).astype(np.uint8)).resize((nw, nh), Image.LANCZOS)).astype(np.float32) / 255 for c in range(4)])
    al = np.maximum(r[..., 3:4], 1e-4)
    rgb = np.clip(r[..., :3] / al, 0, 1)
    out = np.dstack([rgb, r[..., 3:4]]) * 255
    out[r[..., 3] < 0.02] = 0
    return Image.fromarray(out.round().astype(np.uint8), "RGBA")


def main():
    src, assets = sys.argv[1], sys.argv[2]
    man_path = os.path.join(assets, "sprites", "sprite_manifest.json")
    m = json.load(open(man_path))
    out_dir = os.path.join(assets, "sprites", "ui", "fullbody")
    os.makedirs(out_dir, exist_ok=True)
    for fn in sorted(os.listdir(src)):
        base, ext = os.path.splitext(fn)
        if not base.startswith("spr_menu_") or ext.lower() not in (".jpg", ".jpeg", ".png"):
            continue
        name = base[len("spr_menu_"):]
        img = fit(cut(os.path.join(src, fn), KEYS.get(name, MAGENTA)))
        rel = f"ui/fullbody/{name}.png"
        img.save(os.path.join(assets, "sprites", rel), optimize=True)
        if rel in m["files"]:
            idx = m["files"].index(rel)
        else:
            m["files"].append(rel); m["file_modules"].append("menus"); idx = len(m["files"]) - 1
        w, h = img.size
        m["sprites"][f"spr_full_{name}"] = {
            "module": "menus", "width": w, "height": h, "origin_x": 0, "origin_y": 0, "fps": 1.0,
            "bbox": [0, 0, w - 1, h - 1],
            "frames": [[{"file": idx, "w": w, "h": h, "dx": 0, "dy": 0, "sx": 0, "sy": 0}]],
            "collision_kind": 1, "bbox_mode": 0, "mask": None,
        }
        print(f"spr_full_{name}: {w}x{h}")
    with open(man_path, "w") as f:
        json.dump(m, f, separators=(",", ":"))


if __name__ == "__main__":
    main()
