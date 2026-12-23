#!/usr/bin/env python3
"""The Disaster sunucusu: kurulum aracı ve oda sunucusu (yalnızca Python standart kütüphanesi).

Komutlar:
  python3 Disaster_Server.py kontrol    Hiçbir şeyi değiştirmez. Portlara, nginx'e ve alan adına bakar.
  python3 Disaster_Server.py kur        Web sayfalarını ve oda sunucusunu kurar (her adımda sorar).
  python3 Disaster_Server.py durum      Kurulanların durumunu gösterir.
  python3 Disaster_Server.py calistir   Oda sunucusunu deneme için açar (yalnızca 127.0.0.1, Ctrl+C ile kapanır).
  python3 Disaster_Server.py canli      Oda sunucusunu açılışta başlatır ve 7777 portunu açar (sonra, oyun hazır olunca).
  python3 Disaster_Server.py sunucu     systemd'nin çalıştırdığı oda sunucusu (elle çağırmaya gerek yok).

Kullandığı yerler (başka projelere dokunmaz):
  /var/www/disaster                         web sayfaları
  /etc/nginx/sites-available/disaster       yalnızca disaster.eaquel.blahaj.tr adına bakan nginx sitesi
  /opt/disaster/Disaster_Server.py          oda sunucusu
  /etc/systemd/system/disaster-server.service
  TCP 7777                                  oda sunucusu (canlıya alınana kadar kapalı)
"""

import asyncio
import json
import os
import pwd
import re
import shutil
import socket
import subprocess
import sys
import unicodedata
import urllib.request

DOMAIN = "disaster.eaquel.blahaj.tr"
SERVER_IP = "77.216.133.227"
PORT = 7777
WEB_DIR = "/var/www/disaster"
OPT_DIR = "/opt/disaster"
SITE_AVAIL = "/etc/nginx/sites-available/disaster"
SITE_ENABLED = "/etc/nginx/sites-enabled/disaster"
UNIT = "/etc/systemd/system/disaster-server.service"
RAW = "https://raw.githubusercontent.com/veilxastral/Disaster.xy/main/web/public/"
WEB_FILES = ["index.html", "privacy.html", "terms.html", "style.css", "logo_120.png", "icon_192.png"]

# ---------------------------------------------------------------- oda kuralları
# Oyundaki kurallarla aynı (crates/disaster-game/src/online.rs).
MAX_ROOM_PLAYERS = 8
MIN_ROOM_PLAYERS = 2
SPECTATOR_SLOTS = 2
ROOM_NAME_MIN = 3
ROOM_NAME_MAX = 24
ALLOWED_SIGNS = " '._-!?#&+:"
BLOCKED = ["amk", "aq", "orospu", "sik", "piç", "göt", "yarrak", "fuck", "shit", "bitch", "nigger", "admin", "moderator"]


def fold(s):
    s = s.replace("I", "ı").replace("İ", "i").lower()
    return s.translate(str.maketrans("ışğüöç", "isguoc"))


def check_room_name(name, taken):
    clean = " ".join(name.split())
    n = len(clean)
    if n < ROOM_NAME_MIN:
        return None, ("Oda adı en az 3 harf olmalı", "Room names need at least 3 letters")
    if n > ROOM_NAME_MAX:
        return None, ("Oda adı en fazla 24 harf olabilir", "Room names can have at most 24 letters")
    if not all(c.isalnum() or c in ALLOWED_SIGNS for c in clean):
        return None, ("Oda adında bu işaret kullanılamaz", "That sign can't be used in a room name")
    words = "".join(c if c.isalnum() else " " for c in fold(clean)).split()
    if any(w in [fold(b) for b in BLOCKED] for w in words):
        return None, ("Bu oda adı kullanılamaz", "This room name can't be used")
    taken_f = {fold(t) for t in taken}
    if fold(clean) not in taken_f:
        return clean, None
    for i in range(2, 100):
        cand = f"{clean} {i}"
        if len(cand) <= ROOM_NAME_MAX + 3 and fold(cand) not in taken_f:
            return cand, None
    return None, ("Bu adla çok fazla oda var", "Too many rooms have this name")


