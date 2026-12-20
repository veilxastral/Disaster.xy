# The Disaster sunucu temeli

Bu klasör çevrimiçi odaların sunucu tarafının temelidir. **Henüz canlı değil:** oyun şimdilik bu sunucuya bağlanmıyor.

Sunucu (`crates/disaster-server`) şunları yapar:
- Oda listesi: dolu odaları göstermez, istenirse şifreli odaları gizler.
- Oda kurma: oda adını sunucu kontrol eder. Boş bırakılırsa ad "<oyuncu adı> Odası" olur.
- Oda başına 2–8 oyuncu yeri ve her zaman 2 izleyici yeri. Oyuncu yeri dolunca katılan izleyici olur.
- Haritayı yalnızca oda sahibi, oda içinde seçer. Sahip çıkınca oda sıradakine geçer, boşalan oda kapanır.

Maçların kendisi şimdilik oda sahibinin telefonunda çalışır; maç trafiği sonraki adım.

## Kurulum (77.216.133.227, Ubuntu/Debian varsayıldı)

Telefondan Termux ile bağlan: `ssh root@77.216.133.227`

```sh
apt update && apt install -y build-essential git curl
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
. "$HOME/.cargo/env"
git clone https://github.com/veilxastral/Disaster.xy.git /root/Disaster.xy
cd /root/Disaster.xy && cargo build --release -p disaster-server
useradd --system --home /opt/disaster --shell /usr/sbin/nologin disaster
mkdir -p /opt/disaster && cp target/release/disaster-server /opt/disaster/
cp server/disaster-server.service /etc/systemd/system/
systemctl daemon-reload
```

Depo gizliyse `git clone` için GitHub girişi gerekir.

Canlıya alınacağı gün (şimdi değil):

```sh
ufw allow 7777/tcp
systemctl enable --now disaster-server
```

Güncelleme: `cd /root/Disaster.xy && git pull && cargo build --release -p disaster-server && cp target/release/disaster-server /opt/disaster/ && systemctl restart disaster-server`

## İletişim biçimi

Her satır bir JSON mesajı (TCP 7777). Ayrıntılar `crates/disaster-server/src/main.rs` başında.
