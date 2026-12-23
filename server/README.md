# The Disaster sunucu kurulumu (77.216.133.227)

En kolay yol: `Disaster_Server.py` (yalnızca Python, Rust gerekmez). Önce `kontrol` (hiçbir şeyi değiştirmez), sonra `kur` (her adımda sorar):

```sh
curl -fsSL -o Disaster_Server.py https://raw.githubusercontent.com/veilxastral/Disaster.xy/main/server/Disaster_Server.py
python3 Disaster_Server.py kontrol
python3 Disaster_Server.py kur
```

Aşağıdaki el ile kurulum aynı şeyi adım adım yapar.

İki parça var. İkisi de diğer projelere dokunmaz:

| Parça | Nerede | Port |
|---|---|---|
| Web sayfaları | `/var/www/disaster`, yalnızca `disaster.eaquel.blahaj.tr` adı | 80/443 (mevcut nginx'i paylaşır, yeni port yok) |
| Oda sunucusu | `/opt/disaster`, `disaster` kullanıcısı, systemd `disaster-server` | TCP **7777** |

Oda sunucusu **henüz canlı değil**; oyun şimdilik ona bağlanmıyor.

## 0. Kontrol (hiçbir şeyi değiştirmez)

Telefondan Termux: `ssh root@77.216.133.227`

```sh
ss -tlnp | grep -E ':(80|443|7777)\b'   # 7777 boş olmalı
nginx -v                                 # web sunucusu nginx mi?
```

7777 doluysa söyle, başka port seçeriz (`DISASTER_BIND` ile değişir).

## 1. DNS

Alan adı panelinde: `disaster.eaquel.blahaj.tr` için A kaydı → `77.216.133.227`.

## 2. Web sayfaları

```sh
apt install -y git
git clone https://github.com/veilxastral/Disaster.xy.git /root/Disaster.xy
mkdir -p /var/www/disaster
cp -r /root/Disaster.xy/web/public/. /var/www/disaster/
cp /root/Disaster.xy/server/nginx-disaster.conf /etc/nginx/sites-available/disaster
ln -s /etc/nginx/sites-available/disaster /etc/nginx/sites-enabled/disaster
nginx -t && systemctl reload nginx
apt install -y certbot python3-certbot-nginx
certbot --nginx -d disaster.eaquel.blahaj.tr
```

`nginx -t` hata verirse `reload` yapma; diğer siteler etkilenmesin.

Sayfaları güncellemek: `cd /root/Disaster.xy && git pull && cp -r web/public/. /var/www/disaster/`

## 3. Oda sunucusu (derle, kur, şimdilik başlatma)

```sh
apt install -y build-essential curl
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
. "$HOME/.cargo/env"
cd /root/Disaster.xy && cargo build --release -p disaster-server
useradd --system --home /opt/disaster --shell /usr/sbin/nologin disaster
mkdir -p /opt/disaster && cp target/release/disaster-server /opt/disaster/
cp server/disaster-server.service /etc/systemd/system/
systemctl daemon-reload
```

Canlıya alınacağı gün (şimdi değil):

```sh
ufw allow 7777/tcp
systemctl enable --now disaster-server
```

## Oda sunucusunun yaptığı

- Oda listesi: dolu odaları göstermez, istenirse şifreli odaları gizler.
- Oda adını sunucu kontrol eder; boşsa "<oyuncu adı> Odası".
- Oda başına 2–8 oyuncu ve her zaman 2 izleyici yeri.
- Haritayı oda sahibi oda içinde seçer.

İletişim biçimi: her satır bir JSON mesajı (TCP 7777), ayrıntılar `crates/disaster-server/src/main.rs` başında.
