"""Frame-by-frame check of every character animation.

For each character sprite it rebuilds every frame on its canvas (using the
manifest's per-frame offsets) and flags:
  - empty frames, frames that spill outside the canvas
  - a frame identical to the one before it (a stuck or doubled frame)
  - feet that jump between frames in ground animations (sliding/bobbing)
  - the body drifting sideways away from the origin between frames
Usage: python3 anim_check.py ASSETS_DIR [REPORT_FILE]
"""
import json, sys, os, hashlib
from PIL import Image

assets = sys.argv[1]
out = sys.argv[2] if len(sys.argv) > 2 else None
root = os.path.join(assets, "sprites")
man = json.load(open(os.path.join(root, "sprite_manifest.json")))
files, sprites = man["files"], man["sprites"]
CHARS = ["tails", "knux", "egg", "amy", "cream", "sally", "exe", "chaos", "exeller", "exetior", "rewrite",
         "etails", "eknux", "eegg", "eamy", "ecream", "esally"]
GROUND = ("idle", "walk", "run", "lookup", "lookdown", "balancing")
lines, issues = [], 0

_atlas = {}


def atlas(fi):
    if fi not in _atlas:
        _atlas[fi] = Image.open(os.path.join(root, files[fi])).convert("RGBA")
    return _atlas[fi]


def frame_img(sp, fr):
    can = Image.new("RGBA", (sp["width"], sp["height"]))
    spill = False
    for part in fr:
        im = atlas(part["file"]).crop((part.get("sx", 0), part.get("sy", 0), part.get("sx", 0) + part["w"], part.get("sy", 0) + part["h"]))
        if part["dx"] < 0 or part["dy"] < 0 or part["dx"] + im.width > sp["width"] or part["dy"] + im.height > sp["height"]:
            spill = True
        can.alpha_composite(im, (max(0, part["dx"]), max(0, part["dy"])))
    return can, spill

for ch in CHARS:
    pre = f"spr_{ch}_"
    names = sorted(n for n in sprites if n.startswith(pre))
    for n in names:
        sp = sprites[n]
        anim = n[len(pre):]
        prob, note = [], []
        feet, cx, prev = [], [], None
        nfr = len(sp["frames"])
        for i, fr in enumerate(sp["frames"]):
            im, spill = frame_img(sp, fr)
            bb = im.getchannel("A").getbbox()
            if bb is None:
                # an empty last frame is a fade-out, anything else is a hole
                (note if i == nfr - 1 else prob).append(f"frame {i} empty")
                continue
            if spill:
                prob.append(f"frame {i} spills outside the canvas")
            h = hashlib.md5(im.tobytes()).hexdigest()
            if prev == h and len(sp["frames"]) > 2:
                note.append(f"frame {i} holds {i-1}")
            prev = h
            feet.append(bb[3]); cx.append((bb[0] + bb[2]) / 2)
        if anim.startswith(GROUND) and len(feet) > 1 and max(feet) - min(feet) > 2:
            note.append(f"feet move {min(feet)}..{max(feet)} px")
        if len(cx) > 1 and max(cx) - min(cx) > max(6, sp["width"] * 0.25) and anim.startswith(GROUND):
            note.append(f"body drifts sideways {min(cx):.0f}..{max(cx):.0f} px")
        status = ("ERROR: " + "; ".join(prob)) if prob else "OK"
        if note:
            status += " (notes: " + "; ".join(note) + ")"
        issues += bool(prob)
        lines.append(f"{n} ({len(sp['frames'])} frames, {sp['fps']} fps): {status}")

lines.append(f"\n{issues} animations with errors (notes are holds and motion, checked by eye)")
text = "\n".join(lines)
print(text)
if out:
    open(out, "w").write(text)
