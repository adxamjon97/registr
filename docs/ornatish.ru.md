# Установка Registr, кратко

[Özbekça, подробно](ornatish.md)

Registr пока прототип: не ведите в нём настоящий учёт. Вместо `example.ru` пишите своё имя.

## Рабочее место

Файлы: [релизы](https://github.com/adxamjon97/registr/releases). Проверка: `sha256sum --ignore-missing -c SHA256SUMS`.

- Windows: `…-setup.exe` (права администратора не нужны) или `.zip`.
- macOS: пакета пока нет, программа собирается из исходного кода.
- Debian 12+, Ubuntu 22.04+: `sudo apt install ./registr_….deb`. Fedora: `sudo dnf install ./registr-….rpm`.
- Другой Linux: `.tar.gz` (glibc 2.35+).

Программы не подписаны, поэтому Windows предупредит при первом запуске.

## Сервер на Linux

Нужен systemd 247 или новее (Debian 12+, Ubuntu 22.04+, Fedora). Файлы лежат в `deploy/` (в пакете: `/usr/share/doc/registr/deploy`).

```sh
sudo useradd --system --home-dir /var/lib/registr --shell /usr/sbin/nologin registr
sudo install -d -o registr -g registr -m 750 /var/lib/registr
sudo install -d -m 750 -g registr /etc/registr
sudo install -m 640 -g registr deploy/systemd/registr.env /etc/registr/          # изменить под себя
sudo install -m 600 /dev/null /etc/registr/password                              # пароль REGISTR_USER, одна строка
sudo install -m 600 /dev/null /etc/registr/pg-password                           # для SQLite остаётся пустым
sudo cp deploy/systemd/registr*.service deploy/systemd/registr*.timer /etc/systemd/system/
sudo install -m 755 deploy/registr-backup.sh /usr/local/bin/registr-backup
sudo -u registr registr user /srv/registr/conf /var/lib/registr/registr.db Администратор Администратор
sudo systemctl daemon-reload && sudo systemctl enable --now registr registr-backup.timer
registr health
```

База без пользователей открыта только этому компьютеру: через прокси она отвечает 403.

## nginx

Без сертификата `registr http` не шифрует. Со своим HTTPS: `REGISTR_HTTP_CERT` и `REGISTR_HTTP_KEY`. Иначе наружу его открывают только через прокси; готовый файл: `registr publish nginx lavka.example.ru`. Сертификат получите заранее (`certbot certonly`), затем:

```sh
sed 's/example\.ru/ваше.имя/g' deploy/nginx/registr.conf | sudo tee /etc/nginx/conf.d/registr.conf > /dev/null
sudo nginx -t && sudo systemctl reload nginx
```

В `REGISTR_HTTP_PROXY` должен стоять адрес прокси, иначе его полям `X-Forwarded-*` не верят. `client_max_body_size` меняйте вместе с `REGISTR_HTTP_BODY`. Если IPv6 на сервере отключён, уберите строки `listen [::]`. Замена покороче: `deploy/Caddyfile`.

## Браузер и телефон

Окно программы открывается в браузере любого устройства: Windows, Linux, macOS, Android, iPhone. Ставить на него ничего не нужно, всё считает сервер.

```sh
registr-studio --serve /srv/registr/conf /var/lib/registr/registr.db        # http://127.0.0.1:8088, только этот компьютер
```

Другим устройствам нужен HTTPS: свой сертификат (`REGISTR_HTTP_CERT`, `REGISTR_HTTP_KEY` и адрес `0.0.0.0:8443` в конце команды) или nginx с файлом `deploy/nginx/registr-window.conf`.

- В базу без пользователей с другого компьютера не войти. Сначала добавьте пользователя: `registr user …`.
- На каждое окно работает свой процесс, окон не больше 64. После обрыва связи окно ждёт 10 минут и сохраняет всё, что набрано.
- На экране уже 600 точек разделы стоят внизу, а строки таблиц становятся карточками.
- Конфигуратор в браузере не открывается.
- В конфигураторе «Ещё» → «Сборка для телефона»: запускает сервер, показывает его адрес QR-кодом и собирает APK с вашим названием. Ключ подписи остаётся в `~/.config/registr/android/`. Сохраните его копию: без ключа приложение не обновить.
- Браузер нужен не старше Chrome и Edge 103, Firefox 113, Safari 16.4.

## Контейнеры

Registr, PostgreSQL и nginx; наружу виден только nginx:

```sh
cp .env.example .env
mkdir -m 700 secrets
openssl rand -hex 24 > secrets/pg_password
nano secrets/registr_password                  # пароль придумайте сами
chmod 444 secrets/*
docker compose build
docker compose run --rm -e REGISTR_NEW_PASSWORD_FILE=/run/secrets/registr_password registr \
  user /conf postgres://registr@postgres/registr Администратор Администратор
docker compose up -d
```

Соединение с PostgreSQL не шифруется, поэтому он стоит во внутренней сети. Kubernetes: `deploy/kubernetes/registr.yaml`, ровно одна копия.

## Windows как сервер

`deploy\windows\registr-task.ps1` создаёт задачу планировщика, которая запускает `registr http` вместе с Windows. Службой Windows программа не является.

## Копии и обновление

```sh
sudo -u registr registr backup  /var/lib/registr/registr.db copy.db      # работе не мешает
sudo -u registr registr restore copy.db /var/lib/registr/registr.db      # сначала остановите сервер
```

Первый запуск новой версии сам делает рядом с базой копию `<база>.до-<версия>-<время>.db` и хранит три последние. Копию базы PostgreSQL сделайте сами через `pg_dump`. `registr check <конфигурация> <база>` показывает, сходятся ли итоги с записями; `--repair` пересчитывает неверные.

PostgreSQL копируют `pg_dump` и `pg_restore`. Каждую ночь копию делает `registr-backup.timer`. Храните копии и на другом компьютере и время от времени пробуйте их восстановить.

Рабочее место обновляется само: раз в день Registr ищет новую версию, скачивает её, проверяет подпись и ставит, когда закрыто последнее окно. Если новая версия не открыла окно, возвращается прежняя. Откуда брать версии, когда ставить и как вернуться: список баз, «…», «Обновление программы». Источник: адрес `https://…` или общая папка, её готовят `registr sign` и `registr sign --site <выпуск> <папка>`.

Сервер: копия базы, новый пакет, `sudo systemctl restart registr`, `registr health`. Контейнеры: `docker compose build --pull && docker compose up -d`.
