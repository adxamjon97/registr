#!/bin/sh
# The icons of the packages from docs/logo/registr.svg. Run it when the logo changes: needs rsvg-convert and ImageMagick.
set -eu
cd "$(dirname "$0")"
for s in 16 24 32 48 64 128 256; do rsvg-convert -w $s -h $s ../../docs/logo/registr.svg -o $s.png; done
# pictures smaller than 256 are plain bitmaps inside .ico, as old programs want
convert 16.png 24.png 32.png 48.png 64.png 128.png 256.png registr.ico
