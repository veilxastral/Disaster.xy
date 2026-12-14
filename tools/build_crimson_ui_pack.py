#!/usr/bin/env python3
"""
Builds 960x540 (2x HD supersampled from 2720x1530 / 2986x1344 originals)
Crimson Chains pixel-art UI templates, crisp chroma-keyed trophy/gear/info/redring
icons, neutral 3-tab Shop + active orb highlight overlay, blank-header ui_tpl_panel,
and 960x540 zero-hole rigged Lobby animation layers.
"""
import colorsys
import math
import os
from collections import deque
from PIL import Image, ImageDraw, ImageEnhance

SRC = "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/6a7d7f11-9815-4be2-b2d7-87d63b38e7d6/scratch/user_assets/Assets"
LOBBY_SRC = "/home/antigravity/upload/4f0bfdea-90dd-4614-a338-ec2d03635192/1797192592552.gif"
OUT = "/home/antigravity/disaster2d-rs/assets/ui"
SCRATCH = "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/6a7d7f11-9815-4be2-b2d7-87d63b38e7d6/scratch"
os.makedirs(OUT, exist_ok=True)
os.makedirs(SCRATCH, exist_ok=True)

S = 2
W, H = 480 * S, 270 * S  # 960 x 540 HD UI resolution


def load_hd(fname):
    return Image.open(os.path.join(SRC, fname)).convert("RGBA").resize((W, H), Image.Resampling.LANCZOS)


def load_bg_chains():
    im = Image.open(os.path.join(SRC, "1797180834036.jpg")).convert("RGBA")
    target_w = int(im.height * 16 / 9)
    x0 = (im.width - target_w) // 2
    im = im.crop((x0, 0, x0 + target_w, im.height)).resize((W, H), Image.Resampling.LANCZOS)
    im = ImageEnhance.Brightness(im).enhance(0.72)
    return im


BG_CHAINS = load_bg_chains()
BG_CHAINS.save(os.path.join(OUT, "bg_crimson_chains.png"))


def blue_to_crimson_rgb(r, g, b, include_purple=False):
    h, s, v = colorsys.rgb_to_hsv(r / 255.0, g / 255.0, b / 255.0)
    h_deg = h * 360.0
    max_h = 305.0 if include_purple else 264.0
    if 176.0 <= h_deg <= max_h and s >= 0.12:
        if v > 0.52:
            nh, ns, nv = 0.985, min(1.0, s * 1.02), min(1.0, v * 0.96)
        elif v > 0.25:
            nh, ns, nv = 0.978, min(1.0, s * 0.95), v * 0.78
        else:
            nh, ns, nv = 0.970, min(1.0, s * 0.85), v * 0.62
        nr, ng, nb = colorsys.hsv_to_rgb(nh, ns, nv)
        return (int(nr * 255), int(ng * 255), int(nb * 255))
    return (r, g, b)


def recolor_crimson(im, include_purple=False):
    out = im.copy()
    px = out.load()
    for y in range(out.height):
        for x in range(out.width):
            r, g, b, a = px[x, y]
            if a == 0:
                continue
            nr, ng, nb = blue_to_crimson_rgb(r, g, b, include_purple=include_purple)
            px[x, y] = (nr, ng, nb, a)
    return out


def extract_warm_header(im960, box):
    x0, y0, x1, y1 = [v * S for v in box]
    crop = im960.crop((x0, y0, x1, y1)).convert("RGBA")
    cw, ch = crop.size
    px = crop.load()
    warm = [[False] * cw for _ in range(ch)]
    for y in range(ch):
        for x in range(cw):
            r, g, b, _ = px[x, y]
            h, s, v = colorsys.rgb_to_hsv(r / 255.0, g / 255.0, b / 255.0)
            hd = h * 360.0
            if ((hd <= 68.0 or hd >= 330.0) and s >= 0.28 and v >= 0.28) or (r > 215 and g > 195 and b < 170):
                warm[y][x] = True
    keep = [[False] * cw for _ in range(ch)]
    rad = 2 * S
    for y in range(ch):
        for x in range(cw):
            if warm[y][x]:
                for dy in range(-rad, rad + 1):
                    for dx in range(-rad, rad + 1):
                        ny, nx = y + dy, x + dx
                        if 0 <= ny < ch and 0 <= nx < cw:
                            keep[ny][nx] = True
    out = Image.new("RGBA", (cw, ch), (0, 0, 0, 0))
    opx = out.load()
    for y in range(ch):
        for x in range(cw):
            r, g, b, _ = px[x, y]
            if warm[y][x]:
                opx[x, y] = (r, g, b, 255)
            elif keep[y][x]:
                h, s, v = colorsys.rgb_to_hsv(r / 255.0, g / 255.0, b / 255.0)
                if v < 0.35:
                    opx[x, y] = (18, 5, 8, 235)
                elif r > b + 15:
                    opx[x, y] = (r, g, b, 210)
    return out


def extract_back_button():
    im = load_hd("1797178267045.jpg")
    btn = im.crop((18 * S, 13 * S, 55 * S, 50 * S)).convert("RGBA")
    mask = Image.new("L", btn.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, btn.width - 1, btn.height - 1], radius=4 * S, fill=255)
    btn.putalpha(mask)
    return recolor_crimson(btn)


BACK_BTN_FULL = extract_back_button()


def paste_panel_rect(canvas, src_im, box, recolor=True, include_purple=False, radius=4):
    x0, y0, x1, y1 = [v * S for v in box]
    crop = src_im.crop((x0, y0, x1, y1)).convert("RGBA")
    if recolor:
        crop = recolor_crimson(crop, include_purple=include_purple)
    cw, ch = crop.size
    mask = Image.new("L", (cw, ch), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, cw - 1, ch - 1], radius=radius * S, fill=255)
    crop.putalpha(mask)
    canvas.alpha_composite(crop, (x0, y0))


def fill_interior(canvas, box, col=(20, 6, 10, 255)):
    ImageDraw.Draw(canvas).rectangle([v * S for v in box], fill=col)


# 0. CHROMA-KEYED HD TOP-RIGHT LOBBY ICONS (56x56) + REDRING STRIP (512x64)
def chroma_key_green(im):
    im = im.convert("RGBA")
    px = im.load()
    w, h = im.size
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            mx = max(r, b)
            diff = g - mx
            if g > 135 and diff > 60:
                px[x, y] = (0, 0, 0, 0)
            elif g > 95 and diff > 24:
                # De-spill green halo smoothly and fade alpha
                fade = max(0.0, min(1.0, (60 - diff) / 36.0))
                ng = min(g, mx + 8)
                px[x, y] = (r, ng, b, int(a * fade))
    return im


