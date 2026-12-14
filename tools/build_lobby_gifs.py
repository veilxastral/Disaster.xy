#!/usr/bin/env python3
"""
Step 2: Build real 640x360 indexed-PNG Lobby GIF frame packs (Idle, EXE Flash, Play Transition,
Shop Transition with seamless SKIN-label erase), extract razor-clean ModeSelect emblems from
1797178246548.jpg, and clean obsolete rigged/small-box UI PNGs from assets/ui/.
"""
import colorsys
import os
import shutil
from collections import deque
from PIL import Image

GIFS_DIR = "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/6a7d7f11-9815-4be2-b2d7-87d63b38e7d6/scratch/gifs_real"
ORIG_MODE_SRC = "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/6a7d7f11-9815-4be2-b2d7-87d63b38e7d6/scratch/user_assets/Assets/1797178246548.jpg"
ASSETS_UI = "/home/antigravity/disaster2d-rs/assets/ui"


def save_indexed_640x360(im_rgba: Image.Image, out_path: str):
    if im_rgba.size != (640, 360):
        im_rgba = im_rgba.resize((640, 360), Image.Resampling.LANCZOS)
    pal = im_rgba.convert("RGB").quantize(colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.FLOYDSTEINBERG)
    pal.save(out_path, optimize=True)


def clean_shop_tab0_frame(fr: Image.Image) -> Image.Image:
    """Cleanly paints over ONLY the small baked 'SKIN' text inside Tab 0 (x=362..404, y=80..92)
    on f_16..22 using the exact horizontal red plate gradient sampled from Tab 0 left/right edges."""
    im = fr.convert("RGBA")
    px = im.load()
    for y in range(80, 93):
        lr, lg, lb, _ = px[345, y]
        rr, rg, rb, _ = px[418, y]
        for x in range(362, 404):
            t = (x - 345) / 73.0
            px[x, y] = (
                int(lr * (1 - t) + rr * t),
                int(lg * (1 - t) + rg * t),
                int(lb * (1 - t) + rb * t),
                255,
            )
    return im


def prune_small_components(im: Image.Image, min_pixels: int = 32):
    w, h = im.size
    px = im.load()
    vis = [[False] * w for _ in range(h)]
    for y in range(h):
        for x in range(w):
            if px[x, y][3] > 20 and not vis[y][x]:
                comp = []
                q = deque([(x, y)])
                vis[y][x] = True
                while q:
                    cx, cy = q.popleft()
                    comp.append((cx, cy))
                    for dx in (-1, 0, 1):
                        for dy in (-1, 0, 1):
                            if dx == 0 and dy == 0:
                                continue
                            nx, ny = cx + dx, cy + dy
                            if 0 <= nx < w and 0 <= ny < h and not vis[ny][nx] and px[nx, ny][3] > 20:
                                vis[ny][nx] = True
                                q.append((nx, ny))
                if len(comp) < min_pixels:
                    for cx, cy in comp:
                        px[cx, cy] = (0, 0, 0, 0)


