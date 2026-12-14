#!/usr/bin/env python3
"""Generates one test image with the Gemini API.

The key is read from the GEMINI_API_KEY environment variable and is never
printed. Writes <out_dir>/gemini_test_*.png and a short result log.
Usage: gemini_test_image.py <out_dir>
"""
import base64, json, os, sys, urllib.request, urllib.error

out = sys.argv[1]
os.makedirs(out, exist_ok=True)
key = os.environ.get("GEMINI_API_KEY", "")
log = open(os.path.join(out, "gemini_result.txt"), "w")

if not key:
    log.write("NO_KEY: the GEMINI_API_KEY secret is not set for this repository\n")
    print("GEMINI_API_KEY secret is missing")
    sys.exit(0)

PROMPT = (
    "Original 2D pixel-art background for a horror platformer game, 16:9, "
    "limited 32-colour palette, crisp pixels, no anti-aliasing, no text, no characters. "
    "An abandoned night-time hillside with dead trees, a broken stone checkpoint post, "
    "a blood-red moon behind thin clouds, dark crimson and deep navy tones, "
    "parallax-ready layers, eerie and quiet."
)
MODELS = ["gemini-nano-banana-3", "gemini-3.1-flash-image", "gemini-3.1-flash-lite-image", "gemini-3-pro-image", "gemini-2.5-flash-image"]

body = json.dumps({
    "contents": [{"parts": [{"text": PROMPT}]}],
    "generationConfig": {"responseModalities": ["TEXT", "IMAGE"], "imageConfig": {"aspectRatio": "16:9"}},
}).encode()

saved = 0
for model in MODELS:
    req = urllib.request.Request(
        f"https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent",
        data=body,
        headers={"Content-Type": "application/json", "x-goog-api-key": key},
    )
    try:
        with urllib.request.urlopen(req, timeout=180) as r:
            data = json.load(r)
    except urllib.error.HTTPError as e:
        try:
            msg = json.load(e).get("error", {}).get("message", "")
        except Exception:
            msg = ""
        msg = msg.replace(key, "***")[:300]
        log.write(f"{model}: HTTP {e.code} {msg}\n")
        print(f"{model}: HTTP {e.code} {msg}")
        continue
    except Exception as e:
        log.write(f"{model}: {type(e).__name__}\n")
        print(f"{model}: {type(e).__name__}")
        continue
    for cand in data.get("candidates", []):
        for part in cand.get("content", {}).get("parts", []):
            inline = part.get("inlineData") or part.get("inline_data")
            if inline and inline.get("data"):
                saved += 1
                p = os.path.join(out, f"gemini_test_{saved}.png")
                open(p, "wb").write(base64.b64decode(inline["data"]))
    log.write(f"{model}: OK, images saved {saved}\n" if saved else f"{model}: answered without an image\n")
    if saved:
        break

print("images saved:", saved)
log.close()
