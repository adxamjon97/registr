#!/bin/sh
# Puts the bench together: bench/make.sh <folder>. The result is a configuration for 1C:Enterprise and for Registr.
set -e
here=$(cd "$(dirname "$0")" && pwd)
[ -n "$1" ] && [ ! -e "$1" ] || { echo "name a folder that is not there yet" >&2; exit 1; }
cp -R "$here/../examples/savdo" "$1"
cp -R "$here/cfg/." "$1/"
sed -i.bak 's|<CommonModule>Торговля</CommonModule>|&\n\t\t\t<CommonModule>Стенд</CommonModule>|' "$1/Configuration.xml"
rm "$1/Configuration.xml.bak"
grep -q '<CommonModule>Стенд' "$1/Configuration.xml"
