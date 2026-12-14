#!/usr/bin/env python3
"""
Step 1: Precision Chroma-Key Slicer for 55 Achievement Icons & 20 Shop Profile Icons.
Preserves natural emeralds/grass/eyes via border-seeded BFS + ultra-pure interior chroma seed,
despills 1-2px edge fringes, and outputs 96x96 transparent PNGs + dark crimson verification sheets.
"""
import colorsys
import os
from collections import deque
from PIL import Image

UPLOAD_DIR = "/home/antigravity/upload/a46cb1ec-7a55-4a2c-a8fa-48b2b56f44b4"
ASSETS_UI = "/home/antigravity/disaster2d-rs/assets/ui"
ACH_OUT = os.path.join(ASSETS_UI, "ach_icons")
SHOP_OUT = os.path.join(ASSETS_UI, "shop_icons")
SCRATCH = "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/6a7d7f11-9815-4be2-b2d7-87d63b38e7d6/scratch"

os.makedirs(ACH_OUT, exist_ok=True)
os.makedirs(SHOP_OUT, exist_ok=True)
os.makedirs(SCRATCH, exist_ok=True)


def is_border_chroma(r: int, g: int, b: int) -> bool:
    excess = g - max(r, b)
    if g >= 145 and excess >= 48:
        h, s, v = colorsys.rgb_to_hsv(r / 255.0, g / 255.0, b / 255.0)
        return (75.0 <= h * 360.0 <= 165.0) and s >= 0.38
    return False


def is_bfs_chroma(r: int, g: int, b: int) -> bool:
    excess = g - max(r, b)
    if g >= 112 and excess >= 36:
        h, s, v = colorsys.rgb_to_hsv(r / 255.0, g / 255.0, b / 255.0)
        return (75.0 <= h * 360.0 <= 165.0) and s >= 0.35
    return False


def is_pure_interior_hole_seed(r: int, g: int, b: int) -> bool:
    # Only ultra-pure neon chroma green (#00FF00 ± JPEG tolerance) inside closed holes
    return r <= 52 and g >= 222 and b <= 52 and (g - max(r, b)) >= 172


