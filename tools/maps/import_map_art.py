#!/usr/bin/env python3
"""Put a newly generated map image into the game, keeping the original layout.

Usage: import_map_art.py <room> <art_dir> [--apply] [--colors 256] [--preview out.jpg]

<art_dir> holds harita.png, or harita_parca1.png, harita_parca2.png ... (same split
as the Disaster_Gorsel.zip reference, made by export_refs.py). Desert Town can
also have harita_ic(.png/_parcaN) for the inside of the buildings. Each part is scaled to its place on the map,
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
LIGHT = {"spr_am_tiles2", "spr_deserttown_tiles3"}
FACADE_DEPTH = -400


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
    ap.add_argument("--keep-decor", action="store_true", help="keep things the image model painted into empty air (lanterns, chains, ropes) as decoration with no collision")
    ap.add_argument("--crop", help="WxH: use only the top-left WxH of a single-part image (e.g. 2576x932 when Flow returned 16:9)")
    ap.add_argument("--scale", type=float, default=0.5, help="store the art at this size; the game draws it back at full size (the image model's output is about this sharp anyway)")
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
        sc = s.get("scale", 1.0) or 1.0
        if sc != 1.0:
            im = im.resize((round(s["width"] * sc), round(s["height"] * sc)), Image.LANCZOS)
        return im

    r = json.load(open(f"{A}/world/rooms/{room}.json"))
    W, H = r["width"], r["height"]
    # Same layers as export_refs.py: light/shadow overlays and hidden layers stay as they are.
    layers = sorted([t for t in r.get("tile_layers", []) if t.get("visible", True) and t.get("alpha", 1.0) > 0 and t["sprite"] not in LIGHT], key=lambda t: -t["depth"])
    canv = []
    for tl in layers:
        s = S[tl["sprite"]]
        c = Image.new("RGBA", (W, H))
        for i in range(len(s["frames"])):
            c.alpha_composite(frame(tl["sprite"], i), (i * round(s["width"] * (s.get("scale", 1.0) or 1.0)), max(0, int(tl["y_offset"]))))
        canv.append(c)
    import numpy as np
    alphas = [np.array(c)[..., 3] for c in canv]
    facade = [tl["depth"] == FACADE_DEPTH for tl in layers]

    def composite(sel):
        o = Image.new("RGBA", (W, H))
        for c, keep in zip(canv, sel):
            if keep:
                o.alpha_composite(c)
        return np.array(o)

    def owners(sel):
        ow = np.full((H, W), -1, dtype=np.int16)
        for li, keep in enumerate(sel):
            if keep:
                ow[alphas[li] > 0] = li
        return ow

    rng = split_ranges(W, H)

    def assemble(prefix):
        names = [f"{prefix}.png"] if len(rng) == 1 else [f"{prefix}_parca{i+1}.png" for i in range(len(rng))]
        acc = Image.new("RGBA", (W, H))
        for (x0, x1), n in zip(rng, names):
            p = os.path.join(a.art_dir, n)
            if not os.path.exists(p):
                alt = [f for f in os.listdir(a.art_dir) if f.lower().rsplit(".", 1)[0] == n[:-4]]
                if not alt:
                    return None
                p = os.path.join(a.art_dir, alt[0])
            im = Image.open(p).convert("RGBA")
            if a.crop:
                cw, ch = (int(v) for v in a.crop.lower().split("x"))
                im = im.crop((0, 0, cw, ch))
            im = im.resize((x1 - x0, H), Image.LANCZOS)
            if x0 > 0:
                mask = Image.new("L", im.size, 255)
                ov = min(2 * OV, im.width)
                for x in range(ov):
                    mask.paste(int(255 * x / ov), (x, 0, x + 1, H))
                im.putalpha(mask)
            acc.alpha_composite(im, (x0, 0))
        return np.array(acc.convert("RGB")).astype(np.int16)

    def clean(art, orig):
        # Magenta-ish pixels inside solid ground fall back to the original.
        mag = (art[..., 0] > 170) & (art[..., 2] > 170) & (art[..., 1] < 110)
        fix = mag & (orig[..., 3] > 0)
        art[fix] = orig[..., :3][fix]
        return art.astype(np.uint8), int(fix.sum()), int((orig[..., 3] > 0).sum())

    outer = assemble("harita")
    if outer is None:
        sys.exit("missing harita.png / harita_parcaN.png in " + a.art_dir)
    all_sel = [True] * len(layers)
    outer, fixed, solid = clean(outer, composite(all_sel))
    own_out = owners(all_sel)
    inner = None
    if any(facade):
        inner = assemble("harita_ic")
        in_sel = [not f for f in facade]
        if inner is not None:
            inner, f2, _ = clean(inner, composite(in_sel))
            fixed += f2
        own_in = owners(in_sel)

    # Each layer starts from its own art (so parts hidden behind another layer stay
    # as they were) and takes the new art where it is the one you see.
    decor = None
    if a.keep_decor:
        # In empty air, anything that isn't magenta is decoration. Soft key on how
        # magenta a pixel is, pull the magenta out of the edges, drop specks.
        from PIL import ImageFilter
        air = np.zeros((H, W), dtype=bool)
        for al in alphas:
            air |= al > 0
        air = ~air
        rgb = outer.astype(np.int16)
        k = np.minimum(rgb[..., 0], rgb[..., 2]) - rgb[..., 1]
        da = np.clip((140 - k) / 100.0, 0.0, 1.0)
        da[~air] = 0
        m = Image.fromarray(((da > 0.5) * 255).astype(np.uint8))
        m = m.filter(ImageFilter.MinFilter(3)).filter(ImageFilter.MaxFilter(5))
        da *= np.array(m) > 0
        g = rgb[..., 1]
        clean_rgb = rgb.copy()
        clean_rgb[..., 0] = np.minimum(rgb[..., 0], g + 60)
        clean_rgb[..., 2] = np.minimum(rgb[..., 2], g + 60)
        decor = (clean_rgb.astype(np.uint8), (da * 255).astype(np.uint8))
        print(f"decoration kept over empty air: {int((da > 0.5).sum())} px ({100 * (da > 0.5).sum() / max(1, air.sum()):.2f}% of the air)")

    new_layers = []
    for li, c in enumerate(canv):
        arr = np.array(c).copy()
        sel = own_out == li
        arr[..., :3][sel] = outer[sel]
        if inner is not None and not facade[li]:
            s2 = own_in == li
            arr[..., :3][s2] = inner[s2]
        if decor is not None and li == 0:
            # Decoration goes on the back tile layer, behind the characters.
            dsel = decor[1] > 0
            arr[..., :3][dsel] = decor[0][dsel]
            arr[..., 3][dsel] = decor[1][dsel]
        new_layers.append(Image.fromarray(arr, "RGBA"))

    if a.preview:
        def show(imgs):
            o = Image.new("RGBA", (W, H), (255, 0, 255, 255))
            for c in imgs:
                o.alpha_composite(c)
            return o.convert("RGB")
        side = Image.new("RGB", (W, H * 2))
        side.paste(show(canv), (0, 0))
        side.paste(show(new_layers), (0, H))
        side.thumbnail((2400, 2400))
        side.save(a.preview, quality=85)
    print(f"{room}: {W}x{H}, {len(rng)} part(s), {len(layers)} tile layer(s){' + inside view' if inner is not None else ''}; solid px {solid}, magenta fixed {fixed} ({100*fixed/max(1,solid):.2f}%)")

    if a.apply:
        mods = M.get("file_modules")
        for tl, img in zip(layers, new_layers):
            s = S[tl["sprite"]]
            mod = s["module"]
            # Folder of the layer's current atlas.
            folder = os.path.dirname(files[s["frames"][0][0]["file"]])
            os.makedirs(f"{A}/sprites/{folder}/art", exist_ok=True)
            yo = max(0, int(tl["y_offset"]))
            # Native frame size: an earlier import may already have scaled the sprite.
            old_sc = s.get("scale", 1.0) or 1.0
            W0, H0 = round(s["width"] * old_sc), round(s["height"] * old_sc)
            sw, sh = max(1, round(W0 * a.scale)), max(1, round(H0 * a.scale))
            for i in range(len(s["frames"])):
                fr = img.crop((i * W0, yo, i * W0 + W0, yo + H0))
                if a.scale != 1.0:
                    fr = fr.resize((sw, sh), Image.LANCZOS)
                rel = f"{folder}/art/{tl['sprite']}_{i}.png"
                # Keep only the 256x256 pieces that have something in them, packed in a
                # column, so empty air costs no memory on the phone.
                T = 256
                pieces = []
                for ty in range(0, fr.height, T):
                    for tx in range(0, fr.width, T):
                        c = fr.crop((tx, ty, min(tx + T, fr.width), min(ty + T, fr.height)))
                        if c.getchannel("A").getbbox():
                            pieces.append((tx, ty, c))
                cols = 8
                rows = max(1, (len(pieces) + cols - 1) // cols)
                at = Image.new("RGBA", (cols * T, rows * T))
                entry = []
                for k, (tx, ty, c) in enumerate(pieces):
                    ax, ay = (k % cols) * T, (k // cols) * T
                    at.paste(c, (ax, ay))
                    entry.append({"w": c.width, "h": c.height, "dx": tx, "dy": ty, "sx": ax, "sy": ay})
                if a.colors:
                    # Palette PNG with alpha: the game's loader expands it to RGBA.
                    at = at.quantize(colors=a.colors, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.FLOYDSTEINBERG)
                at.save(f"{A}/sprites/{rel}", optimize=True)
                if rel in files:
                    fi = files.index(rel)
                else:
                    files.append(rel)
                    if mods is not None:
                        mods.append(mod)
                    fi = len(files) - 1
                for e in entry:
                    e["file"] = fi
                s["frames"][i] = entry
            s["width"], s["height"] = sw, sh
            s["scale"] = W0 / sw
            s["bbox"] = [0, 0, sw - 1, sh - 1]
        with open(f"{A}/sprites/sprite_manifest.json", "w") as f:
            json.dump(M, f, separators=(",", ":"))
        print("applied: manifest updated")


if __name__ == "__main__":
    main()
