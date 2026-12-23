#!/usr/bin/env python3
"""Builds the in-match status banners ("FIND THE EXIT!!!" / "GET THEM!!!") for every
language except English, in the look of the original spr_status: slanted letters,
orange gradient, black outline. Registers spr_status_<code> (frame 0 = survivor,
frame 1 = EXE) in the sprite manifest. English keeps the original spr_status.

Usage: python3 tools/sprites/status_text.py assets
"""
import json
import os
import sys
import unicodedata

from PIL import Image

TEXTS = {
    "tr": ("ÇIKIŞI BUL!!!", "YAKALA ONLARI!!!"),
    "es": ("ENCUENTRA LA SALIDA!!!", "ATRÁPALOS!!!"),
    "fr": ("TROUVE LA SORTIE!!!", "ATTRAPE-LES!!!"),
    "de": ("FINDE DEN AUSGANG!!!", "SCHNAPP SIE DIR!!!"),
    "pt": ("ENCONTRE A SAÍDA!!!", "PEGUE-OS!!!"),
    "it": ("TROVA L'USCITA!!!", "PRENDILI!!!"),
    "ru": ("NAYDI VYKHOD!!!", "LOVI IKH!!!"),
    "uk": ("ZNAYDY VYKHID!!!", "LOVY YIKH!!!"),
    "pl": ("ZNAJDŹ WYJŚCIE!!!", "ZŁAP ICH!!!"),
    "nl": ("VIND DE UITGANG!!!", "PAK ZE!!!"),
    "sv": ("HITTA UTGÅNGEN!!!", "TA DEM!!!"),
    "no": ("FINN UTGANGEN!!!", "TA DEM!!!"),
    "da": ("FIND UDGANGEN!!!", "FANG DEM!!!"),
    "fi": ("LÖYDÄ ULOSPÄÄSY!!!", "NAPPAA HEIDÄT!!!"),
    "cs": ("NAJDI VÝCHOD!!!", "CHYŤ JE!!!"),
    "sk": ("NÁJDI VÝCHOD!!!", "CHYŤ ICH!!!"),
    "hu": ("KERESD A KIJÁRATOT!!!", "KAPD EL ŐKET!!!"),
    "ro": ("GĂSEȘTE IEȘIREA!!!", "PRINDE-I!!!"),
    "bg": ("NAMERI IZHODA!!!", "HVANI GI!!!"),
    "el": ("VRES TIN EXODO!!!", "PIASE TOUS!!!"),
    "sr": ("PRONAĐI IZLAZ!!!", "UHVATI IH!!!"),
    "hr": ("PRONAĐI IZLAZ!!!", "ULOVI IH!!!"),
    "sl": ("POIŠČI IZHOD!!!", "UJEMI JIH!!!"),
    "lt": ("RASK IŠĖJIMĄ!!!", "PAGAUK JUOS!!!"),
    "lv": ("ATRODI IZEJU!!!", "NOĶER VIŅUS!!!"),
    "et": ("LEIA VÄLJAPÄÄS!!!", "PÜÜA NAD KINNI!!!"),
    "ar": ("UTHUR ALA AL-MAKHRAJ!!!", "AMSIK BIHIM!!!"),
    "fa": ("KHORUJI RA PEYDA KON!!!", "BEGIRESHAN!!!"),
    "he": ("MATSA ET HAYETZIA!!!", "TFOS OTAM!!!"),
    "hi": ("BAHAR KA RASTA DHUNDHO!!!", "UNHEN PAKDO!!!"),
    "bn": ("BAHIRER PATH KHONJO!!!", "ODER DHORO!!!"),
    "ur": ("BAHAR KA RASTA DHUNDO!!!", "UNHEN PAKRO!!!"),
    "id": ("TEMUKAN JALAN KELUAR!!!", "TANGKAP MEREKA!!!"),
    "ms": ("CARI JALAN KELUAR!!!", "TANGKAP MEREKA!!!"),
    "vi": ("TÌM LỐI RA!!!", "BẮT HẾT CHÚNG!!!"),
    "th": ("HA THANG OK!!!", "JAB PHUAK MAN!!!"),
    "tl": ("HANAPIN ANG LABASAN!!!", "HULIHIN SILA!!!"),
    "zh": ("ZHAODAO CHUKOU!!!", "ZHUA ZHU TAMEN!!!"),
    "ja": ("DEGUCHI O SAGASE!!!", "TSUKAMAERO!!!"),
    "ko": ("CHULGUREUL CHAJA!!!", "DA JABA!!!"),
    "sw": ("TAFUTA NJIA YA KUTOKA!!!", "WAKAMATE!!!"),
    "af": ("VIND DIE UITGANG!!!", "VANG HULLE!!!"),
    "ca": ("TROBA LA SORTIDA!!!", "ATRAPA'LS!!!"),
    "eu": ("AURKITU IRTEERA!!!", "HARRAPA ITZAZU!!!"),
    "gl": ("ATOPA A SAÍDA!!!", "COLLEOS!!!"),
    "sq": ("GJEJ DALJEN!!!", "KAPI ATA!!!"),
    "az": ("ÇIXIŞI TAP!!!", "ONLARI TUT!!!"),
    "uz": ("CHIQISHNI TOP!!!", "ULARNI USHLA!!!"),
    "kk": ("SHYGATYN JOLDY TAP!!!", "OLARDY USTA!!!"),
}

