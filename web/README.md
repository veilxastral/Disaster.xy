# The Disaster web sayfaları

Google Cloud "Branding" alanları için ana sayfa, gizlilik politikası ve kullanım şartları.
Firebase Hosting'e (`the-disaster-eaquel.firebaseapp.com`, zaten yetkili alan) yüklenmek için hazır.

Yükleme (Termux):

```sh
npm install -g firebase-tools
firebase login --no-localhost
cd web && firebase deploy --only hosting
```

Yüklenince adresler:
- Ana sayfa: https://the-disaster-eaquel.firebaseapp.com/
- Gizlilik: https://the-disaster-eaquel.firebaseapp.com/privacy
- Şartlar: https://the-disaster-eaquel.firebaseapp.com/terms

Logo (120x120): `public/logo_120.png`.
Sayfalardaki "[iletişim e-postası eklenecek]" yerine destek e-postası yazılmalı.