def extract_mode_emblems():
    if not os.path.exists(ORIG_MODE_SRC):
        print("WARN: original 1797178246548.jpg missing")
        return
    im = Image.open(ORIG_MODE_SRC).convert("RGBA").resize((960, 540), Image.Resampling.LANCZOS)

    # 1. Online emblem crop (190, 150, 440, 290) -> linked gold+red rings + cyan signal arcs
    on = im.crop((190, 150, 440, 290)).convert("RGBA")
    w, h = on.size
    px = on.load()
    for y in range(h):
        for x in range(w):
            if x > 218 and y > 96:
                px[x, y] = (0, 0, 0, 0)

    def is_blue_backdrop(r, g, b):
        if r < 55 and g < 75 and b < 110:
            return False
        h_deg, s, v = colorsys.rgb_to_hsv(r / 255.0, g / 255.0, b / 255.0)
        deg = h_deg * 360.0
        if 198.0 <= deg <= 250.0 and b > g + 14 and b > r + 35:
            return True
        if b > 205 and g > 175 and r < 55:
            return True
        return False

    bg = [[False] * w for _ in range(h)]
    q = deque()
    for x in range(w):
        for y in (0, h - 1):
            if is_blue_backdrop(*px[x, y][:3]) and not bg[y][x]:
                bg[y][x] = True
                q.append((x, y))
    for y in range(h):
        for x in (0, w - 1):
            if is_blue_backdrop(*px[x, y][:3]) and not bg[y][x]:
                bg[y][x] = True
                q.append((x, y))
    for y in range(12, h - 12):
        for x in list(range(4, 46)) + list(range(202, w - 4)):
            r, g, b, _ = px[x, y]
            if not bg[y][x] and (b > r + 40 and g < 140 and r < 55):
                bg[y][x] = True
                q.append((x, y))
    # Exact centers inside gold ring (~92,70), overlap, and red ring (~145,70)
    for sy in range(44, 96, 4):
        for sx in (92, 120, 145):
            r, g, b, _ = px[sx, sy]
            if not bg[sy][sx] and b > r + 40 and g < 155:
                bg[sy][sx] = True
                q.append((sx, sy))

    while q:
        cx, cy = q.popleft()
        for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            nx, ny = cx + dx, cy + dy
            if 0 <= nx < w and 0 <= ny < h and not bg[ny][nx]:
                r, g, b, _ = px[nx, ny]
                if r < 62 and g < 85 and b < 115:
                    continue
                if is_blue_backdrop(r, g, b):
                    bg[ny][nx] = True
                    q.append((nx, ny))

    for y in range(h):
        for x in range(w):
            if bg[y][x]:
                r, g, b, _ = px[x, y]
                # Preserve bright cyan signal arcs strictly enclosed left&right by dark wave outline
                if (x < 48 or x > 194) and g >= 165 and b >= 220:
                    has_l = any(px[lx, y][0] < 48 and px[lx, y][1] < 68 and px[lx, y][2] < 105 for lx in range(max(0, x - 9), x))
                    has_r = any(px[rx, y][0] < 48 and px[rx, y][1] < 68 and px[rx, y][2] < 105 for rx in range(x + 1, min(w, x + 10)))
                    if has_l and has_r:
                        continue
                px[x, y] = (0, 0, 0, 0)

    # Clear leftover anti-aliased blue fringe pixels touching ring holes / outside rings
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if a > 0 and 45 <= x <= 200 and b > r + 35 and b > g + 15:
                px[x, y] = (0, 0, 0, 0)

    # Clear any remaining bottom-right diagonal sky wedge outside rightmost wave arc
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if a > 0 and x > 186 and y > 96 and b > 180 and r < 85:
                px[x, y] = (0, 0, 0, 0)

    prune_small_components(on, min_pixels=24)
    bbox = on.split()[3].point(lambda p: 255 if p > 20 else 0).getbbox()
    if bbox:
        on = on.crop(bbox)
    sc = min(148 / on.width, 108 / on.height)
    nw, nh = max(1, int(round(on.width * sc))), max(1, int(round(on.height * sc)))
    on_out = Image.new("RGBA", (160, 120), (0, 0, 0, 0))
    on_out.alpha_composite(on.resize((nw, nh), Image.Resampling.LANCZOS), ((160 - nw) // 2, (120 - nh) // 2))
    on_out.save(os.path.join(ASSETS_UI, "ico_mode_online.png"), optimize=True)

    # 2. Offline emblem crop (548, 150, 798, 290) -> golden-rimmed red ring + sparkles
    off = im.crop((548, 150, 798, 290)).convert("RGBA")
    w, h = off.size
    px = off.load()
    for y in range(h):
        for x in range(w):
            if (x > 214 and y > 106) or x > 224 or (x < 18 and y < 18):
                px[x, y] = (0, 0, 0, 0)

    def is_card_red(r, g, b, a):
        if a == 0:
            return True
        return g <= 52 and b <= 58 and r <= 238

    bg2 = [[False] * w for _ in range(h)]
    q2 = deque()
    for x in range(w):
        for y in (0, h - 1):
            if is_card_red(*px[x, y]):
                bg2[y][x] = True
                q2.append((x, y))
    for y in range(h):
        for x in (0, w - 1):
            if is_card_red(*px[x, y]):
                bg2[y][x] = True
                q2.append((x, y))
    while q2:
        cx, cy = q2.popleft()
        for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            nx, ny = cx + dx, cy + dy
            if 0 <= nx < w and 0 <= ny < h and not bg2[ny][nx]:
                r, g, b, a = px[nx, ny]
                if g > 64 or b > 66:
                    continue
                if is_card_red(r, g, b, a):
                    bg2[ny][nx] = True
                    q2.append((nx, ny))
    hx, hy = w // 2, h // 2
    if not bg2[hy][hx] and is_card_red(*px[hx, hy]):
        bg2[hy][hx] = True
        q2.append((hx, hy))
        while q2:
            cx, cy = q2.popleft()
            for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1)):
                nx, ny = cx + dx, cy + dy
                if 0 <= nx < w and 0 <= ny < h and not bg2[ny][nx]:
                    r, g, b, a = px[nx, ny]
                    if g > 64 or b > 66:
                        continue
                    if is_card_red(r, g, b, a):
                        bg2[ny][nx] = True
                        q2.append((nx, ny))
    for y in range(h):
        for x in range(w):
            if bg2[y][x]:
                px[x, y] = (0, 0, 0, 0)

    prune_small_components(off, min_pixels=18)
    bbox = off.split()[3].point(lambda p: 255 if p > 20 else 0).getbbox()
    if bbox:
        off = off.crop(bbox)
    sc = min(148 / off.width, 108 / off.height)
    nw, nh = max(1, int(round(off.width * sc))), max(1, int(round(off.height * sc)))
    off_out = Image.new("RGBA", (160, 120), (0, 0, 0, 0))
    off_out.alpha_composite(off.resize((nw, nh), Image.Resampling.LANCZOS), ((160 - nw) // 2, (120 - nh) // 2))
    off_out.save(os.path.join(ASSETS_UI, "ico_mode_offline.png"), optimize=True)


def main():
    extract_mode_emblems()

    packs = [
        ("lobby_idle", "1797192592552.gif", range(0, 30), False),
        ("lobby_exe", "1797193743607.gif", range(11, 16), False),
        ("lobby_play", "1797192617435.gif", range(0, 30), False),
        ("lobby_shop", "1797193743607.gif", range(0, 23), True),
    ]
    total_bytes = 0
    for dname, gname, fr_range, clean_skin in packs:
        out_dir = os.path.join(ASSETS_UI, dname)
        if os.path.exists(out_dir):
            shutil.rmtree(out_dir)
        os.makedirs(out_dir, exist_ok=True)
        src = Image.open(os.path.join(GIFS_DIR, gname))
        for idx, src_fi in enumerate(fr_range):
            src.seek(src_fi)
            fr = src.convert("RGBA")
            if clean_skin and src_fi >= 16:
                fr = clean_shop_tab0_frame(fr)
            out_p = os.path.join(out_dir, f"f_{idx:02d}.png")
            save_indexed_640x360(fr, out_p)
            total_bytes += os.path.getsize(out_p)
        print(f"Built {dname}: {len(list(fr_range))} frames")

    obsolete = [
        "lobby_bg_clean.png", "lobby_sonic_legs.png", "lobby_sonic_torso.png",
        "lobby_arm_left.png", "lobby_arm_right.png", "lobby_sonic_head.png",
        "lobby_sonic_head_blink.png", "lobby_sonic_head_exe.png",
        "lobby_orb_play.png", "lobby_orb_shop.png",
        "ui_tpl_mode.png", "ui_tpl_options.png", "ui_tpl_about.png",
        "ui_tpl_achievements.png", "ui_tpl_panel.png", "ui_tpl_online_join.png",
        "ui_tpl_online_lobby.png", "ui_tpl_ctrl_edit.png", "ui_tpl_lang_modal.png",
        "ui_opt_tab_on.png", "ui_ach_slot_sel.png",
    ]
    for fn in obsolete:
        p = os.path.join(ASSETS_UI, fn)
        if os.path.exists(p):
            os.remove(p)

    print(f"Total lobby GIF pack size: {total_bytes / (1024*1024):.2f} MB")


if __name__ == "__main__":
    main()