class Registry:
    def __init__(self):
        self.rooms = {}
        self.next_code = 0

    def list(self, only_open):
        out = []
        for r in self.rooms.values():
            full = len(r["players"]) >= r["max_players"] and len(r["watchers"]) >= SPECTATOR_SLOTS
            if full or (only_open and r["password"]):
                continue
            out.append({"code": r["code"], "name": r["name"], "players": len(r["players"]),
                        "max_players": r["max_players"], "spectators": len(r["watchers"]),
                        "locked": bool(r["password"]), "in_match": r["in_match"], "map_idx": r["map_idx"]})
        return out

    def create(self, host, host_name, name, max_players, password):
        self.leave(host)
        wanted = name if name.strip() else f"{host_name.strip()} Odası"
        clean, err = check_room_name(wanted, [r["name"] for r in self.rooms.values()])
        if err:
            return None, err
        self.next_code = (self.next_code + 1) % 100000
        code = f"R{self.next_code:05d}"
        self.rooms[code] = {"code": code, "name": clean, "host": host,
                            "max_players": max(MIN_ROOM_PLAYERS, min(MAX_ROOM_PLAYERS, int(max_players))),
                            "password": password or None, "map_idx": 0, "in_match": False,
                            "players": [host], "watchers": []}
        return code, None

    def join(self, who, code, password, watch):
        self.leave(who)
        r = self.rooms.get(code)
        if not r:
            return None, ("Oda bulunamadı", "Room not found")
        if r["password"] and r["password"] != password:
            return None, ("Şifre yanlış", "Wrong password")
        if not watch and len(r["players"]) < r["max_players"]:
            r["players"].append(who)
            return "player", None
        if len(r["watchers"]) < SPECTATOR_SLOTS:
            r["watchers"].append(who)
            return "watcher", None
        return None, ("Oda dolu", "Room is full")

    def leave(self, who):
        for code in list(self.rooms):
            r = self.rooms[code]
            r["players"] = [c for c in r["players"] if c != who]
            r["watchers"] = [c for c in r["watchers"] if c != who]
            if r["host"] == who and (r["players"] or r["watchers"]):
                r["host"] = (r["players"] or r["watchers"])[0]
            if not r["players"] and not r["watchers"]:
                del self.rooms[code]

    def set_map(self, who, map_idx):
        for r in self.rooms.values():
            if who in r["players"] or who in r["watchers"]:
                if r["host"] != who:
                    return False
                r["map_idx"] = int(map_idx)
                return True
        return False


def err(e):
    return {"ok": False, "err_tr": e[0], "err_en": e[1]}


def handle(reg, cid, state, msg):
    op = msg.get("op", "")
    s = lambda k: str(msg.get(k, "") or "")
    if op == "hello":
        n = "".join(c for c in s("name") if unicodedata.category(c)[0] != "C")[:20]
        state["name"] = n if n.strip() else f"Player{cid}"
        return {"ok": True, "id": cid}
    if op == "list":
        return {"ok": True, "rooms": reg.list(bool(msg.get("only_open")))}
    if op == "create":
        code, e = reg.create(cid, state["name"], s("name"), msg.get("max_players", 4) or 4, s("password"))
        return err(e) if e else {"ok": True, "code": code, "name": reg.rooms[code]["name"]}
    if op == "join":
        seat, e = reg.join(cid, s("code"), s("password"), bool(msg.get("watch")))
        return err(e) if e else {"ok": True, "seat": seat}
    if op == "map":
        ok = reg.set_map(cid, msg.get("map_idx", 0) or 0)
        return {"ok": True} if ok else err(("Haritayı oda sahibi seçer", "Only the host picks the map"))
    if op == "leave":
        reg.leave(cid)
        return {"ok": True}
    return err(("Bilinmeyen istek", "Unknown request"))


async def serve(host, port):
    reg = Registry()
    counter = {"next": 0, "live": 0}

    async def client(reader, writer):
        if counter["live"] >= 512:
            writer.close()
            return
        counter["live"] += 1
        counter["next"] += 1
        cid = counter["next"]
        state = {"name": f"Player{cid}"}
        try:
            while True:
                try:
                    line = await asyncio.wait_for(reader.readline(), timeout=120)
                except (asyncio.TimeoutError, ValueError):
                    break
                if not line or len(line) > 4096:
                    break
                try:
                    reply = handle(reg, cid, state, json.loads(line))
                except (ValueError, TypeError, AttributeError):
                    reply = err(("Bozuk mesaj", "Bad message"))
                writer.write((json.dumps(reply, ensure_ascii=False) + "\n").encode())
                await writer.drain()
        except (ConnectionError, OSError):
            pass
        finally:
            reg.leave(cid)
            counter["live"] -= 1
            writer.close()

    srv = await asyncio.start_server(client, host, port, limit=4096)
    print(f"The Disaster oda sunucusu {host}:{port} üzerinde açık", flush=True)
    async with srv:
        await srv.serve_forever()


