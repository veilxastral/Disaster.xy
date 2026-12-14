#!/usr/bin/env python3
"""Builds review sheets from the game's assets and from ui_capture output.

Usage: build_sheets.py <assets_dir> <capture_out_dir>

Writes into <capture_out_dir>/review/:
  sprites/<group>_pN.png  every animation of every sprite folder, frame by frame
  seq/<name>.gif + .png   animated GIF and contact sheet of every capture sequence
  maps_preview/<room>.png downscaled whole-map overview
  screens_<lang>.png      overview grid of every menu screen
"""
import os, sys, glob
from PIL import Image, ImageDraw, ImageFont

assets, out = sys.argv[1], sys.argv[2]
rev = os.path.join(out, "review")
BG = (40, 40, 46, 255)


def font(sz):
    p = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
    return ImageFont.truetype(p, sz) if os.path.exists(p) else ImageFont.load_default()


F, FS = font(16), font(12)


def frames_in(d):
    return sorted(f for f in glob.glob(os.path.join(d, "*.png")))


def anim_dirs(root):
    res = []
    for dp, dn, fn in os.walk(root):
        dn.sort()
        if any(x.endswith(".png") for x in fn):
            res.append(dp)
    return res


def sprite_sheets():
    sp = os.path.join(assets, "sprites")
    groups = []
    for top in sorted(os.listdir(sp)):
        p = os.path.join(sp, top)
        if not os.path.isdir(p):
            continue
        subs = [os.path.join(p, s) for s in sorted(os.listdir(p)) if os.path.isdir(os.path.join(p, s))]
        # character / map folders become their own group
        if subs and all(anim_dirs(s) and not frames_in(s) for s in subs) and top in ("Exes", "Survivors", "Maps", "User_Interface"):
            groups += [(f"{top}_{os.path.basename(s)}", s) for s in subs]
        else:
            groups.append((top, p))
    os.makedirs(os.path.join(rev, "sprites"), exist_ok=True)
    total = 0
    for gname, gdir in groups:
        rows = []
        for ad in anim_dirs(gdir):
            fr = frames_in(ad)
            ims = []
            for f in fr:
                try:
                    ims.append(Image.open(f).convert("RGBA"))
                except Exception:
                    ims.append(Image.new("RGBA", (16, 16), (255, 0, 255, 255)))
            total += len(ims)
            mh = max(i.height for i in ims)
            mw = max(i.width for i in ims)
            sc = max(1, min(3, 72 // max(mh, 1))) if mh < 72 else 1
            if mh > 160:  # big UI art: shrink
                sc = 160 / mh
            ims = [i.resize((max(1, round(i.width * sc)), max(1, round(i.height * sc))), Image.NEAREST) for i in ims]
            label = os.path.relpath(ad, gdir) if ad != gdir else os.path.basename(ad)
            rows.append((f"{label}  ({len(fr)} kare, {mw}x{mh})", ims))
        # paginate
        maxw, pages, cur, curh = 2400, [], [], 0
        laid = []
        for label, ims in rows:
            lines, x, line = [], 0, []
            for im in ims:
                if x + im.width + 6 > maxw and line:
                    lines.append(line); line, x = [], 0
                line.append(im); x += im.width + 6
            if line:
                lines.append(line)
            h = 24 + sum(max(i.height for i in l) + 6 for l in lines) + 10
            laid.append((label, lines, h))
        for item in laid:
            if curh + item[2] > 3200 and cur:
                pages.append(cur); cur, curh = [], 0
            cur.append(item); curh += item[2]
        if cur:
            pages.append(cur)
        for pi, page in enumerate(pages):
            H = sum(i[2] for i in page) + 10
            can = Image.new("RGBA", (maxw + 20, H), BG)
            d = ImageDraw.Draw(can)
            y = 6
            for label, lines, h in page:
                d.text((10, y), label, font=F, fill=(240, 220, 120))
                yy = y + 24
                for l in lines:
                    x = 10
                    lh = max(i.height for i in l)
                    for im in l:
                        d.rectangle([x - 1, yy - 1, x + im.width, yy + lh], outline=(70, 70, 80))
                        can.alpha_composite(im, (x, yy + lh - im.height))
                        x += im.width + 6
                    yy += lh + 6
                y += h
            can.convert("RGB").save(os.path.join(rev, "sprites", f"{gname}_p{pi + 1}.png"), optimize=True)
    print("sprite frames on sheets:", total, "groups:", len(groups))


def sequences():
    sd = os.path.join(out, "seq")
    if not os.path.isdir(sd):
        return
    od = os.path.join(rev, "seq")
    os.makedirs(od, exist_ok=True)
    for name in sorted(os.listdir(sd)):
        fr = frames_in(os.path.join(sd, name))
        if not fr:
            continue
        ims = [Image.open(f).convert("RGB") for f in fr]
        w, h = ims[0].size
        small = [i.resize((480, round(480 * i.height / i.width)), Image.NEAREST) if i.width > 480 else i for i in ims]
        small[0].save(os.path.join(od, f"{name}.gif"), save_all=True, append_images=small[1:], duration=50, loop=0)
        # contact sheet: up to 24 evenly spaced frames, 6 per row, 240 px wide each
        step = max(1, len(small) // 24)
        pick = small[::step][:24]
        tw = 240
        th = round(tw * small[0].height / small[0].width)
        cols = 6
        rows = (len(pick) + cols - 1) // cols
        can = Image.new("RGB", (cols * (tw + 4) + 4, rows * (th + 18) + 4), BG[:3])
        d = ImageDraw.Draw(can)
        for k, im in enumerate(pick):
            x, y = 4 + (k % cols) * (tw + 4), 4 + (k // cols) * (th + 18)
            can.paste(im.resize((tw, th), Image.BILINEAR), (x, y + 14))
            d.text((x, y), os.path.basename(fr[k * step])[:-4], font=FS, fill=(220, 220, 220))
        can.save(os.path.join(od, f"{name}.png"), optimize=True)
    print("sequences:", len(os.listdir(sd)))


def maps():
    md = os.path.join(out, "maps_full")
    if not os.path.isdir(md):
        return
    od = os.path.join(rev, "maps_preview")
    os.makedirs(od, exist_ok=True)
    Image.MAX_IMAGE_PIXELS = None
    for f in frames_in(md):
        im = Image.open(f).convert("RGB")
        s = min(1.0, 3000 / im.width, 3000 / im.height)
        if s < 1:
            im = im.resize((round(im.width * s), round(im.height * s)), Image.BILINEAR)
        im.save(os.path.join(od, os.path.basename(f)), optimize=True)


def screens():
    for d in sorted(glob.glob(os.path.join(out, "menus_*"))) + [os.path.join(out, "ingame"), os.path.join(out, "languages")]:
        fr = frames_in(d)
        if not fr:
            continue
        tw, cols = 360, 5
        ims = [Image.open(f).convert("RGB") for f in fr]
        th = round(tw * ims[0].height / ims[0].width)
        per = cols * 6
        for p in range(0, len(ims), per):
            chunk = list(zip(fr[p:p + per], ims[p:p + per]))
            rows = (len(chunk) + cols - 1) // cols
            can = Image.new("RGB", (cols * (tw + 6) + 6, rows * (th + 22) + 6), BG[:3])
            dr = ImageDraw.Draw(can)
            for k, (f, im) in enumerate(chunk):
                x, y = 6 + (k % cols) * (tw + 6), 6 + (k // cols) * (th + 22)
                dr.text((x, y), os.path.basename(f)[:-4], font=FS, fill=(230, 230, 230))
                can.paste(im.resize((tw, round(tw * im.height / im.width)), Image.BILINEAR), (x, y + 18))
            can.save(os.path.join(rev, f"screens_{os.path.basename(d)}_{p // per + 1}.png"), optimize=True)


os.makedirs(rev, exist_ok=True)
for step in (sprite_sheets, sequences, maps, screens):
    try:
        step()
    except Exception as e:  # keep going so one bad step doesn't lose the rest
        print("STEP FAILED", step.__name__, e)
