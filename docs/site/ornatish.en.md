# Install Registr

There are two kinds of installation:

- **A workplace**: `registr-studio`, the program with a window, and `registr`, the program of commands. Windows and Linux. There is no package for macOS yet; there the program is built from its source.
- **A server**: `registr http` opens the HTTP services of a configuration. It has no window and runs on Linux as a service or in a container.

Registr is a prototype: do not keep real accounting in it. Write your own name in place of `example.ru`.

## A workplace

The files are on the [page of releases](https://github.com/adxamjon97/registr/releases). Check a file first:

```sh
sha256sum --ignore-missing -c SHA256SUMS
```

| System | File | How to install |
|---|---|---|
| Windows 10, 11 (x64) | `registr-…-setup.exe` | Open it. No administrator rights are needed |
| Windows, portable | `registr-…-windows-….zip` | Unpack and open `registr-studio.exe` |
| Debian 12+, Ubuntu 22.04+ | `registr_…_amd64.deb` | `sudo apt install ./registr_….deb` |
| Fedora, openSUSE | `registr-….x86_64.rpm` | `sudo dnf install ./registr-….rpm` or `sudo zypper install --allow-unsigned-rpm ./registr-….rpm` |
| Other Linux (glibc 2.35+) | `registr-…-linux-….tar.gz` | Unpack and open `./registr-studio` |

The programs are not signed, so Windows warns you the first time.

Build it yourself with [Rust](https://rustup.rs):

```sh
cargo build --release --features postgres        # target/release/registr
cd studio && cargo build --release               # the window
```

## Linux as a server

You need systemd 247 or newer: Debian 12+, Ubuntu 22.04+, Fedora. The files are in `deploy/`; a package keeps them in `/usr/share/doc/registr/deploy`.

```sh
sudo useradd --system --home-dir /var/lib/registr --shell /usr/sbin/nologin registr
sudo install -d -o registr -g registr -m 750 /var/lib/registr
sudo install -d -m 750 -g registr /etc/registr
sudo install -m 640 -g registr deploy/systemd/registr.env /etc/registr/          # change it for yourself
sudo install -m 600 /dev/null /etc/registr/password                              # the password of REGISTR_USER, one line
sudo install -m 600 /dev/null /etc/registr/pg-password                           # stays empty for SQLite
sudo cp deploy/systemd/registr*.service deploy/systemd/registr*.timer /etc/systemd/system/
sudo install -m 755 deploy/registr-backup.sh /usr/local/bin/registr-backup
```

Copy the configuration (the XML dump) to `/srv/registr/conf`. Then add the first user and start the service. The name must be that of `REGISTR_USER`, the password that of `/etc/registr/password`:

```sh
sudo -u registr registr user /srv/registr/conf /var/lib/registr/registr.db Администратор Администратор
sudo systemctl daemon-reload
sudo systemctl enable --now registr registr-backup.timer
registr health && systemctl status registr
```

- A base without users answers only to this computer. Those who come through a proxy get 403.
- `systemctl stop` lets the accepted requests finish (`REGISTR_HTTP_STOP`, 20 seconds).
- The log: `journalctl -u registr`.
- Scheduled jobs are a program of their own: `registr jobs <configuration> <base>`.

## Nginx and HTTPS

Without a certificate `registr http` does not encrypt. Open it to the outside through nginx or Caddy, or give it `REGISTR_HTTP_CERT` and `REGISTR_HTTP_KEY`. Never open the port without HTTPS.

```sh
sudo apt install nginx certbot
sudo mkdir -p /var/www/acme
sudo systemctl stop nginx
sudo certbot certonly --standalone -d example.ru       # the certificate
sudo sed 's/example\.ru/YOUR-NAME/g' deploy/nginx/registr.conf | sudo tee /etc/nginx/conf.d/registr.conf > /dev/null
sudo nginx -t && sudo systemctl start nginx
curl -u Администратор https://example.ru/hs/stock/version
```

- The file lets only `/hs/` through, sets HSTS and limits one address to 20 requests a second.
- A request may have 64 MB. Change `client_max_body_size` and `REGISTR_HTTP_BODY` together.
- If the server has no IPv6, take the lines `listen [::]` away.
- The address of the proxy must be in `REGISTR_HTTP_PROXY`, else Registr does not believe its `X-Forwarded-For`.

Shorter than nginx: `deploy/Caddyfile`. It gets the certificate by itself but does not limit requests.

## A browser and a phone

The window of the program opens in a browser of any device: Windows, Linux, macOS, Android, iPhone. Nothing is installed there, the server does the work.

```sh
registr-studio --serve /srv/registr/conf /var/lib/registr/registr.db        # http://127.0.0.1:8088, only this computer
```

Other devices need HTTPS. There are two ways:

1. Registr itself: `REGISTR_HTTP_CERT=… REGISTR_HTTP_KEY=… registr-studio --serve <configuration> <base> 0.0.0.0:8443`.
2. Nginx with the file `deploy/nginx/registr-window.conf`. Give it a name of its own, `app.example.ru`.

- A base without users does not let anybody in from another computer. Add a user first: `registr user …`.
- Each window is a process on the server, 64 windows at most.
- After a break a window waits for 10 minutes and keeps what was typed.
- A screen narrower than 600 points gets the view of a phone: sections at the bottom, rows of tables as cards.
- «Build for a phone» in the designer starts the server, shows its address as a QR code and makes an APK with a name of your own. The signing key stays in `~/.config/registr/android/`. Keep a copy: without it the app cannot be updated.
- The designer does not open in a browser. It works on Linux, Windows and macOS.
- The browser must be at least Chrome or Edge 103, Firefox 113, Safari 16.4.

## Containers

One container with an SQLite base:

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

Registr, PostgreSQL and nginx together, only nginx is seen from the outside:

```sh
cp .env.example .env                                   # the name, the certificate, the configuration
mkdir -m 700 secrets
openssl rand -hex 24 > secrets/pg_password
nano secrets/registr_password                          # make up a password
chmod 444 secrets/*
docker compose build
docker compose run --rm -e REGISTR_NEW_PASSWORD_FILE=/run/secrets/registr_password registr \
  user /conf postgres://registr@postgres/registr Администратор Администратор
docker compose up -d
```

- The certificate is in the folder `REGISTR_CERTS`: `live/<name>/fullchain.pem` and `privkey.pem`.
- The connection to PostgreSQL is not encrypted, so it stays in the inner network.
- Kubernetes: `deploy/kubernetes/registr.yaml`, exactly one copy: only one program writes to an SQLite file.

## Windows as a server

Unpack the `zip` into `C:\Registr`. Open PowerShell as an administrator:

```powershell
mkdir C:\ProgramData\Registr
C:\Registr\registr.exe user C:\Registr\conf C:\ProgramData\Registr\registr.db Администратор Администратор
powershell -ExecutionPolicy Bypass -File C:\Registr\deploy\windows\registr-task.ps1 -Program C:\Registr\registr.exe -Conf C:\Registr\conf -Base C:\ProgramData\Registr\registr.db -User Администратор
```

The script makes a task of the scheduler that starts with Windows, and asks for the password you gave to `registr user`. `registr.exe` is not a service of Windows. Open it to the outside through IIS or Caddy.

## Copies

A copy of an SQLite base does not stop the work, and it is checked at once:

```sh
sudo -u registr registr backup  /var/lib/registr/registr.db copy.db
sudo -u registr registr check   copy.db
sudo -u registr registr restore copy.db /var/lib/registr/registr.db       # stop the server first
```

The first start of a new release makes a copy beside the base, `<base>.до-<release>-<time>.db`, and keeps the last three. Make the copy of a PostgreSQL base yourself with `pg_dump`. `registr check <configuration> <base>` tells whether the totals agree with the records; `--repair` counts the wrong ones anew.

PostgreSQL:

```sh
pg_dump --format=custom --no-owner --file=copy.dump postgres://registr@127.0.0.1/registr
pg_restore --clean --if-exists --no-owner -d postgres://registr@127.0.0.1/registr copy.dump
```

`registr-backup.timer` makes a copy every night at 02:30. The folder and the number of days are in `registr.env` (`REGISTR_BACKUP_DIR`, `REGISTR_BACKUP_DAYS`).

> Keep copies on another computer as well, and try once a month to restore one somewhere else.

## Update

1. Make a [copy of the base](/install/backup.html).
2. Read [what has changed](/news.html).
3. Install the new version:
   - `.deb`, `.rpm`: install the new package the same way, then `sudo systemctl restart registr`.
   - Windows: open the new installer. The bases stay where they are.
   - Containers: `git pull`, then `docker compose build --pull && docker compose up -d`.
4. Check with `registr health`.

If you do not like the new version, bring back the old program and restore the base from the copy.

> !A large version of PostgreSQL (18 to 19) cannot be updated by changing its number only: `pg_dump` first, then `pg_restore` into an empty base.

## Variables

`registr http` and the other commands read them. A service on Linux has them in `/etc/registr/registr.env`.

| Name | What it is | If not set |
|---|---|---|
| `REGISTR_USER` | The user that opens the base | |
| `REGISTR_PASSWORD`, `…_FILE` | The password, or a file with it | |
| `REGISTR_NEW_PASSWORD`, `…_FILE` | A new password for `registr user` | |
| `REGISTR_PG_PASSWORD`, `…_FILE` | The password of PostgreSQL, if the address has none | |
| `REGISTR_HTTP_PROXY` | Addresses of proxies to believe, with commas | none |
| `REGISTR_HTTP_CERT`, `REGISTR_HTTP_KEY` | The certificate and the key for HTTPS, files in PEM | none |
| `REGISTR_HTTP_ONLY` | Root URLs of the services that answer, with commas | all |
| `REGISTR_HTTP_GUEST` | A service open to everybody and its user: `cabinet=Кабинет`, with commas. A request without a name has the rights of that user | none |
| `REGISTR_HTTP_WORKERS` | Sessions that work at the same time | 4 |
| `REGISTR_HTTP_BODY` | The largest request, MB | 64 |
| `REGISTR_HTTP_TIME` | The longest request, seconds | 300 |
| `REGISTR_HTTP_STOP` | How long to wait at the stop, seconds | 20 |

## When it does not work

Find the answer of the server in the table.

| What you see | Why |
|---|---|
| 401 | A wrong name or password |
| 403 “no users” | The base has no users: `registr user` |
| 403 “Access denied” | The role has no right to the HTTP service |
| 404 | A wrong address. The server writes the list to its log at the start |
| 429 | Too many requests or wrong passwords. Wait a little |
| 502 | Registr is not running: `systemctl status registr` |
| 503 | The queue is full, or the base does not answer |
| 504 | A module worked longer than `REGISTR_HTTP_TIME` |
| «В конфигурации нет HTTP-сервисов» | The configuration has no HTTP services, so there is nothing to open |

## Releases (for developers)

The tag `v1.2.3` builds all packages in GitHub Actions, writes `SHA256SUMS` and puts the image of the server into `ghcr.io`. To check where a file comes from: `gh attestation verify <file> --repo <owner>/registr`. There is a `packaging/Jenkinsfile` for Jenkins.