# ---------------------------------------------------------------- kurulum araçları

def sh(cmd):
    r = subprocess.run(cmd, shell=True, capture_output=True, text=True)
    return r.returncode, (r.stdout + r.stderr).strip()


def ask(q):
    try:
        return input(q + " [e/h] ").strip().lower() in ("e", "evet", "y", "yes")
    except EOFError:
        return False


def listeners():
    """port -> program adları (ss -tlnp)."""
    code, out = sh("ss -Htlnp")
    found = {}
    if code:
        print("  Uyarı: 'ss' çalışmadı, portlar okunamadı (apt install iproute2). Kurulum güvenli olsun diye durdu.")
        sys.exit(1)
    for line in out.splitlines():
        parts = line.split()
        if len(parts) < 4:
            continue
        port = parts[3].rsplit(":", 1)[-1]
        procs = re.findall(r'"([^"]+)"', line)
        found.setdefault(port, set()).update(procs or ["?"])
    return found


def nginx_running():
    return shutil.which("nginx") is not None and sh("systemctl is-active nginx")[1] == "active"


def kontrol():
    print("== The Disaster: kontrol (hiçbir şey değişmez) ==")
    ls = listeners()
    for p in ("80", "443", str(PORT)):
        who = ", ".join(sorted(ls.get(p, []))) or "boş"
        print(f"  Port {p:>5}: {who}")
    print(f"  nginx: {'kurulu' if shutil.which('nginx') else 'yok'}{', çalışıyor' if nginx_running() else ''}")
    if os.path.isdir("/etc/nginx/sites-enabled"):
        for f in sorted(os.listdir("/etc/nginx/sites-enabled")):
            print(f"    açık site: {f}")
    try:
        ip = socket.gethostbyname(DOMAIN)
        print(f"  {DOMAIN} -> {ip} {'(doğru)' if ip == SERVER_IP else '(bu sunucu değil!)'}")
    except OSError:
        print(f"  {DOMAIN}: DNS kaydı yok. Alan adı panelinde A kaydı ekle: {DOMAIN} -> {SERVER_IP}")
    if str(PORT) in ls:
        print(f"  Uyarı: {PORT} dolu. Oda sunucusu için başka port seçmemiz gerekir.")
    for p in ("80", "443"):
        progs = ls.get(p, set())
        if progs and not any("nginx" in x for x in progs):
            print(f"  Uyarı: {p} portunu nginx dışında bir program kullanıyor ({', '.join(sorted(progs))}). Web kurulumu bu portlara dokunmaz.")
    return ls


def kur_web(ls):
    print("\n== 1/2 Web sayfaları ==")
    p80 = ls.get("80", set())
    if p80 and not any("nginx" in x for x in p80):
        print(f"  80 portu nginx'te değil ({', '.join(sorted(p80))}). Web kısmını atlıyorum; bunu bana yaz.")
        return
    if not shutil.which("nginx"):
        if p80:
            print("  nginx bulunamadı ama 80 dolu. Atlıyorum.")
            return
        if not ask("  nginx kurulu değil ve 80 boş. nginx kurulsun mu (apt install nginx)?"):
            return
        code, out = sh("apt-get update -q && DEBIAN_FRONTEND=noninteractive apt-get install -y -q nginx")
        if code:
            print("  nginx kurulamadı:\n" + out[-800:])
            return
    if not ask(f"  Sayfalar {WEB_DIR} klasörüne indirilsin ve yalnızca {DOMAIN} için nginx sitesi eklensin mi?"):
        return
    os.makedirs(WEB_DIR, exist_ok=True)
    for f in WEB_FILES:
        with urllib.request.urlopen(RAW + f, timeout=30) as r, open(os.path.join(WEB_DIR, f), "wb") as o:
            o.write(r.read())
    print(f"  {len(WEB_FILES)} dosya indirildi.")
    conf = f"""# The Disaster web sayfaları ({DOMAIN}). Diğer sitelere dokunmaz.
server {{
    listen 80;
    listen [::]:80;
    server_name {DOMAIN};
    root {WEB_DIR};
    index index.html;
    location / {{ try_files $uri $uri.html $uri/ =404; }}
    add_header X-Content-Type-Options nosniff always;
}}
"""
    existed = os.path.exists(SITE_AVAIL)
    old = open(SITE_AVAIL).read() if existed else None
    with open(SITE_AVAIL, "w") as o:
        o.write(conf)
    if not os.path.exists(SITE_ENABLED):
        os.symlink(SITE_AVAIL, SITE_ENABLED)
    code, out = sh("nginx -t")
    if code:
        print("  nginx ayarı hata verdi, geri alıyorum (diğer siteler etkilenmedi):\n" + out)
        if old is None:
            os.remove(SITE_AVAIL)
            if os.path.islink(SITE_ENABLED):
                os.remove(SITE_ENABLED)
        else:
            open(SITE_AVAIL, "w").write(old)
        return
    sh("systemctl reload nginx")
    print(f"  Hazır: http://{DOMAIN}/")
    p443 = ls.get("443", set())
    if p443 and not any("nginx" in x for x in p443):
        print(f"  443 portu {', '.join(sorted(p443))} programında. HTTPS sertifikasını atlıyorum; bunu bana yaz.")
        return
    if ask(f"  HTTPS için Let's Encrypt sertifikası alınsın mı (certbot, {DOMAIN} DNS'i bu sunucuyu göstermeli)?"):
        if not shutil.which("certbot"):
            sh("DEBIAN_FRONTEND=noninteractive apt-get install -y -q certbot python3-certbot-nginx")
        code, out = sh(f"certbot --nginx -d {DOMAIN} --non-interactive --agree-tos --register-unsafely-without-email --redirect")
        print("  " + ("Sertifika alındı: https://" + DOMAIN + "/" if code == 0 else "Sertifika alınamadı:\n" + out[-800:]))


