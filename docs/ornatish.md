# Registr'ni örnatiş

[Русский](ornatish.ru.md)

Ikki xil örnatiş bor:

- **İş joyi**: oynali dastur `registr-studio` va buyruq dasturi `registr`. Windows va Linux. macOS uçun paket hali yöq, dastur manba koddan yiğiladi.
- **Server**: `registr http`, konfiguratsiyaning HTTP-servislari. Oynasi yöq. Linux'da xizmat yoki konteyner bölib işlaydi.

Registr hali prototip: haqiqiy hisobni unda yuritmang. `example.ru` örniga öz nomingizni yozing.

## 1. İş joyi

Fayllar [relizlar sahifasida](https://github.com/adxamjon97/registr/releases). Avval faylni tekşiring:

```sh
sha256sum --ignore-missing -c SHA256SUMS
```

| Tizim | Fayl | Qanday örnatiladi |
|---|---|---|
| Windows 10, 11 (x64) | `registr-…-setup.exe` | Oçing. Administrator huquqi kerak emas |
| Windows, örnatmasdan | `registr-…-windows-….zip` | Papkaga yoyib, `registr-studio.exe` ni oçing |
| Debian 12+, Ubuntu 22.04+ | `registr_…_amd64.deb` | `sudo apt install ./registr_….deb` |
| Fedora, openSUSE | `registr-….x86_64.rpm` | `sudo dnf install ./registr-….rpm` yoki `sudo zypper install --allow-unsigned-rpm ./registr-….rpm` |
| Boşqa Linux (glibc 2.35+) | `registr-…-linux-….tar.gz` | Yoyib, `./registr-studio` ni oçing |

Dasturlar imzolanmagan. Windows ogohlantirsa: «Подробнее», keyin «Выполнить в любом случае».

Manbadan yiğiş ([Rust](https://rustup.rs) kerak):

```sh
cargo build --release --features postgres        # target/release/registr
cd studio && cargo build --release               # oyna
```

Tayyor dasturdan paket yasaş: `packaging/make.sh linux x86_64 0.2.2 target/release studio/target/release`. Natija `dist/` da.

## 2. Linux serveri (systemd)

systemd 247 yoki yangisi kerak: Debian 12+, Ubuntu 22.04+, Fedora.

Dasturni paket bilan örnating. Serverga oyna kerak bölmasa, `.tar.gz` arxividagi `registr` ni `/usr/bin/` ga qöying. Sozlama fayllari `deploy/` papkasida, u har paket içida ham bor (`/usr/share/doc/registr/deploy`).

```sh
sudo useradd --system --home-dir /var/lib/registr --shell /usr/sbin/nologin registr
sudo install -d -o registr -g registr -m 750 /var/lib/registr
sudo install -d -m 750 -g registr /etc/registr
sudo install -m 640 -g registr deploy/systemd/registr.env /etc/registr/
sudo cp deploy/systemd/registr*.service deploy/systemd/registr*.timer /etc/systemd/system/
sudo install -m 755 deploy/registr-backup.sh /usr/local/bin/registr-backup
```

Konfiguratsiyani (XML çiqarma) `/srv/registr/conf` ga köçiring. `/etc/registr/registr.env` ni özgartiring.

Parollar alohida fayllarda turadi, ularni faqat root öqiydi:

```sh
sudo install -m 600 /dev/null /etc/registr/password
sudo install -m 600 /dev/null /etc/registr/pg-password
sudo nano /etc/registr/password          # baza foydalanuvçisining paroli, bir qator
```

`pg-password` faqat PostgreSQL uçun. SQLite bölsa, boş qolaversin.

Birinçi foydalanuvçini qöşing va xizmatni yoqing. Nomi `REGISTR_USER` bilan, paroli `/etc/registr/password` bilan bir xil bölsin:

```sh
sudo -u registr registr user /srv/registr/conf /var/lib/registr/registr.db Администратор Администратор
sudo systemctl daemon-reload
sudo systemctl enable --now registr registr-backup.timer
registr health && systemctl status registr
```

Bilib qöying:

- Foydalanuvçisi yöq baza faqat şu kompyuterga oçiq. Proksi orqali kelganlarga 403 javob qaytadi.
- `systemctl stop` qabul qilingan sörovlarni oxiriga yetkazadi (`REGISTR_HTTP_STOP`, 20 soniya).
- Jurnal: `journalctl -u registr`.
- Reglament vazifalari alohida dastur: `registr jobs <konfiguratsiya> <baza>`.

## 3. Nginx va HTTPS

`registr http` sertifikatsiz şifrlamaydi. Taşqariga ikki yöl bilan oçing: nginx, Caddy, Apache yoki IIS orqali (şu bölim), yoki Registr'ning öz HTTPS i bilan:

```sh
REGISTR_HTTP_CERT=/etc/registr/fullchain.pem REGISTR_HTTP_KEY=/etc/registr/privkey.pem registr http conf registr.db 0.0.0.0:8443
```

Sertifikat yangilansa, server uni bir daqiqa içida özi oladi. Şifrsiz kelgan taşqi sörov `https` ga yönaltiriladi, şu kompyuterdagi dasturlar esa şifrsiz ham kira oladi. Sörovlar sonini çeklaş va bir neça sayt kerak bölsa, nginx yaxşiroq.

Tayyor fayl: konfiguratorda «Veb-serverga çiqariş» oynasi yoki `registr publish nginx lavka.example.ru 8080` (`apache`, `caddy`, `iis` ham).

```sh
sudo apt install nginx certbot
sudo mkdir -p /var/www/acme
sudo systemctl stop nginx
sudo certbot certonly --standalone -d example.ru       # sertifikat
sudo sed 's/example\.ru/SIZNING-NOM/g' deploy/nginx/registr.conf | sudo tee /etc/nginx/conf.d/registr.conf > /dev/null
sudo nginx -t && sudo systemctl start nginx
curl -u Администратор https://example.ru/hs/stock/version
```

`SIZNING-NOM` örniga öz nomingizni yozing, certbot'da ham. Sertifikat özi yangilanişi uçun: `/etc/letsencrypt/renewal/example.ru.conf` da `authenticator = webroot` va `webroot_path = /var/www/acme` qiling, `sudo certbot renew --dry-run` bilan tekşiring. Yangi sertifikatni nginx qayta öqişi uçun `--deploy-hook "systemctl reload nginx"` qöşing.

Fayl nima qiladi: faqat `/hs/` manzillarini ötkazadi, HSTS qöyadi, bir manzildan soniyasiga 20 sörov, sörov hajmi 64 MB. Hajmni özgartirsangiz, `client_max_body_size` va `REGISTR_HTTP_BODY` ni birga özgartiring.

Serverda IPv6 öçirilgan bölsa, `listen [::]` qatorlarini oling.

Proksi manzili `REGISTR_HTTP_PROXY` da turişi şart (şu kompyuterda: `127.0.0.1,::1`). Aks holda Registr `X-Forwarded-For` va `X-Forwarded-Proto` ga işonmaydi va `БазовыйURL` `http://` bilan boşlanadi.

Nginx örniga Caddy: `deploy/Caddyfile`. U sertifikatni özi oladi, lekin sörovlar sonini çeklamaydi.

Apache: `deploy/apache/registr.conf`, tepasidagi buyruqlar bilan. gRPC uçun `proxy_http2` moduli kerak. Sörovlar sonini çeklamaydi.

IIS: `deploy/iis/web.config` (URL Rewrite va ARR). **Bu fayl hali işga tuşirib sinalmagan.** IIS orqali oddiy gRPC ötmaydi, çünki ARR dastur bilan HTTP/1.1 da gaplaşadi. Örniga şu xizmatning özini Connect protokoli bilan çaqiring: `POST /hs/<ildiz URL>/<metod>`, `Content-Type: application/json`.

gRPC HTTP bilan bitta portda işlaydi, manzili `/<paket>.<Servis>/<Metod>`. Nginx'da unga alohida `upstream` şart: HTTP/1.1 uluşlari aralaşsa, 502 çiqadi (faylda şunday qilingan).

Sinov, 2026-12-31, HTTPS bilan (nginx 1.30, Caddy 2, Apache 2.4; konteyner `registr:small`):

| Tekşiruv | Özi | nginx | Caddy | Apache |
| --- | --- | --- | --- | --- |
| HTTP-servis | 200 | 200 | 200 | 200 |
| Parolsiz yoki xato parol | 401 | 401 | 401 | 401 |
| Mijoz yozgan soxta `X-Forwarded-For` | - | taşlanadi | taşlanadi | taşlanadi |
| 64 MB dan katta sörov | 413 | 413 | 413 | 413, HTTP/2 da 502 |
| gRPC: javob, xato, 1000 xabarli oqim | işlaydi | işlaydi | işlaydi | işlaydi |
| Connect (JSON) | işlaydi | işlaydi | işlaydi | işlaydi |

### Brauzer va telefonda işlaş

Dastur oynasi brauzerda oçiladi: Windows, Linux, macOS, Android, iPhone. Qurilmaga heç narsa örnatilmaydi, hisob serverda qilinadi.

```sh
registr-studio --serve /srv/registr/conf /var/lib/registr/registr.db        # http://127.0.0.1:8088, faqat şu kompyuter
```

Boşqa qurilmalar uçun HTTPS kerak, ikki yöli bor:

1. Registr'ning özi: `REGISTR_HTTP_CERT=… REGISTR_HTTP_KEY=… registr-studio --serve <konfiguratsiya> <baza> 0.0.0.0:8443`.
2. Nginx orqali: `deploy/nginx/registr-window.conf`. Unga alohida nom bering, masalan `app.example.ru`.

Bilib qöying:

- Foydalanuvçisi yöq bazaga boşqa kompyuterdan kirib bölmaydi. Avval foydalanuvçi qöşing: `registr user …`.
- Har oynaga serverda bitta jarayon tuşadi. Köpi bilan 64 oyna oçiladi.
- Aloqa uzilsa yoki telefon uxlab qolsa, oyna 10 daqiqa kutadi va yozilmagan matn joyida turadi.
- Ekran 600 nuqtadan tor bölsa, telefon körinişi oçiladi: bölimlar pastda, jadval qatorlari karta bölib turadi.
- Telefonda «Ekranga qöşiş» tanlansa, Registr ilova kabi alohida oynada oçiladi.
- Konfigurator brauzerda oçilmaydi, u Linux, Windows va macOS uçun.
- Konfiguratorda «Ещё» → «Telefon uçun yiğiş»: serverni işga tuşiradi, manzilni QR kod qilib körsatadi va öz nomingizdagi APK ni yiğadi. APK imzosining kaliti `~/.config/registr/android/` da qoladi, nusxasini saqlang: kalitsiz ilovani yangilab bölmaydi.
- Brauzer yangi bölsin: Chrome va Edge 103, Firefox 113, Safari 16.4 yoki undan keyingi.

## 4. Konteyner

Bitta konteyner, baza SQLite:

```sh
docker build -t registr .
docker volume create registr
docker run --rm -it -v registr:/data -v "$PWD/examples/savdo:/conf:ro" registr user /conf /data/registr.db Администратор Администратор
read -rs REGISTR_PASSWORD && export REGISTR_PASSWORD
docker run -d --name registr --restart unless-stopped --read-only --tmpfs /tmp --cap-drop ALL \
  -p 127.0.0.1:8080:8080 -e REGISTR_USER=Администратор -e REGISTR_PASSWORD -e REGISTR_HTTP_PROXY=172.17.0.1 \
  -v registr:/data -v "$PWD/examples/savdo:/conf:ro" registr
docker exec registr registr health
```

Şu kompyuterdagi nginx'dan kelgan sörovni konteyner `172.17.0.1` manzilidan köradi, şuning uçun `REGISTR_HTTP_PROXY` da şu manzil turadi.

Docker tarmoğining manzili boşqa bölişi mumkin, tekşiring: `docker network inspect bridge -f '{{(index .IPAM.Config 0).Gateway}}'`.

### Kiçik obraz

`Dockerfile.small`: içida faqat bitta dastur, sertifikatlar va huquqsiz foydalanuvçi (10001). Qobiq va paketlar yöq. Işlatilişi yuqoridagi bilan bir xil, faqat nomi `registr:small`.

```sh
docker build -t registr:small -f Dockerfile.small .
docker build -t registr:alpine -f Dockerfile.small --target alpine .   # içida qobiq kerak bölsa; oldin ready/amd64/registr ni tayyorlang
```

| Obraz | Diskda | Yuklab olişda | Bir sörovga protsessor | Eng köp xotira |
| --- | --- | --- | --- | --- |
| `registr:small` (böş asos) | 39 MB | 18 MB | 209-236 mks | 67 MB |
| `registr:alpine` | 48 MB | 22 MB | öşa dastur | öşa dastur |
| `Dockerfile` (Debian) | 125 MB | 48 MB | 190-194 mks | 27 MB |

Ölçov: 8 ta uluş, 9 soniyadan ikki marta, `examples/savdo`, amd64, SQLite. Uçala dastur konteynersiz, oddiy jarayon sifatida ölçandi. Kiçik obrazda xotirani mimalloc beradi: musl ning öziniki bilan bir sörovga 582-596 mks ketardi. arm64 sinalmagan.

Registr + PostgreSQL + nginx birga: `compose.yaml`. Taşqariga faqat nginx çiqadi (80 va 443).

```sh
cp .env.example .env                                   # nom, sertifikat, konfiguratsiya
mkdir -m 700 secrets
openssl rand -hex 24 > secrets/pg_password
nano secrets/registr_password                          # parolni özingiz öylab toping
chmod 444 secrets/*
docker compose build
docker compose run --rm -e REGISTR_NEW_PASSWORD_FILE=/run/secrets/registr_password registr \
  user /conf postgres://registr@postgres/registr Администратор Администратор
docker compose up -d
docker compose ps
```

- Sertifikat `REGISTR_CERTS` papkasida turadi: `live/<nom>/fullchain.pem` va `privkey.pem`.
- Parollar `.env` da emas, `secrets/` da. Bu papka gitga tuşmaydi.
- PostgreSQL bilan boğlaniş şifrlanmaydi, şuning uçun u içki tarmoqda turadi.

Kubernetes: `deploy/kubernetes/registr.yaml`. Nusxa faqat bitta: SQLite faylga bitta dastur yozadi.

## 5. Windows'da server

`zip` ni `C:\Registr` ga yoying. PowerShell'ni administrator bölib oçing:

```powershell
mkdir C:\ProgramData\Registr
C:\Registr\registr.exe user C:\Registr\conf C:\ProgramData\Registr\registr.db Администратор Администратор
powershell -ExecutionPolicy Bypass -File C:\Registr\deploy\windows\registr-task.ps1 -Program C:\Registr\registr.exe -Conf C:\Registr\conf -Base C:\ProgramData\Registr\registr.db -User Администратор
```

Skript rejalaştiruvçida vazifa yaratadi: dastur Windows bilan birga boşlanadi. `registr.exe` Windows xizmati emas, `sc create` bilan işlamaydi. Taşqariga Caddy yoki IIS (`deploy/iis/web.config`, hali sinalmagan) orqali oçing.

Skript parolni söraydi: `registr user` da yozgan parolingizni kiriting.

## 6. Zaxira nusxa

SQLite. Nusxa olganda iş töxtamaydi, nusxa darrov tekşiriladi:

```sh
registr backup  /var/lib/registr/registr.db nusxa.db
registr check   nusxa.db
registr restore nusxa.db /var/lib/registr/registr.db       # avval serverni töxtating
```

Yangi versiya bazani birinçi oçganda yonida `<baza>.до-<versiya>-<vaqt>.db` nusxasini özi yaratadi va oxirgi uçtasini saqlaydi. PostgreSQL uçun nusxani `pg_dump` bilan özingiz oling. Jami summalar yozuvlarga mos ekanini `registr check <konfiguratsiya> <baza>` körsatadi, `--repair` notöğri jamilarni qayta hisoblaydi.

Buyruqlarni baza egasi nomidan bering: `sudo -u registr registr …`.

PostgreSQL:

```sh
pg_dump --format=custom --no-owner --file=nusxa.dump postgres://registr@127.0.0.1/registr
pg_restore --clean --if-exists --no-owner -d postgres://registr@127.0.0.1/registr nusxa.dump
```

Compose içida:

```sh
docker compose exec -T postgres sh -c 'PGPASSWORD=$(cat /run/secrets/pg_password) pg_dump -Fc -U registr registr' > nusxa.dump
```

Har keçalik nusxa: `registr-backup.timer`, har kuni 02:30 da. Papkasi va muddati `registr.env` da (`REGISTR_BACKUP_DIR`, `REGISTR_BACKUP_DAYS`). Tekşiriş: `sudo systemctl start registr-backup && journalctl -u registr-backup`.

Nusxani boşqa kompyuterga ham köçiring. Oyda bir marta nusxani boşqa joyda tiklab köring.

## 7. Yangilaş

**İş joyi özi yangilanadi.** Registr kuniga bir marta yangi versiyani qidiradi, işga xalaqit bermay yuklaydi va imzosini tekşiradi. Oxirgi oyna yopilganda yangi versiya örnatiladi. Agar u oynasini oça olmasa, oldingi versiya özi qaytadi. Tanlovlar: bazalar röyxatida «…», keyin «Dastur yangilanişi». U yerda oldingi versiyaga qaytiş ham bor.

Saytdan olingan dastur yangilanişni `https://ochiqregistr.uz/updates` dan oladi. Boşqa manba kerak bölsa, şu sahifada körsating: `https://…` manzili yoki kompaniyangizning umumiy papkasi, va reliz çiqaruvçining oçiq kaliti. Boşqa kalit bilan imzolangan versiya örnatilmaydi. Papkani tayyorlaş 10-bölimda.

Yangi versiya bilan oçilgan bazani eski versiya oçmasligi mumkin: u buni aytadi va bazaga tegmaydi. Bunday holda baza yonidagi `<baza>.до-<versiya>-<vaqt>.db` nusxasi yordam beradi.

**Server va qölda örnatiş:**

1. Zaxira nusxa oling.
2. [Özgarişlar](../CHANGELOG.md) ni öqing.
3. Yangi faylni örnating:
   - `.deb`, `.rpm`: yangi paketni xuddi şunday örnating, keyin `sudo systemctl restart registr`.
   - Windows: yangi örnatuvçini oçing. Bazalar joyida qoladi.
   - Konteyner: `git pull`, keyin `docker compose build --pull && docker compose up -d`.
4. `registr health` bilan tekşiring.

Yangi versiya yoqmasa: eski dasturni qaytaring va bazani nusxadan tiklang.

PostgreSQL'ning katta versiyasini (18 dan 19 ga) faqat raqamni almaştirib yangilab bölmaydi: avval `pg_dump`, keyin boş bazaga `pg_restore`.

## 8. Özgaruvçilar

| Nomi | Nima | Standart |
|---|---|---|
| `REGISTR_USER` | Bazani oçadigan foydalanuvçi | |
| `REGISTR_PASSWORD`, `…_FILE` | Uning paroli yoki parol turgan fayl | |
| `REGISTR_NEW_PASSWORD`, `…_FILE` | `registr user` uçun yangi parol | |
| `REGISTR_PG_PASSWORD`, `…_FILE` | PostgreSQL paroli, manzilda yozilmagan bölsa | |
| `REGISTR_HTTP_PROXY` | İşonçli proksilar manzili, vergul bilan | yöq |
| `REGISTR_HTTP_CERT`, `REGISTR_HTTP_KEY` | HTTPS uçun sertifikat va kalit, PEM fayllar | yöq |
| `REGISTR_HTTP_ONLY` | Javob beradigan servislarning ildiz URL i, vergul bilan | hammasi |
| `REGISTR_HTTP_GUEST` | Hamma uçun oçiq servis va uning foydalanuvçisi: `cabinet=Кабинет`, vergul bilan. Nomsiz sörovga şu foydalanuvçi huquqi beriladi | yöq |
| `REGISTR_HTTP_WORKERS` | Bir vaqtda işlaydigan seanslar | 4 |
| `REGISTR_HTTP_BODY` | Bitta sörov hajmi, MB | 64 |
| `REGISTR_HTTP_TIME` | Bitta sörov vaqti, soniya | 300 |
| `REGISTR_HTTP_STOP` | Töxtaşda kutiş, soniya | 20 |

## 9. İşlamasa

| Belgi | Sabab |
|---|---|
| 401 | Nom yoki parol xato |
| 403 «no users» | Bazada foydalanuvçi yöq: `registr user` |
| 403 «Access denied» | Rolda HTTP-servisga huquq yöq |
| 404 | Manzil xato. Röyxat server boşlanganda jurnalga yoziladi |
| 429 | Juda köp sörov yoki köp marta xato parol. Biroz kuting |
| 502 | Registr işlamayapti: `systemctl status registr` |
| 503 | Navbat tölgan yoki baza javob bermayapti |
| 504 | Modul `REGISTR_HTTP_TIME` dan uzoq işladi |
| «В конфигурации нет HTTP-сервисов» | Konfiguratsiyada HTTP-servis yöq, server oçadigan narsa yöq |

## 10. Reliz çiqariş (işlab çiquvçilar uçun)

`v1.2.3` tegi GitHub Actions'da hamma paketni yiğadi, `SHA256SUMS` ni yozadi va server obrazini `ghcr.io` ga qöyadi. Kelib çiqişini tekşiriş: `gh attestation verify <fayl> --repo <egasi>/registr`. Jenkins uçun `packaging/Jenkinsfile` bor.

### Yangilanişlar papkasi

```sh
registr sign --new kalit                                          # bir marta; «kalit» faylini heç kimga bermang
registr sign kalit platform registr 1.2.3 <dastur papkasi> reliz  # papkada registr va registr-studio turadi
registr sign --site reliz <sayt yoki umumiy papka>                # har tizim uçun alohida
```

Boşqa tizim uçun `--build windows-x86_64` qöşing. Manzil va kalit dasturning özida bölsin desangiz, uni `REGISTR_UPDATE_ADDRESS` va `REGISTR_UPDATE_KEY` özgaruvçilari bilan yiğing.
