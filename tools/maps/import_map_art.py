#!/usr/bin/env python3
"""Put a newly generated map image into the game, keeping the original layout.

Usage: import_map_art.py <room> <art_dir> [--apply] [--colors 256] [--preview out.jpg]

<art_dir> holds harita.png, or harita_parca1.png, harita_parca2.png ... (same split
as the Disaster_Gorsel.zip reference). Each part is scaled to its place on the map,
overlaps are blended, and the result is cut with the original tiles' alpha, so
anything the image model painted into empty (magenta) space is dropped and the
collision still matches what you see. Inside solid ground, pixels that are still
magenta-ish fall back to the original art.

Without --apply it only writes the preview. With --apply it writes one PNG per tile
layer frame under assets/sprites/Maps/<map>/art/ and points the manifest at them.
"""
import json, os, sys, math, argparse
from PIL import Image

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
A = os.path.join(ROOT, "assets")
OV = 64


def split_ranges(W, H):
    # Same rule as the reference zip: aspect <= 2.85 and width <= 4700.
    parts = 1
    while (W / parts) / H > 2.85 or W / parts > 4700:
        parts += 1
    if W > 4700 and H > 2400 and parts == 1:
        parts = 2
    if parts == 1:
        return [(0, W)]
    step = W / parts
    return [(max(0, int(round(p * step)) - OV), min(W, int(round((p + 1) * step)) + OV)) for p in range(parts)]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("room")
    ap.add_argument("art_dir")
    ap.add_argument("--apply", action="store_true")
    ap.add_argument("--colors", type=int, default=0, help="quantize the new art to N colours (smaller APK)")
    ap.add_argument("--preview")
    a = ap.parse_args()
    room = a.room if a.room.startswith("room_") else "room_" + a.room
    M = json.load(open(f"{A}/sprites/sprite_manifest.json"))
    S = M["sprites"]
    files = M["files"]
    cache = {}

    def atlas(i):
        if i not in cache:
            cache[i] = Image.open(f"{A}/sprites/" + files[i]).convert("RGBA")
        return cache[i]

    def frame(name, i):
        s = S[name]
        im = Image.new("RGBA", (s["width"], s["height"]))
        for p in s["frames"][i]:
            im.alpha_composite(atlas(p["file"]).crop((p["sx"], p["sy"], p["sx"] + p["w"], p["sy"] + p["h"])), (p["dx"], p["dy"]))
        return im

    r = json.load(open(f"{A}/world/rooms/{room}.json"))
    W, H = r["width"], r["height"]
    layers = sorted(r.get("tile_layers", []), key=lambda t: -t["depth"])  # back to front
    canv = []
    for tl in layers:
        s = S[tl["sprite"]]
        c = Image.new("RGBA", (W, H))
        for i in range(len(s["frames"])):
            c.alpha_composite(frame(tl["sprite"], i), (i * s["width"], max(0, int(tl["y_offset"]))))
        canv.append(c)
    orig = Image.new("RGBA", (W, H))
    for c in canv:
        orig.alpha_composite(c)

    # Assemble the generated parts at native size.
    rng = split_ranges(W, H)
    names = ["harita.png"] if len(rng) == 1 else [f"harita_parca{i+1}.png" for i in range(len(rng))]
    acc = Image.new("RGBA", (W, H))
    for (x0, x1), n in zip(rng, names):
        p = os.path.join(a.art_dir, n)
        if not os.path.exists(p):
            alt = [f for f in os.listdir(a.art_dir) if f.lower().startswith(n[:-4])]
            if not alt:
                sys.exit(f"missing {p}")
            p = os.path.join(a.art_dir, alt[0])
        im = Image.open(p).convert("RGBA").resize((x1 - x0, H), Image.LANCZOS)
        if x0 > 0:
            # Fade in over the overlap so the seam blends.
            mask = Image.new("L", im.size, 255)
            ov = min(2 * OV, im.width)
            for x in range(ov):
                mask.paste(int(255 * x / ov), (x, 0, x + 1, H))
            im.putalpha(mask)
        acc.alpha_composite(im, (x0, 0))
    new = acc.convert("RGB")

    # Magenta-ish pixels inside solid ground fall back to the original.
    np_ok = True
    try:
        import numpy as np
    except ImportError:
        np_ok = False
    if np_ok:
        n_arr = np.array(new).astype(np.int16)
        o_arr = np.array(orig)
        alpha = o_arr[..., 3]
        mag = (n_arr[..., 0] > 170) & (n_arr[..., 2] > 170) & (n_arr[..., 1] < 110)
        fix = mag & (alpha > 0)
        n_arr[fix] = o_arr[..., :3][fix]
        out_rgb = n_arr.astype(np.uint8)
        fixed = int(fix.sum())
        solid = int((alpha > 0).sum())
    else:
        sys.exit("needs numpy")

    # Each layer keeps the pixels where it was the top one, with its own alpha.
    owner = np.full((H, W), -1, dtype=np.int16)
    alphas = []
    for li, c in enumerate(canv):
        al = np.array(c)[..., 3]
        alphas.append(al)
        owner[al > 0] = li
    new_layers = []
    for li, c in enumerate(canv):
        arr = np.zeros((H, W, 4), dtype=np.uint8)
        sel = owner == li
        arr[..., :3][sel] = out_rgb[sel]
        arr[..., 3][sel] = alphas[li][sel]
        new_layers.append(Image.fromarray(arr, "RGBA"))

    comp = Image.new("RGBA", (W, H), (255, 0, 255, 255))
    for c in new_layers:
        comp.alpha_composite(c)
    if a.preview:
        side = Image.new("RGB", (W, H * 2))
        ob = Image.new("RGBA", (W, H), (255, 0, 255, 255))
        ob.alpha_composite(orig)
        side.paste(ob.convert("RGB"), (0, 0))
        side.paste(comp.convert("RGB"), (0, H))
        side.thumbnail((2400, 2400))
        side.save(a.preview, quality=85)
    print(f"{room}: {W}x{H}, {len(rng)} part(s), {len(layers)} tile layer(s); solid px {solid}, magenta fixed {fixed} ({100*fixed/max(1,solid):.2f}%)")

    if a.apply:
        mods = M.get("file_modules")
        for tl, img in zip(layers, new_layers):
            s = S[tl["sprite"]]
            mod = s["module"]
            # Folder of the layer's current atlas.
            folder = os.path.dirname(files[s["frames"][0][0]["file"]])
            os.makedirs(f"{A}/sprites/{folder}/art", exist_ok=True)
            yo = max(0, int(tl["y_offset"]))
            for i in range(len(s["frames"])):
                fr = img.crop((i * s["width"], yo, i * s["width"] + s["width"], yo + s["height"]))
                rel = f"{folder}/art/{tl['sprite']}_{i}.png"
                if a.colors:
                    # Palette PNG with alpha: the game's loader expands it to RGBA.
                    fr = fr.quantize(colors=a.colors, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.FLOYDSTEINBERG)
                fr.save(f"{A}/sprites/{rel}", optimize=True)
                if rel in files:
                    fi = files.index(rel)
                else:
                    files.append(rel)
                    if mods is not None:
                        mods.append(mod)
                    fi = len(files) - 1
                s["frames"][i] = [{"file": fi, "w": s["width"], "h": s["height"], "dx": 0, "dy": 0, "sx": 0, "sy": 0}]
        with open(f"{A}/sprites/sprite_manifest.json", "w") as f:
            json.dump(M, f, separators=(",", ":"))
        print("applied: manifest updated")


if __name__ == "__main__":
    main()
