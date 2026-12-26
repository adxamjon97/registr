#!/bin/sh
# A copy of the base REGISTR_BASE into REGISTR_BACKUP_DIR; copies older than REGISTR_BACKUP_DAYS days (14) are removed, but only after a new one is good.
# Work goes on meanwhile. A file of a base is copied by `registr backup`, which reads the copy again; PostgreSQL by pg_dump of the same or a newer version.
# To put a copy back: registr restore <copy> <base>, or pg_restore --clean --if-exists -d <address> <copy>.
#   sudo install -m755 registr-backup.sh /usr/local/bin/registr-backup
set -eu
umask 077
base=${REGISTR_BASE:?} dir=${REGISTR_BACKUP_DIR:?} days=${REGISTR_BACKUP_DAYS:-14}
case $days in '' | *[!0-9]*) echo "REGISTR_BACKUP_DAYS: $days is not a number" >&2; exit 1 ;; esac
mkdir -p "$dir"
name=$dir/registr-$(date +%Y%m%d-%H%M%S)
# systemd gives the password this way, see registr-backup.service
[ -z "${CREDENTIALS_DIRECTORY:-}" ] || : "${REGISTR_PG_PASSWORD_FILE:=$CREDENTIALS_DIRECTORY/pg-password}"
case $base in
postgres://* | postgresql://*)
  if [ -z "${PGPASSWORD:-}" ] && [ -s "${REGISTR_PG_PASSWORD_FILE:-}" ]; then PGPASSWORD=$(head -n1 "$REGISTR_PG_PASSWORD_FILE"); export PGPASSWORD; fi
  trap 'rm -f "$name.tmp"' EXIT
  pg_dump --format=custom --no-owner --file="$name.tmp" "$base"
  pg_restore --list "$name.tmp" > /dev/null
  mv "$name.tmp" "$name.dump"
  echo "$name.dump" ;;
*) registr backup "$base" "$name.db" ;;
esac
find "$dir" -maxdepth 1 -type f -name 'registr-[0-9]*-[0-9]*.*' -mtime "+$days" -exec rm -f {} +
