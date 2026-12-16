"""Download candidate voice packs from OpenGameArt, cut them into single
clips and measure each clip so the best ones can be picked by numbers
(noise floor, clipping, loudness, pitch) before anyone listens.

Usage: python3 fetch_and_analyze.py OUT_DIR
Nothing here goes into the game; results are published for review only.
"""
import html, io, json, os, re, subprocess, sys, urllib.request, zipfile
import numpy as np

PAGES = [
    "evil-laughs-pack",
    "effort-sounds-male-audio-pack",
    "damage-sounds-male-audio-pack",
    "death-sounds-male-audio-pack",
    "female-screams",
    "female-gruntwork-1",
    "hurt-sound-effects",
    "female-rpg-voice-starter-pack",
]
SR = 44100
out = sys.argv[1]
os.makedirs(out, exist_ok=True)
UA = {"User-Agent": "Mozilla/5.0 (sound review script)"}


def get(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60).read()


def decode(data, name):
    p = subprocess.run(["ffmpeg", "-v", "error", "-i", "pipe:0", "-ac", "1", "-ar", str(SR), "-f", "f32le", "pipe:1"],
                       input=data, capture_output=True)
    if p.returncode != 0:
        print("decode failed", name, p.stderr[:200])
        return None
    return np.frombuffer(p.stdout, dtype=np.float32)


def frames_db(x, n=882):
    m = len(x) // n
    if m == 0:
        return np.array([-120.0])
    r = np.sqrt(np.mean(x[: m * n].reshape(m, n) ** 2, axis=1) + 1e-12)
    return 20 * np.log10(r)


def split(x):
    """Cut a long file into clips at silences of 0.25 s or more."""
    db = frames_db(x)
    if len(x) < SR * 4:
        return [x]
    floor = np.percentile(db, 10)
    on = db > max(floor + 12, -50)
    clips, start, quiet = [], None, 0
    for i, v in enumerate(on):
        if v:
            if start is None:
                start = i
            quiet = 0
        elif start is not None:
            quiet += 1
            if quiet >= 12:
                end = i - quiet + 1
                if end - start >= 5:
                    clips.append(x[max(0, (start - 3) * 882):(end + 4) * 882])
                start, quiet = None, 0
    if start is not None:
        clips.append(x[max(0, (start - 3) * 882):])
    return clips or [x]


def pitch(x):
    """Median fundamental frequency of the voiced parts, by autocorrelation."""
    n, hop, f0s = 2048, 1024, []
    for i in range(0, len(x) - n, hop):
        w = x[i:i + n] * np.hanning(n)
        if np.sqrt(np.mean(w ** 2)) < 0.02:
            continue
        ac = np.fft.irfft(np.abs(np.fft.rfft(w, 2 * n)) ** 2)[:n]
        lo, hi = SR // 1000, SR // 70
        k = lo + int(np.argmax(ac[lo:hi]))
        if ac[k] > 0.3 * ac[0]:
            f0s.append(SR / k)
    return float(np.median(f0s)) if f0s else 0.0


def stats(x):
    db = frames_db(x)
    peak = float(np.max(np.abs(x)) + 1e-12)
    spec = np.abs(np.fft.rfft(x[: SR * 4] if len(x) > 16 else np.pad(x, (0, 16))))
    freqs = np.fft.rfftfreq(len(x[: SR * 4]) if len(x) > 16 else 16 + len(x), 1 / SR)[: len(spec)]
    return {
        "seconds": round(len(x) / SR, 2),
        "peak_db": round(20 * np.log10(peak), 1),
        "rms_db": round(float(20 * np.log10(np.sqrt(np.mean(x ** 2)) + 1e-12)), 1),
        "noise_floor_db": round(float(np.percentile(db, 5)), 1),
        "loud_db": round(float(np.percentile(db, 95)), 1),
        "clipped_samples": int(np.sum(np.abs(x) > 0.995)),
        "pitch_hz": round(pitch(x), 0),
        "centroid_hz": round(float(np.sum(freqs * spec) / (np.sum(spec) + 1e-9)), 0),
    }


def save_mp3(x, path):
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(SR), "-ac", "1", "-i", "pipe:0",
                    "-b:a", "96k", path], input=x.astype(np.float32).tobytes(), check=True)


def spectrogram(x, path):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    fig = plt.figure(figsize=(3.2, 1.4), dpi=100)
    plt.specgram(x + 1e-9, NFFT=512, Fs=SR, noverlap=256, cmap="magma")
    plt.ylim(0, 8000)
    plt.axis("off")
    plt.tight_layout(pad=0)
    fig.savefig(path)
    plt.close(fig)


report = []
for page in PAGES:
    url = f"https://opengameart.org/content/{page}"
    try:
        h = get(url).decode("utf-8", "replace")
    except Exception as e:
        print("page failed", page, e)
        continue
    lic = re.findall(r'class="license-name"[^>]*>([^<]+)<', h) or re.findall(r'(CC0|CC-BY-SA [0-9.]+|CC-BY [0-9.]+|GPL [0-9.]+|OGA-BY [0-9.]+)', h)
    author = re.findall(r'field-name-author-submitter.*?<a[^>]*>([^<]+)</a>', h, re.S)
    note = re.findall(r'Copyright/Attribution Notice:.*?<div class="field-item[^"]*">(.*?)</div>', h, re.S)
    links = sorted(set(re.findall(r'href="(https://opengameart\.org/sites/default/files/[^"]+\.(?:zip|wav|mp3|ogg|flac))"', h)))
    info = {"page": url, "licence": sorted(set(l.strip() for l in lic))[:3], "author": author[:1],
            "notice": [re.sub("<[^>]+>", "", html.unescape(n)).strip()[:300] for n in note[:1]], "clips": []}
    print(page, info["licence"], info["author"], len(links), "files")
    pdir = os.path.join(out, page)
    os.makedirs(pdir, exist_ok=True)
    sources = []
    for link in links:
        data = get(link)
        name = os.path.basename(link)
        if name.endswith(".zip"):
            z = zipfile.ZipFile(io.BytesIO(data))
            for n in z.namelist():
                if re.search(r"\.(wav|mp3|ogg|flac)$", n, re.I):
                    sources.append(("_".join(n.split("/")[-2:]) if "/" in n else n, z.read(n)))
        else:
            sources.append((name, data))
    for name, data in sources:
        x = decode(data, name)
        if x is None or len(x) == 0:
            continue
        parts = split(x)
        for j, c in enumerate(parts):
            base = re.sub(r"[^A-Za-z0-9_.-]", "_", os.path.splitext(name)[0]) + (f"_{j:02d}" if len(parts) > 1 else "")
            save_mp3(c, os.path.join(pdir, base + ".mp3"))
            spectrogram(c, os.path.join(pdir, base + ".png"))
            st = stats(c)
            st["file"] = f"{page}/{base}.mp3"
            st["source_file"] = name
            info["clips"].append(st)
    report.append(info)

json.dump(report, open(os.path.join(out, "report.json"), "w"), indent=1, ensure_ascii=False)
for r in report:
    print(r["page"], r["licence"], len(r["clips"]), "clips")
