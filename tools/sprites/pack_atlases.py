#!/usr/bin/env python3
"""Packs every sprite's frames into one atlas image (one per animation).

Before: assets/sprites/<Group>/<Anim>/frame_NN.png, one file per frame.
After:  assets/sprites/<Group>/<sprite_name>.png, all frames of the sprite
        side by side; the manifest's pieces say where each frame sits
        (sx, sy). A very large sprite spills onto <sprite_name>_2.png etc.

Usage: pack_atlases.py <assets/sprites> [names_to_drop.txt]
"""
import json, os, sys
from PIL import Image

SP = sys.argv[1]
drop = set()
if len(sys.argv) > 2:
    drop = {l.strip() for l in open(sys.argv[2]) if l.strip()}
MAXW = 4096
MAXH = 4096
PAD = 1  # each piece's edge pixels are repeated once around it

man_path = os.path.join(SP, "sprite_manifest.json")
m = json.load(open(man_path))
files, fmods, sprites = m["files"], m["file_modules"], m["sprites"]
for n in drop:
    sprites.pop(n, None)

new_files, new_mods = [], []
old_files_used = set()
for name in sorted(sprites):
    s = sprites[name]
    pieces = []
    seen = {}
    for fr in s["frames"]:
        for p in fr:
            if p["file"] not in seen:
                seen[p["file"]] = None
                pieces.append(p["file"])
    if not pieces:
        continue
    imgs = {fi: Image.open(os.path.join(SP, files[fi])).convert("RGBA") for fi in pieces}
    old_files_used.update(pieces)
    # Shelf packing, tallest first, onto pages of at most MAXW x MAXH.
    order = sorted(pieces, key=lambda fi: (-imgs[fi].height, -imgs[fi].width))
    pages = [[]]  # each: list of (fi, x, y)
    x = y = shelf_h = 0
    page_w = page_h = 0
    sizes = []
    for fi in order:
        w, h = imgs[fi].width + 2 * PAD, imgs[fi].height + 2 * PAD
        if x + w > MAXW and x > 0:
            x, y, shelf_h = 0, y + shelf_h, 0
        if y + h > MAXH and pages[-1]:
            sizes.append((page_w, page_h))
            pages.append([])
            x = y = shelf_h = page_w = page_h = 0
        pages[-1].append((fi, x, y))
        x += w
        shelf_h = max(shelf_h, h)
        page_w, page_h = max(page_w, x), max(page_h, y + shelf_h)
    sizes.append((page_w, page_h))
    # Where the atlas goes: the folder that held the sprite's frame folder.
    first = files[pieces[0]]
    folder = os.path.dirname(os.path.dirname(first)) or os.path.dirname(first)
    where = {}
    for pi, (page, (pw, ph)) in enumerate(zip(pages, sizes)):
        atlas = Image.new("RGBA", (pw, ph), (0, 0, 0, 0))
        for fi, ax, ay in page:
            im = imgs[fi]
            w, h = im.size
            # repeated edges so smooth scaling never reads a neighbour
            atlas.paste(im.crop((0, 0, w, 1)).resize((w, 1)), (ax + PAD, ay))
            atlas.paste(im.crop((0, h - 1, w, h)), (ax + PAD, ay + PAD + h))
            col_l = im.crop((0, 0, 1, h))
            col_r = im.crop((w - 1, 0, w, h))
            atlas.paste(col_l, (ax, ay + PAD))
            atlas.paste(col_r, (ax + PAD + w, ay + PAD))
            for cx, cy, sx, sy in ((ax, ay, 0, 0), (ax + PAD + w, ay, w - 1, 0), (ax, ay + PAD + h, 0, h - 1), (ax + PAD + w, ay + PAD + h, w - 1, h - 1)):
                atlas.putpixel((cx, cy), im.getpixel((sx, sy)))
            atlas.paste(im, (ax + PAD, ay + PAD))
        rel = os.path.join(folder, name + (".png" if pi == 0 else f"_{pi + 1}.png"))
        atlas.save(os.path.join(SP, rel), optimize=True)
        idx = len(new_files)
        new_files.append(rel)
        new_mods.append(s["module"])
        for fi, ax, ay in page:
            where[fi] = (idx, ax + PAD, ay + PAD)
    for fr in s["frames"]:
        for p in fr:
            idx, ax, ay = where[p["file"]]
            p["file"], p["sx"], p["sy"] = idx, ax, ay

# Old frame files go.
for fi, rel in enumerate(files):
    p = os.path.join(SP, rel)
    if os.path.exists(p) and rel not in new_files:
        os.remove(p)
for dp, dn, fn in os.walk(SP, topdown=False):
    if not os.listdir(dp):
        os.rmdir(dp)

m["files"], m["file_modules"] = new_files, new_mods
json.dump(m, open(man_path, "w"), separators=(",", ":"))
print("sprites", len(sprites), "atlas files", len(new_files), "old frame files", len(files))
