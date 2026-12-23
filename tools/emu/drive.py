#!/usr/bin/env python3
"""Plays The Disaster on an Android emulator from a step file.

Coordinates are the game's own 480x270 screen; they are mapped to the
device through the same letterbox fit the game uses (android.rs fit_rect).

Steps (one per line, # comments):
  launch | stop | clear          start, force-stop, or wipe app data
  tap X Y                        short touch
  hold X Y MS                    press and hold
  drag X1 Y1 X2 Y2 MS            press, move, release
  key NAME                       adb keyevent (BACK, HOME, ENTER, ...)
  text STRING                    type into a focused text field
  wait SECONDS
  shot NAME                      screenshot
  burst NAME COUNT GAP           COUNT screenshots GAP seconds apart
  rec NAME SECONDS               screen recording (mp4)
  note TEXT                      line in the run log
"""
import subprocess, sys, os, time, shlex

PKG = "com.the.disaster"
ACT = PKG + "/.MainActivity"
W, H = 480, 270

def adb(*a, check=False, out=False):
    r = subprocess.run(["adb", *a], capture_output=True)
    if check and r.returncode:
        print("adb failed:", a, r.stderr.decode(errors="replace"))
    return r.stdout if out else r.returncode

class Dev:
    def __init__(self, outdir):
        self.out = outdir
        self.n = 0
        os.makedirs(outdir, exist_ok=True)
        self.log = open(os.path.join(outdir, "steps.log"), "w")
        self.fit = None

    def say(self, s):
        line = time.strftime("%H:%M:%S ") + s
        print(line, flush=True)
        self.log.write(line + "\n"); self.log.flush()

    def size(self):
        png = adb("exec-out", "screencap", "-p", out=True)
        if len(png) < 24:
            return None
        w = int.from_bytes(png[16:20], "big"); h = int.from_bytes(png[20:24], "big")
        return w, h

    def refit(self):
        s = self.size()
        if not s: return
        ow, oh = s
        if oh > ow: ow, oh = oh, ow  # game is landscape
        sc = min(ow / W, oh / H)
        fw, fh = round(W * sc), round(H * sc)
        self.fit = ((ow - fw) / 2, (oh - fh) / 2, fw / W, fh / H, ow, oh)
        self.say(f"screen {ow}x{oh}, game area {fw}x{fh}")

    def xy(self, x, y):
        if not self.fit: self.refit()
        fx, fy, sx, sy, _, _ = self.fit
        return str(round(fx + float(x) * sx)), str(round(fy + float(y) * sy))

    def shot(self, name):
        self.n += 1
        p = os.path.join(self.out, f"{self.n:03d}_{name}.png")
        with open(p, "wb") as f:
            f.write(adb("exec-out", "screencap", "-p", out=True))
        self.say(f"shot {os.path.basename(p)}")

    def alive(self):
        return bool(adb("shell", "pidof", PKG, out=True).strip())

    def run(self, steps):
        for raw in steps:
            line = raw.split("#", 1)[0].strip()
            if not line: continue
            p = shlex.split(line); c = p[0]
            if c == "launch":
                adb("shell", "am", "start", "-W", "-n", ACT); time.sleep(1); self.refit()
            elif c == "stop":
                adb("shell", "am", "force-stop", PKG)
            elif c == "clear":
                adb("shell", "pm", "clear", PKG)
            elif c == "locale":
                adb("shell", "setprop", "persist.sys.locale", p[1])
            elif c == "tap":
                adb("shell", "input", "tap", *self.xy(p[1], p[2])); time.sleep(0.35)
            elif c == "hold":
                x, y = self.xy(p[1], p[2]); adb("shell", "input", "swipe", x, y, x, y, p[3])
            elif c == "drag":
                a = self.xy(p[1], p[2]); b = self.xy(p[3], p[4])
                adb("shell", "input", "swipe", *a, *b, p[5])
            elif c == "key":
                adb("shell", "input", "keyevent", p[1]); time.sleep(0.3)
            elif c == "text":
                adb("shell", "input", "text", p[1].replace(" ", "%s")); time.sleep(0.3)
            elif c == "wait":
                time.sleep(float(p[1]))
            elif c == "shot":
                self.shot(p[1])
            elif c == "burst":
                for i in range(int(p[2])):
                    self.shot(f"{p[1]}_{i}"); time.sleep(float(p[3]))
            elif c == "rec":
                dst = f"/sdcard/{p[1]}.mp4"
                adb("shell", "screenrecord", "--time-limit", p[2], "--size", "960x540", dst)
                adb("pull", dst, os.path.join(self.out, f"{p[1]}.mp4"))
                self.say(f"rec {p[1]}.mp4")
            elif c == "note":
                self.say("note " + line[5:])
            else:
                self.say("unknown step: " + line)
                continue
            if c not in ("wait", "note", "shot", "burst", "stop", "clear") and not self.alive():
                self.say(f"APP NOT RUNNING after: {line}")
                self.shot("not_running")
        self.say("done")

if __name__ == "__main__":
    d = Dev(sys.argv[2])
    files = sys.argv[1].split(",")
    steps = []
    for f in files:
        steps += open(f).read().splitlines()
    d.run(steps)
