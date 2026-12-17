#!/usr/bin/env python3
"""
Bakes a crisp high-resolution Unicode/Turkish bitmap font atlas (`fnt_ui_hd.png` + `fnt_ui_hd.json`)
from DejaVuSans-Bold.ttf at 32px with a clean 2px crimson-black outline + 1px drop shadow
for 960x540 HD UI rendering in Disaster.xy.
"""
import json
import os
from PIL import Image, ImageDraw, ImageFont

ROOT = "/home/antigravity/disaster2d-rs"
SRC_DIR = os.path.join(ROOT, "crates/disaster-game/src")
OUT_DIR = os.path.join(ROOT, "assets/sprites/ui")
TTF_PATH = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
FALLBACK_TTF = "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"
SCRATCH_PREVIEW = "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/6a7d7f11-9815-4be2-b2d7-87d63b38e7d6/scratch/hd_font_preview.png"

BASE_PX = 32
STROKE_W = 2
ATLAS_W = 1024


def collect_codepoints():
    cps = set(range(32, 127))          # ASCII printable
    cps.update(range(160, 256))        # Latin-1 Supplement
    cps.update(range(256, 384))        # Latin Extended-A (Turkish, Polish, Czech, etc.)
    cps.update(range(0x0370, 0x03D0))  # Greek
    cps.update(range(0x0400, 0x0460))  # Cyrillic
    cps.update([ord(c) for c in "•✓✦▶◀–—…°×÷€£₺¥₽₩₹"])
    # Harvest EVERY unique character referenced in crates/disaster-game/src/
    for dp, _, fns in os.walk(SRC_DIR):
        for fn in fns:
            if fn.endswith(".rs"):
                txt = open(os.path.join(dp, fn), encoding="utf-8", errors="ignore").read()
                for ch in txt:
                    o = ord(ch)
                    if o >= 32 and not (0xD800 <= o <= 0xDFFF):
                        cps.add(o)
    return sorted(cps)


def main():
    os.makedirs(OUT_DIR, exist_ok=True)
    font_path = TTF_PATH if os.path.exists(TTF_PATH) else FALLBACK_TTF
    font = ImageFont.truetype(font_path, BASE_PX)
    fallback_font = ImageFont.truetype("/usr/share/fonts/truetype/freefont/FreeSansBold.ttf", BASE_PX) if os.path.exists("/usr/share/fonts/truetype/freefont/FreeSansBold.ttf") else font
    ascent, descent = font.getmetrics()
    # Canonical capital 'A' ink bounds for rock-solid vertical centering
    a_bbox = font.getbbox("A")
    cap_top = a_bbox[1]
    cap_bot = a_bbox[3]
    cap_h = max(1, cap_bot - cap_top)
    line_h = ascent + descent

    cps = collect_codepoints()
    rendered = []
    # Measure and render each glyph into an individual tight cell
    probe = Image.new("RGBA", (96, 96), (0, 0, 0, 0))
    pdraw = ImageDraw.Draw(probe)

    for cp in cps:
        ch = chr(cp)
        fnt = font
        try:
            mask = fnt.getmask(ch)
            if ch != " " and mask.getbbox() is None:
                f2 = fallback_font.getmask(ch)
                if f2.getbbox() is not None:
                    fnt = fallback_font
        except Exception:
            pass
        adv = max(1, int(round(fnt.getlength(ch))))
        if ch == " ":
            rendered.append((cp, None, adv, 0, 0))
            continue
        pdraw.rectangle([0, 0, 95, 95], fill=(0, 0, 0, 0))
        origin_x = 16
        origin_y = 18
        # Subtle 1px drop shadow beneath stroke
        pdraw.text((origin_x + 1, origin_y + 2), ch, font=fnt, fill=(8, 2, 4, 215), stroke_width=STROKE_W, stroke_fill=(8, 2, 4, 215))
        # Crisp white fill with 2px dark crimson-obsidian outline
        pdraw.text((origin_x, origin_y), ch, font=fnt, fill=(255, 255, 255, 255), stroke_width=STROKE_W, stroke_fill=(14, 4, 8, 240))
        bb = probe.getbbox()
        if not bb:
            rendered.append((cp, None, adv, 0, 0))
            continue
        crop = probe.crop(bb)
        xoff = bb[0] - origin_x
        yoff = bb[1] - origin_y
        rendered.append((cp, crop, adv, xoff, yoff))

    # Pack into ATLAS_W rows with 2px padding
    pad = 2
    cx, cy, row_h = pad, pad, 0
    glyph_meta = {}
    placements = []
    for cp, crop, adv, xoff, yoff in rendered:
        if crop is None:
            glyph_meta[str(cp)] = {"x": 0, "y": 0, "w": 0, "h": 0, "advance": adv, "xoff": 0, "yoff": 0}
            continue
        gw, gh = crop.size
        if cx + gw + pad > ATLAS_W:
            cx = pad
            cy += row_h + pad
            row_h = 0
        placements.append((cx, cy, crop))
        glyph_meta[str(cp)] = {"x": cx, "y": cy, "w": gw, "h": gh, "advance": adv, "xoff": xoff, "yoff": yoff}
        cx += gw + pad
        if gh > row_h:
            row_h = gh

    atlas_h = cy + row_h + pad
    atlas = Image.new("RGBA", (ATLAS_W, atlas_h), (0, 0, 0, 0))
    for px_x, px_y, crop in placements:
        atlas.paste(crop, (px_x, px_y))

    atlas.save(os.path.join(OUT_DIR, "fnt_ui_hd.png"), optimize=True)
    meta = {
        "texture": "sprites/ui/fnt_ui_hd.png",
        "base_px": BASE_PX,
        "ascent": ascent,
        "descent": descent,
        "cap_top": cap_top,
        "cap_h": cap_h,
        "line_h": line_h,
        "glyphs": glyph_meta,
    }
    with open(os.path.join(OUT_DIR, "fnt_ui_hd.json"), "w") as f:
        json.dump(meta, f)

    # Render test string preview simulating 960x540 downscale (20px & 14px)
    os.makedirs(os.path.dirname(SCRATCH_PREVIEW), exist_ok=True)
    prev = Image.new("RGBA", (960, 180), (24, 6, 10, 255))
    def draw_str(txt, x0, y0, sc):
        pen = float(x0)
        for ch in txt:
            g = glyph_meta.get(str(ord(ch)))
            if not g:
                continue
            if g["w"] > 0:
                gc = atlas.crop((g["x"], g["y"], g["x"] + g["w"], g["y"] + g["h"]))
                nw = max(1, int(round(g["w"] * sc)))
                nh = max(1, int(round(g["h"] * sc)))
                gc = gc.resize((nw, nh), Image.Resampling.BILINEAR)
                prev.alpha_composite(gc, (int(round(pen + g["xoff"] * sc)), int(round(y0 + g["yoff"] * sc))))
            pen += g["advance"] * sc
    draw_str("ŞĞÜÖÇİı — Yüzükler | Açık 100% | ÇEVRİMDIŞI", 24, 24, 1.0)
    draw_str("Oyun Mekanikleri | HASSASİYET %75 | BAŞARIMLAR 3/55 |ODA OLUŞTUR", 24, 80, 0.70)
    draw_str("Haritada rastgele belirirler. 10 yüzük toplamak bir can yeniler!", 24, 125, 0.56)
    prev.save(SCRATCH_PREVIEW)
    print(f"Baked fnt_ui_hd.png ({ATLAS_W}x{atlas_h}, {len(glyph_meta)} glyphs), cap_top={cap_top}, cap_h={cap_h}")


if __name__ == "__main__":
    main()