def chroma_key_cell(cell: Image.Image) -> Image.Image:
    im = cell.convert("RGBA")
    w, h = im.size
    px = im.load()

    bg = [[False] * w for _ in range(h)]
    q = deque()

    # 1. Seed from all 4 cell borders
    for x in range(w):
        for y in (0, h - 1):
            r, g, b, _ = px[x, y]
            if is_border_chroma(r, g, b) and not bg[y][x]:
                bg[y][x] = True
                q.append((x, y))
    for y in range(h):
        for x in (0, w - 1):
            r, g, b, _ = px[x, y]
            if is_border_chroma(r, g, b) and not bg[y][x]:
                bg[y][x] = True
                q.append((x, y))

    # Flood from borders
    while q:
        cx, cy = q.popleft()
        for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            nx, ny = cx + dx, cy + dy
            if 0 <= nx < w and 0 <= ny < h and not bg[ny][nx]:
                r, g, b, _ = px[nx, ny]
                if is_bfs_chroma(r, g, b):
                    bg[ny][nx] = True
                    q.append((nx, ny))

    # 2. Seed closed interior holes ONLY from pure neon chroma pixels & expand using strict chroma threshold
    for y in range(1, h - 1):
        for x in range(1, w - 1):
            if not bg[y][x]:
                r, g, b, _ = px[x, y]
                if is_pure_interior_hole_seed(r, g, b):
                    bg[y][x] = True
                    q.append((x, y))
    while q:
        cx, cy = q.popleft()
        for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            nx, ny = cx + dx, cy + dy
            if 0 <= nx < w and 0 <= ny < h and not bg[ny][nx]:
                r, g, b, _ = px[nx, ny]
                if g >= 125 and (g - max(r, b)) >= 44:
                    h_deg, s, _ = colorsys.rgb_to_hsv(r / 255.0, g / 255.0, b / 255.0)
                    if 78.0 <= h_deg * 360.0 <= 162.0 and s >= 0.40:
                        bg[ny][nx] = True
                        q.append((nx, ny))

    # Zero out background pixels
    for y in range(h):
        for x in range(w):
            if bg[y][x]:
                px[x, y] = (0, 0, 0, 0)

    # 3. Clean 2-pixel fringe adjacent to transparent background (despill + soft alpha feather)
    fringe_dist = [[99] * w for _ in range(h)]
    fq = deque()
    for y in range(h):
        for x in range(w):
            if bg[y][x]:
                fringe_dist[y][x] = 0
                fq.append((x, y))
    while fq:
        cx, cy = fq.popleft()
        d = fringe_dist[cy][cx]
        if d >= 2:
            continue
        for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            nx, ny = cx + dx, cy + dy
            if 0 <= nx < w and 0 <= ny < h and fringe_dist[ny][nx] > d + 1:
                fringe_dist[ny][nx] = d + 1
                fq.append((nx, ny))

    for y in range(h):
        for x in range(w):
            if not bg[y][x] and fringe_dist[y][x] <= 2:
                r, g, b, a = px[x, y]
                mx = max(r, b)
                ex = g - mx
                if ex > 10:
                    h_deg, s, _ = colorsys.rgb_to_hsv(r / 255.0, g / 255.0, b / 255.0)
                    if 72.0 <= h_deg * 360.0 <= 165.0 and s >= 0.25:
                        new_g = min(g, mx + (6 if fringe_dist[y][x] == 1 else 12))
                        if fringe_dist[y][x] == 1 and ex > 22:
                            new_a = max(0, min(255, int(round(a * max(0.0, 1.0 - (ex - 14) / 48.0)))))
                        else:
                            new_a = a
                        px[x, y] = (r, new_g, b, new_a)

    # Tight alpha bbox crop & centered 88x88 fit in 96x96 canvas
    alpha_thresh = im.split()[3].point(lambda p: 255 if p > 22 else 0)
    bbox = alpha_thresh.getbbox()
    if bbox:
        # 1px safety pad clamped inside image
        bx0 = max(0, bbox[0] - 1)
        by0 = max(0, bbox[1] - 1)
        bx1 = min(w, bbox[2] + 1)
        by1 = min(h, bbox[3] + 1)
        im = im.crop((bx0, by0, bx1, by1))

    target = 88
    cw, ch = im.size
    scale = min(target / max(1, cw), target / max(1, ch))
    nw = max(1, int(round(cw * scale)))
    nh = max(1, int(round(ch * scale)))
    resized = im.resize((nw, nh), Image.Resampling.LANCZOS)
    out = Image.new("RGBA", (96, 96), (0, 0, 0, 0))
    out.alpha_composite(resized, ((96 - nw) // 2, (96 - nh) // 2))
    return out


def slice_sheet(filename: str, cols: int, rows: int, limit: int, out_dir: str, prefix: str, start_idx: int) -> list:
    im = Image.open(os.path.join(UPLOAD_DIR, filename)).convert("RGBA")
    W, H = im.size
    out_paths = []
    idx = start_idx
    count = 0
    for r in range(rows):
        for c in range(cols):
            if count >= limit:
                break
            x0 = (c * W) // cols
            x1 = ((c + 1) * W) // cols
            y0 = (r * H) // rows
            y1 = ((r + 1) * H) // rows
            icon = chroma_key_cell(im.crop((x0, y0, x1, y1)))
            out_path = os.path.join(out_dir, f"{prefix}_{idx:02d}.png")
            icon.save(out_path, optimize=True)
            out_paths.append(out_path)
            idx += 1
            count += 1
    return out_paths


def make_contact_sheet(paths: list, cols: int, out_file: str):
    rows = (len(paths) + cols - 1) // cols
    cell = 104
    sheet = Image.new("RGBA", (cols * cell, rows * cell), (24, 8, 13, 255))
    for i, p in enumerate(paths):
        ic = Image.open(p).convert("RGBA")
        cx = (i % cols) * cell + (cell - ic.width) // 2
        cy = (i // cols) * cell + (cell - ic.height) // 2
        sheet.alpha_composite(ic, (cx, cy))
    sheet.save(out_file)


def main():
    ach_paths = []
    ach_paths += slice_sheet("1797260924776.jpg", 4, 4, 16, ACH_OUT, "ach", 1)
    ach_paths += slice_sheet("1797260913854.jpg", 4, 4, 16, ACH_OUT, "ach", 17)
    ach_paths += slice_sheet("1797260905079.jpg", 4, 4, 16, ACH_OUT, "ach", 33)
    ach_paths += slice_sheet("1797260878527.jpg", 4, 2, 7, ACH_OUT, "ach", 49)

    shop_paths = []
    shop_paths += slice_sheet("1797260895681.jpg", 4, 3, 12, SHOP_OUT, "icon", 1)
    shop_paths += slice_sheet("1797260884940.jpg", 4, 2, 8, SHOP_OUT, "icon", 13)

    assert len(ach_paths) == 55, len(ach_paths)
    assert len(shop_paths) == 20, len(shop_paths)

    make_contact_sheet(ach_paths, 8, os.path.join(SCRATCH, "ach_55_sheet.png"))
    make_contact_sheet(shop_paths, 5, os.path.join(SCRATCH, "shop_20_sheet.png"))
    print(f"Sliced {len(ach_paths)} achievement icons & {len(shop_paths)} shop icons cleanly!")


if __name__ == "__main__":
    main()
