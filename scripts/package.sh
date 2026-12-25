#!/usr/bin/env bash
# Release files from built programs, into dist/:
#   scripts/package.sh linux|musl|macos <arch> <version> <folder of registr> [<folder of registr-studio>]
set -euo pipefail
system=$1 arch=$2 v=$3 core=$4 studio=${5:-}
cd "$(dirname "$0")/.."
mkdir -p dist
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
texts=(LICENSE-MIT LICENSE-APACHE README.md examples)
case $system in
  musl)
    n=registr-cli-$v-linux-$arch-musl; mkdir "$tmp/$n"
    cp -R "$core/registr" "${texts[@]}" "$tmp/$n/"
    tar -C "$tmp" -czf "dist/$n.tar.gz" "$n" ;;
  linux)
    n=registr-$v-linux-$arch; mkdir "$tmp/$n"
    cp -R "$core/registr" "$studio/registr-studio" "${texts[@]}" "$tmp/$n/"
    tar -C "$tmp" -czf "dist/$n.tar.gz" "$n"
    case $arch in x86_64) deb=amd64 ;; aarch64) deb=arm64 ;; *) echo "no .deb for $arch"; exit 1 ;; esac
    d=$tmp/deb; mkdir -p "$d/DEBIAN" "$d/usr/bin" "$d/usr/share/applications" "$d/usr/share/icons/hicolor/scalable/apps" "$d/usr/share/doc/registr"
    install -m755 "$core/registr" "$studio/registr-studio" "$d/usr/bin/"
    install -m644 packaging/registr-studio.desktop "$d/usr/share/applications/"
    install -m644 docs/logo/registr.svg "$d/usr/share/icons/hicolor/scalable/apps/registr.svg"
    cp -R "${texts[@]}" "$d/usr/share/doc/registr/"
    cat > "$d/DEBIAN/control" <<EOF
Package: registr
Version: $v
Architecture: $deb
Maintainer: Registr contributors <noreply@github.com>
Depends: libc6 (>= 2.31), libgcc-s1
Recommends: libgl1, libxkbcommon0, xdg-desktop-portal
Section: misc
Priority: optional
Homepage: https://github.com/adxamjon97/registr
Description: Open runtime for business applications written in BSL
 Runs configurations of 1C:Enterprise without the 1C platform. A prototype.
EOF
    dpkg-deb --build --root-owner-group "$d" "dist/registr_${v}_$deb.deb" ;;
  macos)
    app=$tmp/Registr.app/Contents; mkdir -p "$app/MacOS" "$app/Resources"
    cp "$core/registr" "$studio/registr-studio" "$app/MacOS/"
    sed "s/@VERSION@/$v/" packaging/Info.plist > "$app/Info.plist"
    cp LICENSE-MIT LICENSE-APACHE "$app/Resources/"; cp -R examples "$app/Resources/"
    # Apple silicon starts only signed programs; "-" is a signature without a certificate
    codesign --force --deep --sign - "$tmp/Registr.app"
    hdiutil create -volname Registr -srcfolder "$tmp/Registr.app" -ov -format UDZO "dist/registr-$v-macos-$arch.dmg" ;;
  *) echo "unknown system: $system"; exit 1 ;;
esac
ls -l dist