# Colours of the original banner, top to bottom.
GRAD = [(255, 216, 154), (255, 198, 106), (255, 151, 33), (255, 151, 33), (207, 68, 8)]


def render(font, img, text):
    """Hard-edged text mask from the bitmap font, then slanted like the original."""
    cells = []
    x = 0
    for ch in text:
        g = font["glyphs"].get(str(ord(ch)))
        if g is None:
            base = unicodedata.normalize("NFD", ch)[0]
            g = font["glyphs"].get(str(ord(base)))
            if g is None:
                print("  no glyph for", repr(ch))
                continue
        cells.append((x + g["offset"], g))
        x += g["shift"] + (2 if ch == " " else 1)
    w = x + 8
    h = max(g["h"] for _, g in cells) + 4
    mask = Image.new("L", (w, h), 0)
    for gx, g in cells:
        glyph = img.crop((g["x"], g["y"], g["x"] + g["w"], g["y"] + g["h"])).split()[3]
        glyph = glyph.point(lambda a: 255 if a >= 110 else 0)
        mask.paste(glyph, (max(0, gx) + 2, 2), glyph)
    bb = mask.getbbox()
    mask = mask.crop((0, bb[1], w, bb[3]))
    # Slant: one pixel to the right for every three rows going up.
    mh = mask.height
    sl = Image.new("L", (w + mh // 3 + 2, mh), 0)
    for y in range(mh):
        row = mask.crop((0, y, w, y + 1))
        sl.paste(row, ((mh - 1 - y) // 3, y))
    return sl


def style(mask):
    """Gradient fill, 1 px black outline and a black drop shadow below-right."""
    w, h = mask.size
    W, H = w + 4, h + 4
    m = [[0] * W for _ in range(H)]
    px = mask.load()
    for y in range(h):
        for x in range(w):
            if px[x, y]:
                m[y + 1][x + 1] = 1
    out = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    o = out.load()
    for y in range(H):
        for x in range(W):
            near = any(
                0 <= y + dy < H and 0 <= x + dx < W and m[y + dy][x + dx]
                for dy in (-1, 0, 1) for dx in (-1, 0, 1)
            )
            shadow = y >= 2 and x >= 2 and m[y - 2][x - 2]
            if near or shadow:
                o[x, y] = (0, 0, 0, 255)
    for y in range(H):
        for x in range(W):
            if m[y][x]:
                f = (y - 1) / max(1, h - 1)
                c = GRAD[min(len(GRAD) - 1, int(f * len(GRAD)))]
                o[x, y] = c + (255,)
    bb = out.getbbox()
    return out.crop(bb)


def main():
    assets = sys.argv[1]
    sprites = os.path.join(assets, "sprites")
    font = json.load(open(os.path.join(assets, "world", "fonts", "fnt_big.json")))
    fimg = Image.open(os.path.join(assets, "world", "fonts", "fnt_big.png")).convert("RGBA")
    man_path = os.path.join(sprites, "sprite_manifest.json")
    m = json.load(open(man_path))
    out_dir = os.path.join(sprites, "User_Interface", "Hud", "status")
    os.makedirs(out_dir, exist_ok=True)
    for code, pair in TEXTS.items():
        frames = [style(render(font, fimg, t)) for t in pair]
        W = max(f.width for f in frames)
        H = max(f.height for f in frames)
        sheet = Image.new("RGBA", (W, H * 2 + 1), (0, 0, 0, 0))
        for i, f in enumerate(frames):
            sheet.paste(f, (0, i * (H + 1)))
        rel = f"User_Interface/Hud/status/spr_status_{code}.png"
        sheet.save(os.path.join(sprites, rel), optimize=True)
        if rel in m["files"]:
            idx = m["files"].index(rel)
        else:
            m["files"].append(rel)
            m["file_modules"].append("core")
            idx = len(m["files"]) - 1
        m["sprites"][f"spr_status_{code}"] = {
            "module": "core", "width": W, "height": H, "origin_x": W // 2, "origin_y": 0, "fps": 1.0,
            "bbox": [0, 0, W - 1, H - 1],
            "frames": [
                [{"file": idx, "w": f.width, "h": f.height, "dx": (W - f.width) // 2, "dy": 0, "sx": 0, "sy": i * (H + 1)}]
                for i, f in enumerate(frames)
            ],
            "collision_kind": 1, "bbox_mode": 0, "mask": None,
        }
        print(f"spr_status_{code}: {W}x{H}")
    with open(man_path, "w") as f:
        json.dump(m, f, separators=(",", ":"))


if __name__ == "__main__":
    main()