def kur_oda(ls):
    print("\n== 2/2 Oda sunucusu (kapalı kurulur) ==")
    if str(PORT) in ls:
        print(f"  {PORT} portu dolu ({', '.join(sorted(ls[str(PORT)]))}). Atlıyorum; bunu bana yaz.")
        return
    if not ask(f"  Oda sunucusu {OPT_DIR} klasörüne ve systemd'ye kapalı olarak kurulsun mu?"):
        return
    try:
        pwd.getpwnam("disaster")
    except KeyError:
        sh("useradd --system --home-dir /opt/disaster --shell /usr/sbin/nologin disaster")
    os.makedirs(OPT_DIR, exist_ok=True)
    shutil.copy(os.path.abspath(__file__), os.path.join(OPT_DIR, "Disaster_Server.py"))
    unit = f"""[Unit]
Description=The Disaster room server
After=network-online.target

[Service]
User=disaster
ExecStart=/usr/bin/python3 {OPT_DIR}/Disaster_Server.py sunucu
Restart=on-failure
RestartSec=3
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true

[Install]
WantedBy=multi-user.target
"""
    with open(UNIT, "w") as o:
        o.write(unit)
    sh("systemctl daemon-reload")
    print("  Kuruldu, başlatılmadı. Deneme: python3 Disaster_Server.py calistir")


def durum():
    print(f"  Web klasörü: {'var' if os.path.isdir(WEB_DIR) else 'yok'}")
    print(f"  nginx sitesi: {'açık' if os.path.exists(SITE_ENABLED) else 'yok'}")
    print(f"  Oda sunucusu: {sh('systemctl is-active disaster-server')[1]} / açılışta: {sh('systemctl is-enabled disaster-server')[1]}")
    who = ", ".join(sorted(listeners().get(str(PORT), []))) or "kapalı"
    print(f"  Port {PORT}: {who}")


def canli():
    if not ask(f"  Oda sunucusu açılışta başlasın ve {PORT}/tcp dışarıya açılsın mı?"):
        return
    print("  " + sh("systemctl enable --now disaster-server")[1])
    if shutil.which("ufw") and "active" in sh("ufw status")[1]:
        print("  " + sh(f"ufw allow {PORT}/tcp")[1])
    durum()


def main():
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "sunucu":
        asyncio.run(serve("0.0.0.0", PORT))
    elif cmd == "calistir":
        try:
            asyncio.run(serve("127.0.0.1", PORT))
        except KeyboardInterrupt:
            print("\nKapandı.")
    elif cmd in ("kontrol", "kur", "durum", "canli"):
        if os.geteuid() != 0 and cmd != "kontrol":
            sys.exit("root olarak çalıştır.")
        if cmd == "kontrol":
            kontrol()
        elif cmd == "kur":
            ls = kontrol()
            kur_web(ls)
            kur_oda(ls)
            print("\nBitti. Durum: python3 Disaster_Server.py durum")
        elif cmd == "durum":
            durum()
        else:
            canli()
    else:
        print(__doc__)


if __name__ == "__main__":
    main()
