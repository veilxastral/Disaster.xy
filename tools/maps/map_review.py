"""Builds map review images for the ui-review branch.

- maps_full/<room>.png -> pub/maps_full/<room>.jpg (whole map, for review)
- for every proposed removal in tools/maps/cleanup.json, a before/after pair
  cropped around it: pub/mapdiff/<room>_<n>.png
Usage: map_review.py <out_dir> <pub_dir>
"""
import json, os, sys
from PIL import Image, ImageDraw

out, pub = sys.argv[1], sys.argv[2]
os.makedirs(pub + "/maps_full", exist_ok=True)
os.makedirs(pub + "/mapdiff", exist_ok=True)
full = out + "/maps_full"
for f in sorted(os.listdir(full)):
    if f.endswith(".png"):
        Image.open(f"{full}/{f}").convert("RGB").save(f"{pub}/maps_full/{f[:-4]}.jpg", quality=80)

cuts = json.load(open("tools/maps/cleanup.json")) if os.path.exists("tools/maps/cleanup.json") else []
cw, ch = 360, 220
per_room = {}
for c in cuts:
    per_room.setdefault(c["room"], []).append(c)
lines = []
for room, cs in per_room.items():
    b, a = f"{full}/{room}.png", f"{out}/maps_full_after/{room}.png"
    if not (os.path.exists(b) and os.path.exists(a)):
        lines.append(f"{room}: missing render")
        continue
    B, A = Image.open(b).convert("RGB"), Image.open(a).convert("RGB")
    for n, c in enumerate(cs):
        x0 = int(max(0, min(B.width - cw, c["x"] - cw / 2)))
        y0 = int(max(0, min(B.height - ch, c["y"] - ch * 0.6)))
        pb, pa = B.crop((x0, y0, x0 + cw, y0 + ch)), A.crop((x0, y0, x0 + cw, y0 + ch))
        sheet = Image.new("RGB", (cw * 2 + 12, ch + 18), (20, 20, 24))
        sheet.paste(pb, (0, 18))
        sheet.paste(pa, (cw + 12, 18))
        d = ImageDraw.Draw(sheet)
        d.text((4, 3), "ONCE", fill=(255, 210, 90))
        d.text((cw + 16, 3), "SONRA", fill=(120, 230, 140))
        sheet = sheet.resize((sheet.width * 2, sheet.height * 2), Image.NEAREST)
        name = f"{room}_{n:02d}.png"
        sheet.save(f"{pub}/mapdiff/{name}")
        diff = sum(1 for p, q in zip(pb.getdata(), pa.getdata()) if p != q)
        lines.append(f"{name} {c['object']} ({c['x']:.0f},{c['y']:.0f}) changed_px={diff}")
open(pub + "/mapdiff/INDEX.txt", "w").write("\n".join(lines) + "\n")
print("\n".join(lines))