def trim_and_fit(im, size):
    im = chroma_key_green(im)
    # Trim solid nearly-transparent fringe for tight bbox
    alpha = im.split()[3].point(lambda p: 255 if p > 28 else 0)
    bbox = alpha.getbbox()
    if bbox:
        im = im.crop(bbox)
    tw, th = size
    scale = min((tw - 4) / max(1, im.width), (th - 4) / max(1, im.height))
    nw = max(1, int(round(im.width * scale)))
    nh = max(1, int(round(im.height * scale)))
    resized = im.resize((nw, nh), Image.Resampling.LANCZOS)
    canvas = Image.new("RGBA", size, (0, 0, 0, 0))
    canvas.alpha_composite(resized, ((tw - nw) // 2, (th - nh) // 2))
    return canvas


def build_hd_chroma_icons():
    sheet = Image.open(os.path.join(SRC, "1797178216335.jpg")).convert("RGBA")
    sw, sh = sheet.size
    crops = [
        ("icon_trophy.png", (0, 0, int(sw * 0.34), sh)),
        ("icon_gear.png", (int(sw * 0.33), 0, int(sw * 0.67), sh)),
        ("icon_info.png", (int(sw * 0.66), 0, sw, sh)),
    ]
    for fname, box in crops:
        icon = trim_and_fit(sheet.crop(box), (56, 56))
        icon.save(os.path.join(OUT, fname))

    ring_src = Image.open(os.path.join(SRC, "1797178210818.jpg")).convert("RGBA")
    rw, rh = ring_src.size
    cell_w = rw // 8
    strip = Image.new("RGBA", (512, 64), (0, 0, 0, 0))
    for i in range(8):
        cell = trim_and_fit(ring_src.crop((i * cell_w, 0, (i + 1) * cell_w, rh)), (64, 64))
        strip.alpha_composite(cell, (i * 64, 0))
    strip.save(os.path.join(OUT, "redring_strip.png"))


# 1. MODE SELECT ([05]) - 960x540
def build_mode_select():
    im05 = load_hd("1797178246548.jpg")
    canvas = Image.alpha_composite(BG_CHAINS.copy(), Image.new("RGBA", (W, H), (8, 2, 4, 65)))
    canvas.alpha_composite(BACK_BTN_FULL, (18 * S, 13 * S))
    px05 = im05.load()
    cards = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    cpx = cards.load()
    y0, y1 = 65 * S, 232 * S
    span = float(y1 - y0 - 1)
    for y in range(y0, y1):
        t = (y - y0) / span
        l_x0 = int(round((72 - 43 * t) * S))
        l_x1 = int(round((249 - 43 * t) * S))
        r_x0 = int(round((270 - 43 * t) * S))
        r_x1 = int(round((446 - 43 * t) * S))
        for x in range(W):
            if (l_x0 <= x <= l_x1) or (r_x0 <= x <= r_x1):
                r, g, b, _ = px05[x, y]
                # Clip stray dark blue sky corner pixels on top-left/top-right diagonal card edges
                if y <= 74 * S and ((r < 48 and g < 72 and b < 128) or (r < 65 and b > g + 14)):
                    continue
                cpx[x, y] = (r, g, b, 255)
    canvas = Image.alpha_composite(canvas, cards)
    canvas.save(os.path.join(OUT, "ui_tpl_mode.png"))


# 2. CHARACTER SELECT ([04]) - 960x540
def build_chars_template():
    im04 = load_hd("1797178238355.jpg")
    canvas = Image.alpha_composite(BG_CHAINS.copy(), Image.new("RGBA", (W, H), (8, 2, 4, 82)))
    canvas.alpha_composite(BACK_BTN_FULL, (12 * S, 11 * S))

    pill = recolor_crimson(im04.crop((402 * S, 10 * S, 470 * S, 34 * S)), include_purple=True)
    ppx = pill.load()
    for y in range(pill.height):
        for x in range(pill.width):
            r, g, b, _ = ppx[x, y]
            if r < 24 and g < 16 and b < 24 and (x < 4 * S or x > pill.width - 5 * S or y < 3 * S or y > pill.height - 4 * S):
                ppx[x, y] = (0, 0, 0, 0)
    canvas.alpha_composite(pill, (402 * S, 10 * S))

    paste_panel_rect(canvas, im04, (12, 54, 145, 258), recolor=True, include_purple=True, radius=5)

    sel_card = recolor_crimson(im04.crop((168 * S, 89 * S, 224 * S, 190 * S)), include_purple=True)
    sm = Image.new("L", sel_card.size, 0)
    ImageDraw.Draw(sm).rounded_rectangle([0, 0, sel_card.width - 1, sel_card.height - 1], radius=5 * S, fill=255)
    sel_card.putalpha(sm)
    ImageDraw.Draw(sel_card).rectangle([12 * S, 87 * S, 45 * S, 96 * S], fill=(140, 26, 40, 255))
    sel_card.save(os.path.join(OUT, "ui_char_slot_sel.png"))

    unsel_card = recolor_crimson(im04.crop((226 * S, 91 * S, 279 * S, 189 * S)), include_purple=True)
    um = Image.new("L", unsel_card.size, 0)
    ImageDraw.Draw(um).rounded_rectangle([0, 0, unsel_card.width - 1, unsel_card.height - 1], radius=5 * S, fill=255)
    unsel_card.putalpha(um)
    ImageDraw.Draw(unsel_card).rectangle([10 * S, 86 * S, 43 * S, 94 * S], fill=(115, 24, 36, 255))

    for sx in [171, 227, 283, 339, 395]:
        canvas.alpha_composite(unsel_card, (sx * S, 91 * S))

    for (ax0, ay0, ax1, ay1) in [(150, 123, 166, 149), (454, 123, 470, 149)]:
        arr = recolor_crimson(im04.crop((ax0 * S, ay0 * S, ax1 * S, ay1 * S)), include_purple=True)
        apx = arr.load()
        for y in range(arr.height):
            for x in range(arr.width):
                r, g, b, _ = apx[x, y]
                if r < 45 and g < 30 and b < 35:
                    apx[x, y] = (0, 0, 0, 0)
        canvas.alpha_composite(arr, (ax0 * S, ay0 * S))

    paste_panel_rect(canvas, im04, (248, 229, 346, 257), recolor=True, include_purple=True, radius=5)

    play_btn = im04.crop((349 * S, 222 * S, 469 * S, 260 * S)).convert("RGBA")
    ppx = play_btn.load()
    for y in range(play_btn.height):
        for x in range(play_btn.width):
            r, g, b, _ = ppx[x, y]
            h, s, v = colorsys.rgb_to_hsv(r / 255.0, g / 255.0, b / 255.0)
            if (190 <= h * 360 <= 315 and v < 0.55) or (r < 45 and g < 28 and b < 48):
                ppx[x, y] = (0, 0, 0, 0)
    canvas.alpha_composite(play_btn, (349 * S, 222 * S))
    canvas.save(os.path.join(OUT, "ui_tpl_chars.png"))


# 3. SHOP ([48]) - 960x540 + NEUTRAL ALL-3 TABS + ACTIVE TAB HIGHLIGHT OVERLAY (`ui_shop_tab_on.png`)
def build_shop_template():
    im48 = load_hd("1797181173647.jpg")
    im48.alpha_composite(BACK_BTN_FULL.resize((28 * S, 28 * S), Image.Resampling.LANCZOS), (10 * S, 8 * S))

    # Extract active bright crimson highlight plate from Tab 0 (x=495..646, y=86..180 -> 151x94)
    # strictly masked to the orb halo + rounded tab body so zero pale spotlight corners leak!
    tab_on = im48.crop((495, 86, 646, 180)).convert("RGBA")
    tpx = tab_on.load()
    cx_o, cy_o = 75, 36
    ImageDraw.Draw(tab_on).rectangle([18, 68, 132, 88], fill=(138, 14, 24, 255))
    plate_mask = Image.new("L", tab_on.size, 0)
    pmd = ImageDraw.Draw(plate_mask)
    pmd.rounded_rectangle([3, 17, tab_on.width - 5, tab_on.height - 2], radius=14, fill=255)
    pmd.ellipse([cx_o - 36, cy_o - 36, cx_o + 36, cy_o + 36], fill=255)
    mpx = plate_mask.load()
    for y in range(tab_on.height):
        for x in range(tab_on.width):
            if mpx[x, y] == 0:
                tpx[x, y] = (0, 0, 0, 0)
                continue
            d = math.hypot(x - cx_o, y - cy_o)
            if d < 32.0:
                tpx[x, y] = (0, 0, 0, 0)
            elif d <= 36.5:
                glow = max(0.0, 1.0 - abs(d - 34.0) / 2.5)
                tpx[x, y] = (255, int(68 + 80 * glow), int(48 + 42 * glow), int(215 * glow))
            elif y >= 17 and y < 90:
                r, g, b, _ = tpx[x, y]
                tpx[x, y] = (r, g, b, 238)
            else:
                tpx[x, y] = (0, 0, 0, 0)
    tab_on.save(os.path.join(OUT, "ui_shop_tab_on.png"))

    # Erase "AURA" and "ICON" baked text in Tab 1 & Tab 2 first using sampled neutral backing strip
    d = ImageDraw.Draw(im48)
    for tx0 in [674, 824]:
        d.rectangle([tx0, 154, tx0 + 96, 174], fill=(54, 6, 10, 255))
    # Clone Tab 1's clean neutral tab plate (y=102..180) with rounded top mask so sky/chains stay untouched
    neutral_plate_clean = im48.crop((648, 102, 796, 180)).convert("RGBA")
    np_mask = Image.new("L", neutral_plate_clean.size, 0)
    md = ImageDraw.Draw(np_mask)
    md.rounded_rectangle([0, 0, neutral_plate_clean.width - 1, neutral_plate_clean.height - 1], radius=14, fill=255)
    md.rectangle([0, 20, neutral_plate_clean.width - 1, neutral_plate_clean.height - 1], fill=255)
    neutral_plate_clean.putalpha(np_mask)
    im48.alpha_composite(neutral_plate_clean, (497, 102))

    # Draw crisp neutral dark-crimson Orb 0 + glowing white-cream Paw centered at (570, 122), matching Orbs 1 & 2!
    d = ImageDraw.Draw(im48)
    cx0, cy0 = 570, 122
    d.ellipse([cx0 - 33, cy0 - 33, cx0 + 33, cy0 + 33], fill=(42, 6, 10, 255), outline=(170, 32, 40, 255), width=2)
    d.ellipse([cx0 - 29, cy0 - 29, cx0 + 29, cy0 + 29], fill=(86, 12, 18, 255), outline=(215, 58, 66, 255), width=2)
    d.arc([cx0 - 26, cy0 - 26, cx0 + 26, cy0 + 26], start=210, end=330, fill=(255, 195, 195, 220), width=3)
    d.ellipse([cx0 - 11, cy0 - 1, cx0 + 11, cy0 + 16], fill=(255, 230, 206, 255))
    for (px_p, py_p) in [(cx0 - 16, cy0 - 7), (cx0 - 6, cy0 - 15), (cx0 + 6, cy0 - 15), (cx0 + 16, cy0 - 7)]:
        d.ellipse([px_p - 5, py_p - 6, px_p + 5, py_p + 6], fill=(255, 230, 206, 255))

    im48.save(os.path.join(OUT, "ui_tpl_shop.png"))


# 4. ACHIEVEMENTS ([06]) - 960x540
def build_achievements_template():
    im06 = load_hd("1797178251021.jpg")
    canvas = Image.alpha_composite(BG_CHAINS.copy(), Image.new("RGBA", (W, H), (8, 2, 4, 80)))
    canvas.alpha_composite(BACK_BTN_FULL, (18 * S, 13 * S))
    canvas.alpha_composite(extract_warm_header(im06, (142, 8, 338, 54)), (142 * S, 8 * S))
    paste_panel_rect(canvas, im06, (347, 14, 463, 49), recolor=True, radius=4)
    fill_interior(canvas, [354, 18, 456, 44], (22, 7, 11, 255))
    paste_panel_rect(canvas, im06, (18, 62, 300, 257), recolor=True, radius=5)

    sel_slot = recolor_crimson(im06.crop((30 * S, 73 * S, 78 * S, 113 * S)))
    sm = Image.new("L", sel_slot.size, 0)
    ImageDraw.Draw(sm).rounded_rectangle([0, 0, sel_slot.width - 1, sel_slot.height - 1], radius=4 * S, fill=255)
    sel_slot.putalpha(sm)
    sel_slot.save(os.path.join(OUT, "ui_ach_slot_sel.png"))

    unsel_full = canvas.crop((82 * S, 72 * S, 132 * S, 114 * S))
    canvas.paste(unsel_full, (29 * S, 72 * S))

    fill_interior(canvas, [134, 236, 190, 250], (20, 6, 10, 255))
    paste_panel_rect(canvas, im06, (319, 62, 462, 257), recolor=True, radius=5)
    canvas.save(os.path.join(OUT, "ui_tpl_achievements.png"))


# 5. OPTIONS ([07]-[12]) + LANGUAGE MODAL ([11]) + ICONS - 960x540
def extract_icon(im960, box):
    x0, y0, x1, y1 = [v * S for v in box]
    crop = im960.crop((x0, y0, x1, y1)).convert("RGBA")
    px = crop.load()
    br, bg, bb, _ = px[0, 0]
    for y in range(crop.height):
        for x in range(crop.width):
            r, g, b, _ = px[x, y]
            if abs(r - br) + abs(g - bg) + abs(b - bb) < 36:
                px[x, y] = (0, 0, 0, 0)
            else:
                h, s, v = colorsys.rgb_to_hsv(r / 255.0, g / 255.0, b / 255.0)
                if 195 <= h * 360 <= 255 and v < 0.36 and s > 0.30:
                    px[x, y] = (0, 0, 0, 0)
    return crop


def build_clean_sidebar_left(im_neutral_row2, im_neutral_row0):
    sb = recolor_crimson(im_neutral_row0.crop((48 * S, 62 * S, 148 * S, 240 * S)))
    clean_tab = sb.crop((8 * S, 90 * S, 98 * S, 129 * S))
    for ly in [10, 50, 90, 130]:
        sb.paste(clean_tab, (8 * S, ly * S))
        ImageDraw.Draw(sb).rectangle([15 * S, (ly + 6) * S, 95 * S, (ly + 33) * S], fill=(42, 12, 18, 255))
    mask = Image.new("L", sb.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, sb.width - 1, sb.height - 1], radius=4 * S, fill=255)
    sb.putalpha(mask)
    return sb


def build_options_templates():
    im07 = load_hd("1797178267045.jpg")
    im08 = load_hd("1797178273362.jpg")
    im10 = load_hd("1797178286807.jpg")
    im11 = load_hd("1797178295481.jpg")
    im12 = load_hd("1797178303823.jpg")

    canvas = Image.alpha_composite(BG_CHAINS.copy(), Image.new("RGBA", (W, H), (8, 2, 4, 80)))
    canvas.alpha_composite(BACK_BTN_FULL, (18 * S, 13 * S))
    canvas.alpha_composite(extract_warm_header(im07, (150, 8, 330, 54)), (150 * S, 8 * S))

    sb = build_clean_sidebar_left(im07, im08)
    canvas.alpha_composite(sb, (48 * S, 62 * S))

    paste_panel_rect(canvas, im07, (145, 62, 434, 257), recolor=True, radius=5)
    fill_interior(canvas, [156, 70, 422, 219], (20, 6, 10, 255))
    fill_interior(canvas, [269, 226, 327, 239], (208, 18, 36, 255))
    fill_interior(canvas, [350, 226, 408, 239], (242, 178, 12, 255))
    canvas.save(os.path.join(OUT, "ui_tpl_options.png"))

    tab_on = recolor_crimson(im07.crop((57 * S, 73 * S, 147 * S, 111 * S)))
    ImageDraw.Draw(tab_on).rectangle([6 * S, 6 * S, 85 * S, 31 * S], fill=(158, 92, 12, 255))
    tab_on.save(os.path.join(OUT, "ui_opt_tab_on.png"))

    extract_icon(im08, (64, 80, 91, 105)).save(os.path.join(OUT, "ico_tab_audio_off.png"))
    extract_icon(im07, (64, 80, 91, 105)).save(os.path.join(OUT, "ico_tab_audio_on.png"))
    extract_icon(im07, (64, 120, 91, 145)).save(os.path.join(OUT, "ico_tab_video_off.png"))
    extract_icon(im08, (64, 120, 91, 145)).save(os.path.join(OUT, "ico_tab_video_on.png"))
    extract_icon(im07, (64, 160, 91, 185)).save(os.path.join(OUT, "ico_tab_ctrl_off.png"))
    extract_icon(im10, (64, 160, 91, 185)).save(os.path.join(OUT, "ico_tab_ctrl_on.png"))
    extract_icon(im07, (64, 200, 91, 225)).save(os.path.join(OUT, "ico_tab_sys_off.png"))
    extract_icon(im12, (64, 200, 91, 225)).save(os.path.join(OUT, "ico_tab_sys_on.png"))

    extract_icon(im07, (165, 81, 185, 99)).save(os.path.join(OUT, "ico_row_music.png"))
    extract_icon(im07, (165, 109, 185, 127)).save(os.path.join(OUT, "ico_row_sfx.png"))
    # Removed ico_row_mode generation (Chase Music toggle eliminated!)
    extract_icon(im07, (165, 194, 185, 212)).save(os.path.join(OUT, "ico_row_chat.png"))
    extract_icon(im08, (165, 81, 185, 99)).save(os.path.join(OUT, "ico_row_quality.png"))
    extract_icon(im08, (165, 110, 185, 128)).save(os.path.join(OUT, "ico_row_fps.png"))
    extract_icon(im08, (165, 138, 185, 156)).save(os.path.join(OUT, "ico_row_bright.png"))
    extract_icon(im08, (165, 166, 185, 184)).save(os.path.join(OUT, "ico_row_shake.png"))
    extract_icon(im10, (165, 114, 185, 132)).save(os.path.join(OUT, "ico_row_ctrltype.png"))
    extract_icon(im10, (165, 141, 185, 159)).save(os.path.join(OUT, "ico_row_sens.png"))
    extract_icon(im10, (165, 169, 185, 187)).save(os.path.join(OUT, "ico_row_edit.png"))
    extract_icon(im12, (165, 81, 185, 99)).save(os.path.join(OUT, "ico_row_globe.png"))
    extract_icon(im12, (165, 110, 185, 128)).save(os.path.join(OUT, "ico_row_fps_badge.png"))
    extract_icon(im12, (165, 138, 185, 156)).save(os.path.join(OUT, "ico_row_save.png"))
    extract_icon(im12, (165, 166, 185, 184)).save(os.path.join(OUT, "ico_row_trash.png"))

    modal = recolor_crimson(im11.crop((140 * S, 53 * S, 340 * S, 230 * S)))
    mm = Image.new("L", modal.size, 0)
    ImageDraw.Draw(mm).rounded_rectangle([0, 0, modal.width - 1, modal.height - 1], radius=4 * S, fill=255)
    modal.putalpha(mm)
    md = ImageDraw.Draw(modal)
    md.rectangle([16 * S, 36 * S, 184 * S, 52 * S], fill=(20, 6, 10, 255))
    md.rectangle([10 * S, 56 * S, 188 * S, 168 * S], fill=(22, 7, 11, 255))
    modal.save(os.path.join(OUT, "ui_tpl_lang_modal.png"))


# 6. CONTROLS EDITOR ([13]) - 960x540
def build_controls_editor_template():
    im13 = load_hd("1797178307552.jpg")
    canvas = Image.alpha_composite(BG_CHAINS.copy(), Image.new("RGBA", (W, H), (10, 3, 6, 105)))
    grid = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    gd = ImageDraw.Draw(grid)
    for gx in range(0, W, 24 * S):
        gd.line([(gx, 0), (gx, H)], fill=(210, 48, 64, 34), width=1)
    for gy in range(0, H, 24 * S):
        gd.line([(0, gy), (W, gy)], fill=(210, 48, 64, 34), width=1)
    gd.line([(W // 2, 0), (W // 2, H)], fill=(245, 72, 88, 72), width=2)
    gd.line([(0, H // 2), (W, H // 2)], fill=(245, 72, 88, 72), width=2)
    canvas = Image.alpha_composite(canvas, grid)

    canvas.alpha_composite(BACK_BTN_FULL, (18 * S, 13 * S))
    paste_panel_rect(canvas, im13, (142, 12, 337, 50), recolor=True, radius=5)
    fill_interior(canvas, [148, 16, 331, 45], (22, 7, 11, 255))
    paste_panel_rect(canvas, im13, (342, 19, 401, 44), recolor=True, radius=4)
    fill_interior(canvas, [348, 24, 395, 38], (212, 18, 36, 255))
    paste_panel_rect(canvas, im13, (405, 19, 464, 44), recolor=True, radius=4)
    fill_interior(canvas, [411, 24, 458, 38], (244, 182, 14, 255))
    canvas.save(os.path.join(OUT, "ui_tpl_ctrl_edit.png"))


# 7. BILGI / ABOUT HUB ([14]-[38]) - 960x540
def build_about_template():
    im14 = load_hd("1797178323252.jpg")
    im16 = load_hd("1797178340119.jpg")
    im37 = load_hd("1797178438662.jpg")
    im38 = load_hd("1797178442949.jpg")

    canvas = Image.alpha_composite(BG_CHAINS.copy(), Image.new("RGBA", (W, H), (8, 2, 4, 80)))
    canvas.alpha_composite(BACK_BTN_FULL, (18 * S, 13 * S))
    canvas.alpha_composite(extract_warm_header(im14, (156, 8, 326, 56)), (156 * S, 8 * S))

    sb = build_clean_sidebar_left(im14, im16)
    canvas.alpha_composite(sb, (48 * S, 62 * S))

    paste_panel_rect(canvas, im14, (145, 62, 434, 257), recolor=True, radius=5)
    fill_interior(canvas, [156, 70, 422, 247], (20, 6, 10, 255))
    canvas.save(os.path.join(OUT, "ui_tpl_about.png"))

    extract_icon(im16, (64, 79, 91, 105)).save(os.path.join(OUT, "ico_about_info_off.png"))
    extract_icon(im14, (64, 79, 91, 105)).save(os.path.join(OUT, "ico_about_info_on.png"))
    extract_icon(im14, (64, 118, 91, 145)).save(os.path.join(OUT, "ico_about_howto_off.png"))
    extract_icon(im16, (64, 118, 91, 145)).save(os.path.join(OUT, "ico_about_howto_on.png"))
    extract_icon(im14, (64, 158, 91, 185)).save(os.path.join(OUT, "ico_about_credits_off.png"))
    extract_icon(im37, (64, 158, 91, 185)).save(os.path.join(OUT, "ico_about_credits_on.png"))
    extract_icon(im14, (64, 198, 91, 225)).save(os.path.join(OUT, "ico_about_notes_off.png"))
    extract_icon(im38, (64, 198, 91, 225)).save(os.path.join(OUT, "ico_about_notes_on.png"))

    elogo = im14.crop((262 * S, 85 * S, 315 * S, 138 * S)).convert("RGBA")
    em = Image.new("L", elogo.size, 0)
    ImageDraw.Draw(em).rounded_rectangle([S, S, elogo.width - S - 1, elogo.height - S - 1], radius=6 * S, fill=255)
    elogo.putalpha(em)
    elogo.save(os.path.join(OUT, "ui_eaquel_logo.png"))

    extract_icon(im14, (164, 161, 180, 175)).save(os.path.join(OUT, "ico_row_crown.png"))
    extract_icon(im14, (164, 200, 180, 214)).save(os.path.join(OUT, "ico_row_heart.png"))


# 8. BLANK-HEADER GENERIC PANEL (`ui_tpl_panel.png`) + ONLINE JOIN ([39]) + LOBBY ([40]) - 960x540
def build_panel_and_online_templates():
    im13 = load_hd("1797178307552.jpg")
    im39 = load_hd("1797178486268.jpg")
    im40 = load_hd("1797178490120.jpg")

    # Generic clean 960x540 Crimson Chains framed panel (`ui_tpl_panel.png`):
    # Back button at (36, 26), blank framed title banner at (260, 24..700, 96), main panel (94, 124..866, 514)
    cp = Image.alpha_composite(BG_CHAINS.copy(), Image.new("RGBA", (W, H), (8, 2, 4, 82)))
    cp.alpha_composite(BACK_BTN_FULL, (18 * S, 13 * S))
    paste_panel_rect(cp, im13, (142, 12, 337, 50), recolor=True, radius=5)
    fill_interior(cp, [148, 16, 331, 45], (22, 7, 11, 255))
    paste_panel_rect(cp, im39, (47, 62, 433, 257), recolor=True, radius=5)
    fill_interior(cp, [58, 72, 422, 246], (20, 6, 10, 255))
    cp.save(os.path.join(OUT, "ui_tpl_panel.png"))

    # Online Join password popup ([39])
    c39 = Image.alpha_composite(BG_CHAINS.copy(), Image.new("RGBA", (W, H), (8, 2, 4, 82)))
    c39.alpha_composite(BACK_BTN_FULL, (18 * S, 13 * S))
    c39.alpha_composite(extract_warm_header(im39, (124, 10, 358, 56)), (124 * S, 10 * S))
    paste_panel_rect(c39, im39, (373, 20, 463, 44), recolor=True, radius=4)
    fill_interior(c39, [388, 24, 458, 40], (22, 7, 11, 255))
    paste_panel_rect(c39, im39, (47, 62, 433, 257), recolor=True, radius=5)
    fill_interior(c39, [58, 72, 422, 246], (20, 6, 10, 255))
    c39.save(os.path.join(OUT, "ui_tpl_online_join.png"))

    # Online Lobby ([40]) — blank title banner area at top so HD title never collides
    c40 = Image.alpha_composite(BG_CHAINS.copy(), Image.new("RGBA", (W, H), (8, 2, 4, 82)))
    c40.alpha_composite(BACK_BTN_FULL, (18 * S, 13 * S))
    paste_panel_rect(c40, im13, (142, 12, 337, 50), recolor=True, radius=5)
    fill_interior(c40, [148, 16, 331, 45], (22, 7, 11, 255))
    paste_panel_rect(c40, im40, (360, 20, 463, 44), recolor=True, radius=4)
    fill_interior(c40, [375, 24, 458, 40], (22, 7, 11, 255))
    paste_panel_rect(c40, im40, (47, 62, 433, 257), recolor=True, radius=5)
    fill_interior(c40, [63, 76, 235, 244], (20, 6, 10, 255))
    fill_interior(c40, [245, 76, 417, 244], (20, 6, 10, 255))
    c40.save(os.path.join(OUT, "ui_tpl_online_lobby.png"))


# 9. ZERO-HOLE SOLID RIGGED LOBBY HERO + CLEAN SPOTLIGHT BG + 144x144 ORBS + 64x64 FRAME - 960x540
def fill_holes(mask, w, h):
    ext = [[False] * w for _ in range(h)]
    q = deque()
    for x in range(w):
        for y in (0, h - 1):
            if not mask[y][x] and not ext[y][x]:
                ext[y][x] = True
                q.append((x, y))
    for y in range(h):
        for x in (0, w - 1):
            if not mask[y][x] and not ext[y][x]:
                ext[y][x] = True
                q.append((x, y))
    while q:
        cx, cy = q.popleft()
        for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            nx, ny = cx + dx, cy + dy
            if 0 <= nx < w and 0 <= ny < h and not mask[ny][nx] and not ext[ny][nx]:
                ext[ny][nx] = True
                q.append((nx, ny))
    return [[not ext[y][x] for x in range(w)] for y in range(h)]


def build_rigged_lobby_hero():
    im = Image.open(LOBBY_SRC).convert("RGBA").resize((W, H), Image.Resampling.LANCZOS)
    px = im.load()

    bg = im.copy()
    bpx = bg.load()
    beam_prof = []
    for x in range(W):
        rs, gs, bs = [], [], []
        for sy in range(28 * S, 44 * S):
            r, g, b, _ = px[x, sy]
            if r + g + b > 45:
                rs.append(r)
                gs.append(g)
                bs.append(b)
        if rs:
            beam_prof.append((sum(rs) / len(rs), sum(gs) / len(gs), sum(bs) / len(bs)))
        else:
            beam_prof.append((12.0, 2.0, 4.0))

    for y in range(44 * S, 214 * S):
        for x in range(122 * S, 362 * S):
            fx = min(1.0, (x - 122 * S) / (14.0 * S), (361 * S - x) / (14.0 * S))
            fy = min(1.0, (y - 44 * S) / (8.0 * S), (213 * S - y) / (8.0 * S))
            a = max(0.0, min(1.0, fx * fy))
            if a <= 0.0:
                continue
            sx = int(round(x + (y - 36 * S) * 0.28))
            sx = max(0, min(W - 1, sx))
            tr, tg, tb = beam_prof[sx]
            atten = max(0.45, 1.0 - (y - 44 * S) / (260.0 * S))
            tr, tg, tb = tr * atten, tg * atten, tb * atten
            d_glow = math.hypot((x - 240 * S) / (110.0 * S), (y - 125 * S) / (85.0 * S))
            glow = max(0.0, 1.0 - d_glow) ** 2 * 45.0
            tr = min(255.0, tr + glow)
            tg = min(255.0, tg + glow * 0.16)
            tb = min(255.0, tb + glow * 0.20)
            cr, cg, cb, _ = bpx[x, y]
            bpx[x, y] = (
                int(cr * (1 - a) + tr * a),
                int(cg * (1 - a) + tg * a),
                int(cb * (1 - a) + tb * a),
                255,
            )
    bg.save(os.path.join(OUT, "lobby_bg_clean.png"))

    raw = [[False] * W for _ in range(H)]
    for y in range(47 * S, 224 * S):
        for x in range(140 * S, 342 * S):
            r, g, b, _ = px[x, y]
            dl = math.hypot(x - 167 * S, y - 114 * S)
            dr = math.hypot(x - 312 * S, y - 114 * S)
            if (dl < 34 * S and y < 126 * S) or (dr < 34 * S and y < 126 * S):
                continue
            if y < 118 * S and (x < 210 * S or x > 270 * S) and r > b + 15:
                continue

            is_blue = (b > 75 and b > r + 18 and b >= g)
            is_peach = (r > 155 and g > 95 and b > 45 and (r - b) > 35 and g < r and 198 * S <= x <= 284 * S and 52 * S <= y <= 165 * S)
            is_arm_peach = (r > 160 and g > 100 and b > 55 and (r - b) > 35 and 185 * S <= x <= 296 * S and 120 * S <= y <= 146 * S)
            is_white = (r > 165 and g > 160 and b > 160 and (y >= 122 * S or (208 * S <= x <= 272 * S and 66 * S <= y <= 116 * S)))
            is_green = (g > 85 and g > r + 10 and 212 * S <= x <= 268 * S and 80 * S <= y <= 112 * S)
            is_shoe = (182 * S <= y <= 222 * S and 192 * S <= x <= 288 * S and ((r > 125 and r > g + 50) or (r > 160 and g > 130 and b < 95)))
            if is_blue or is_peach or is_arm_peach or is_white or is_green or is_shoe:
                raw[y][x] = True

    def dilate(m, iters=3):
        cur = m
        for _ in range(iters):
            nxt = [row[:] for row in cur]
            for y in range(46 * S, 225 * S):
                for x in range(139 * S, 343 * S):
                    if cur[y][x]:
                        continue
                    if any(cur[y + dy][x + dx] for dy in (-1, 0, 1) for dx in (-1, 0, 1)):
                        nxt[y][x] = True
            cur = nxt
        return cur

    def erode(m, iters=2):
        cur = m
        for _ in range(iters):
            nxt = [[False] * W for _ in range(H)]
            for y in range(46 * S, 225 * S):
                for x in range(139 * S, 343 * S):
                    if cur[y][x] and all(cur[y + dy][x + dx] for dy in (-1, 0, 1) for dx in (-1, 0, 1)):
                        nxt[y][x] = True
            cur = nxt
        return cur

    closed = erode(dilate(raw, 3), 2)
    solid = fill_holes(closed, W, H)

    outlined = [row[:] for row in solid]
    for y in range(46 * S, 225 * S):
        for x in range(139 * S, 343 * S):
            if solid[y][x]:
                continue
            r, g, b, _ = px[x, y]
            if max(r, g, b) < 95:
                if any(solid[y + dy][x + dx] for dy in (-1, 0, 1) for dx in (-1, 0, 1)):
                    outlined[y][x] = True

    for y in range(46 * S, 160 * S):
        for x in range(139 * S, 343 * S):
            if outlined[y][x]:
                r, g, b, _ = px[x, y]
                if (x < 210 * S or x > 270 * S) and y < 116 * S and r > b + 20:
                    outlined[y][x] = False
                elif not solid[y][x] and r > b + 45 and g < 115:
                    outlined[y][x] = False

    def extract_part(cond, box):
        x0, y0, x1, y1 = [v * S for v in box]
        part = Image.new("RGBA", (x1 - x0, y1 - y0), (0, 0, 0, 0))
        ppx = part.load()
        for y in range(y0, y1):
            for x in range(x0, x1):
                if outlined[y][x] and cond(x, y):
                    ppx[x - x0, y - y0] = px[x, y]
        return part

    legs = extract_part(lambda x, y: y >= 154 * S and 190 * S <= x <= 290 * S, (186, 154, 294, 226))
    torso = extract_part(lambda x, y: 200 * S <= x <= 280 * S and 118 * S <= y <= 165 * S, (200, 118, 280, 166))
    arm_l = extract_part(lambda x, y: x <= 216 * S and 118 * S <= y <= 160 * S, (140, 114, 220, 161))
    arm_r = extract_part(lambda x, y: x >= 264 * S and 118 * S <= y <= 160 * S, (260, 114, 342, 161))
    head = extract_part(lambda x, y: y <= 126 * S and 188 * S <= x <= 292 * S, (186, 46, 294, 127))

    legs.save(os.path.join(OUT, "lobby_sonic_legs.png"))
    torso.save(os.path.join(OUT, "lobby_sonic_torso.png"))
    arm_l.save(os.path.join(OUT, "lobby_arm_left.png"))
    arm_r.save(os.path.join(OUT, "lobby_arm_right.png"))
    head.save(os.path.join(OUT, "lobby_sonic_head.png"))

    head_blink = head.copy()
    hpx = head_blink.load()
    for y in range(36 * S, 59 * S):
        for x in range(30 * S, 78 * S):
            r, g, b, a = hpx[x, y]
            if a > 0 and ((r > 160 and g > 160 and b > 160) or (g > 90 and g > r + 10)):
                hpx[x, y] = (14, 18, 42, 255) if 51 * S <= y <= 53 * S else (28, 86, 205, 255)
    head_blink.save(os.path.join(OUT, "lobby_sonic_head_blink.png"))

    head_exe = head.copy()
    epx = head_exe.load()
    for y in range(35 * S, 61 * S):
        for x in range(29 * S, 79 * S):
            r, g, b, a = epx[x, y]
            if a > 0:
                dl = ((x - 43 * S) / (10.5 * S)) ** 2 + ((y - 47 * S) / (11.5 * S)) ** 2
                dr = ((x - 64 * S) / (10.5 * S)) ** 2 + ((y - 47 * S) / (11.5 * S)) ** 2
                if dl <= 1.0 or dr <= 1.0:
                    epx[x, y] = (6, 2, 4, 255)
    ed = ImageDraw.Draw(head_exe)
    for (px_c, py_c) in [(44 * S, 48 * S), (62 * S, 48 * S)]:
        ed.ellipse([px_c - 4 * S, py_c - 4 * S, px_c + 4 * S, py_c + 4 * S], fill=(175, 10, 22, 255))
        ed.ellipse([px_c - 2 * S, py_c - 2 * S, px_c + 2 * S, py_c + 2 * S], fill=(255, 38, 52, 255))
        ed.ellipse([px_c - 1, py_c - 1, px_c + 1, py_c + 1], fill=(255, 225, 225, 255))
    for (tx, ty0, ty1) in [(40 * S, 56 * S, 68 * S), (46 * S, 57 * S, 65 * S), (60 * S, 57 * S, 66 * S), (67 * S, 56 * S, 69 * S)]:
        ed.line([(tx, ty0), (tx, ty1)], fill=(195, 12, 24, 255), width=2 * S)
        ed.ellipse([tx - 1, ty1, tx + 2, ty1 + 3], fill=(245, 38, 52, 255))
    for y in range(head_exe.height):
        for x in range(head_exe.width):
            r, g, b, a = epx[x, y]
            if a > 0 and b > 105 and b > r + 30:
                epx[x, y] = (int(r * 0.72), int(g * 0.72), int(b * 0.84), a)
    head_exe.save(os.path.join(OUT, "lobby_sonic_head_exe.png"))

    # 3. 144x144 HD Energy Orbs (`lobby_orb_play.png` & `lobby_orb_shop.png`)
    def make_energy_orb(kind):
        sz = 72 * S  # 144x144
        cx, cy = sz // 2, sz // 2
        orb = Image.new("RGBA", (sz, sz), (0, 0, 0, 0))
        opx = orb.load()
        for y in range(sz):
            for x in range(sz):
                d = math.hypot(x - cx, y - cy) / S
                if d > 34.0:
                    continue
                if d <= 24.0:
                    t = d / 24.0
                    r = int(205 + 50 * (t ** 1.4))
                    g = int(28 + 85 * (t ** 3.2))
                    b = int(38 + 90 * (t ** 3.2))
                    spec = max(0.0, 1.0 - math.hypot((x - (cx - 8 * S)) / (12.0 * S), (y - (cy - 8 * S)) / (12.0 * S)))
                    r = min(255, int(r + spec * 50))
                    g = min(255, int(g + spec * 90))
                    b = min(255, int(b + spec * 90))
                    opx[x, y] = (r, g, b, 242)
                elif d <= 26.5:
                    opx[x, y] = (255, 225, 228, 255)
                else:
                    fade = max(0.0, (34.0 - d) / 7.5)
                    opx[x, y] = (255, 42, 58, int(195 * (fade ** 1.6)))
        od = ImageDraw.Draw(orb)
        od.arc([6 * S, 6 * S, sz - 7 * S, sz - 7 * S], start=205, end=265, fill=(255, 195, 200, 185), width=2 * S)
        od.arc([6 * S, 6 * S, sz - 7 * S, sz - 7 * S], start=25, end=85, fill=(255, 195, 200, 185), width=2 * S)

        if kind == "play":
            pts_sh = [(cx - 7 * S, cy - 12 * S), (cx - 7 * S, cy + 14 * S), (cx + 14 * S, cy + S)]
            pts = [(cx - 8 * S, cy - 13 * S), (cx - 8 * S, cy + 13 * S), (cx + 13 * S, cy)]
            od.polygon(pts_sh, fill=(130, 10, 20, 190))
            od.polygon(pts, fill=(255, 250, 250, 255))
        else:
            col = (255, 250, 250, 255)
            sh = (130, 10, 20, 190)
            for dx_s, dy_s, c in [(S, S, sh), (0, 0, col)]:
                od.line([
                    (cx - 15 * S + dx_s, cy - 10 * S + dy_s),
                    (cx - 10 * S + dx_s, cy - 10 * S + dy_s),
                    (cx - 6 * S + dx_s, cy + 5 * S + dy_s),
                    (cx + 11 * S + dx_s, cy + 5 * S + dy_s),
                ], fill=c, width=2 * S)
                od.line([
                    (cx - 9 * S + dx_s, cy - 6 * S + dy_s),
                    (cx + 14 * S + dx_s, cy - 6 * S + dy_s),
                    (cx + 11 * S + dx_s, cy + 4 * S + dy_s),
                ], fill=c, width=2 * S)
                od.line([(cx - 7 * S + dx_s, cy - S + dy_s), (cx + 12 * S + dx_s, cy - S + dy_s)], fill=c, width=S)
                od.line([(cx - 2 * S + dx_s, cy - 6 * S + dy_s), (cx - S + dx_s, cy + 4 * S + dy_s)], fill=c, width=S)
                od.line([(cx + 5 * S + dx_s, cy - 6 * S + dy_s), (cx + 5 * S + dx_s, cy + 4 * S + dy_s)], fill=c, width=S)
                od.ellipse([cx - 6 * S + dx_s, cy + 8 * S + dy_s, cx - S + dx_s, cy + 13 * S + dy_s], fill=c)
                od.ellipse([cx + 7 * S + dx_s, cy + 8 * S + dy_s, cx + 12 * S + dx_s, cy + 13 * S + dy_s], fill=c)
        return orb

    make_energy_orb("play").save(os.path.join(OUT, "lobby_orb_play.png"))
    make_energy_orb("shop").save(os.path.join(OUT, "lobby_orb_shop.png"))

    # 64x64 HD Icon Button Frame (`lobby_icon_frame.png`)
    fsz = 32 * S  # 64x64
    frame = Image.new("RGBA", (fsz, fsz), (0, 0, 0, 0))
    fd = ImageDraw.Draw(frame)
    fd.rounded_rectangle([0, 0, fsz - 1, fsz - 1], radius=5 * S, fill=(14, 4, 7, 255))
    fd.rounded_rectangle([1 * S, 1 * S, fsz - 1 * S - 1, fsz - 1 * S - 1], radius=4 * S, fill=(155, 22, 36, 255))
    fd.rounded_rectangle([2 * S, 2 * S, fsz - 2 * S - 1, fsz - 3 * S], radius=3 * S, fill=(38, 9, 15, 255), outline=(240, 62, 78, 255), width=S)
    fd.line([(5 * S, 2 * S), (26 * S, 2 * S)], fill=(255, 195, 130, 230), width=S)
    frame.save(os.path.join(OUT, "lobby_icon_frame.png"))

    # Save visual composite sanity preview to SCRATCH (not OUT, keeping assets/ui 100% clean!)
    for tag, hd, dy_arm in [("normal", head, -4 * S), ("exe", head_exe, 4 * S)]:
        comp = bg.copy()
        comp.alpha_composite(legs, (186 * S, 154 * S))
        comp.alpha_composite(arm_l, (140 * S, 114 * S + dy_arm))
        comp.alpha_composite(arm_r, (260 * S, 114 * S - dy_arm))
        comp.alpha_composite(torso, (200 * S, 118 * S + (S if dy_arm > 0 else 0)))
        comp.alpha_composite(hd, (186 * S, 46 * S + (S if dy_arm > 0 else 0)))
        comp.alpha_composite(make_energy_orb("play"), (167 * S - 36 * S, 110 * S - 36 * S + dy_arm))
        comp.alpha_composite(make_energy_orb("shop"), (312 * S - 36 * S, 110 * S - 36 * S - dy_arm))
        comp.save(os.path.join(SCRATCH, f"_preview_lobby_{tag}_hd.png"))


def remove_obsolete_files():
    for stale in [
        "ui_char_slot_unsel.png",
        "ui_btn_back.png",
        "ico_row_mode.png",
        "_preview_lobby_normal.png",
        "_preview_lobby_exe.png",
    ]:
        p = os.path.join(OUT, stale)
        if os.path.exists(p):
            os.remove(p)
            print("Removed obsolete:", stale)


if __name__ == "__main__":
    remove_obsolete_files()
    build_hd_chroma_icons()
    build_mode_select()
    build_chars_template()
    build_shop_template()
    build_achievements_template()
    build_options_templates()
    build_controls_editor_template()
    build_about_template()
    build_panel_and_online_templates()
    build_rigged_lobby_hero()
    print("960x540 HD CRIMSON UI PACK COMPLETE!")
