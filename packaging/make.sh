#!/bin/sh
# Packages from built programs, into dist/. Needs no root; the same programs give the same files, byte for byte.
#   packaging/make.sh linux   <arch> <version> <folder of registr> [<folder of registr-studio>]   .deb, .rpm and portable .tar.gz
#   packaging/make.sh musl    <arch> <version> <folder of registr>   .tar.gz of the program for servers, it needs no libraries at all
#   packaging/make.sh macos   <arch> <version> <folder of registr> [<folder of registr-studio>]   .dmg, only on a Mac
#   packaging/make.sh windows <arch> <version> <folder of registr.exe> [<folder of registr-studio.exe>]   .zip and the installer
# <arch>: x86_64 or aarch64. TARGET is the triple the programs were built for, if it is not the usual one: the list of licences follows it.
# Tools: GNU tar, ar, objdump, xz, python3, cargo (names of the crates); rpmbuild for .rpm and makensis for the installer (without them these are left out).
# A .dmg has the time inside, so it is another one each time.
# ANDROID: the program for phones made by android/build.sh. Registr Studio makes programs of one's own from it, so it goes into every package with a window.
# No AppImage: its first part is a ready program from github.com/AppImage/type2-runtime that no system has among its packages; .tar.gz runs
# from any folder as well, for the graphics libraries of the system must be used by both.
set -eu
[ $# -ge 4 ] || { sed -n '2,7s/^# *//p' "$0"; exit 1; }
system=$1 arch=$2 v=$3
core=$(cd "$4" && pwd) studio=$(cd "${5:-$4}" && pwd)
cd "$(dirname "$0")/.."
export LC_ALL=C TZ=UTC
SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(git -c safe.directory='*' log -1 --format=%ct 2>/dev/null || echo 1767225600)}; export SOURCE_DATE_EPOCH
umask 022
mkdir -p dist
dist=$PWD/dist
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
android=${ANDROID:+$(realpath "$ANDROID")}
pack() { tar --sort=name --format=gnu --mtime="@$SOURCE_DATE_EPOCH" --owner=0 --group=0 --numeric-owner "$@"; }

# the files every package has, in a folder
texts() {
  python3 packaging/third-party.py "$target" ${manifest:+"$manifest"} > "$1/THIRD-PARTY.txt"
  cp -R LICENSE-MIT LICENSE-APACHE README.md examples deploy "$1/"
  # a configuration of our own that is not shown yet
  rm -rf "$1/examples/markaz"
  cp studio/src/news.txt "$1/NEWS.txt"
  if [ -n "$android" ] && [ "$system" != musl ]; then install -m644 "$android" "$1/registr-android.apk"; fi
}

case $system in
linux)
  target=${TARGET:-$arch-unknown-linux-gnu}
  n=registr-$v-linux-$arch; mkdir "$tmp/$n"
  mkdir "$tmp/p"; cp "$core/registr" "$studio/registr-studio" "$tmp/p/"; core=$tmp/p studio=$tmp/p
  python3 packaging/weak.py "$core/registr" "$studio/registr-studio"
  texts "$tmp/$n"
  install -m755 "$core/registr" "$studio/registr-studio" "$tmp/$n/"
  pack -C "$tmp" -cf - "$n" | gzip -9n > "$dist/$n.tar.gz"

  case $arch in x86_64) deb=amd64 ;; aarch64) deb=arm64 ;; *) echo "no .deb for $arch"; exit 1 ;; esac
  # the oldest C library both programs start with; what they can do without (weak, `w`) does not count
  libc=$(objdump -T "$core/registr" "$studio/registr-studio" | grep -v ' w ' | sed -n 's/.*GLIBC_\([0-9.]*\).*/\1/p' | sort -Vu | tail -1)
  echo "the programs need glibc $libc"
  d=$tmp/deb s=$tmp/deb/usr/share; mkdir -p "$d/usr/bin" "$s/applications" "$s/mime/packages" "$s/doc/registr"
  install -m755 "$core/registr" "$studio/registr-studio" "$d/usr/bin/"
  install -m644 packaging/registr-studio.desktop "$s/applications/"
  install -m644 packaging/registr-mime.xml "$s/mime/packages/registr.xml"
  for i in 16 24 32 48 64 128 256; do install -Dm644 packaging/icons/$i.png "$s/icons/hicolor/${i}x$i/apps/registr.png"; done
  install -Dm644 docs/logo/registr.svg "$s/icons/hicolor/scalable/apps/registr.svg"
  cp -R "$tmp/$n/LICENSE-MIT" "$tmp/$n/LICENSE-APACHE" "$tmp/$n/README.md" "$tmp/$n/THIRD-PARTY.txt" "$tmp/$n/examples" "$tmp/$n/deploy" "$s/doc/registr/"
  { echo "Registr, https://github.com/adxamjon97/registr"; echo "License: MIT (below) or Apache-2.0 (LICENSE-APACHE), at your choice. Works of others: THIRD-PARTY.txt"; echo; cat LICENSE-MIT; } > "$s/doc/registr/copyright"
  if [ -n "$android" ]; then install -Dm644 "$android" "$s/registr/registr-android.apk"; fi
  mkdir "$tmp/c"
  # the window loads these libraries when it needs them (dlopen), so ldd does not show them: X11 or Wayland, the keyboard, OpenGL, D-Bus for the choice of a file
  cat > "$tmp/c/control" <<EOF
Package: registr
Version: $v
Architecture: $deb
Maintainer: Registr contributors <noreply@registr.invalid>
Installed-Size: $(du -sk --apparent-size "$d" | cut -f1)
Depends: libc6 (>= $libc), libgcc-s1, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libwayland-egl1, libegl1, libgl1, libdbus-1-3
Recommends: xdg-desktop-portal, ca-certificates, xdg-utils
Section: misc
Priority: optional
Homepage: https://github.com/adxamjon97/registr
Description: Open runtime for business applications written in BSL
 Runs configurations of 1C:Enterprise without the 1C platform. A prototype.
EOF
  (cd "$d" && find usr -type f | sort | xargs -d '\n' md5sum) > "$tmp/c/md5sums"
  echo 2.0 > "$tmp/debian-binary"
  pack -C "$tmp/c" -cf - ./control ./md5sums | xz -9 -T1 > "$tmp/control.tar.xz"
  pack -C "$d" -cf - . | xz -9 -T1 > "$tmp/data.tar.xz"
  f=$dist/registr_${v}_$deb.deb; rm -f "$f"
  (cd "$tmp" && ar rcD "$f" debian-binary control.tar.xz data.tar.xz)

  if command -v rpmbuild > /dev/null; then
    # the same files; libraries that are linked are found by rpmbuild, those of the window are named by their files, which are the same in Fedora and openSUSE
    cat > "$tmp/registr.spec" <<EOF
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none
%global use_source_date_epoch_as_buildtime 1
%global clamp_mtime_to_source_date_epoch 1
%global _buildhost registr
%global _binary_payload w9.xzdio
Name: registr
Version: $(echo "$v" | tr - '~')
Release: 1
Summary: Open runtime for business applications written in BSL
License: MIT OR Apache-2.0
URL: https://github.com/adxamjon97/registr
Requires: $(for l in X11.so.6 X11-xcb.so.1 xcb.so.1 Xcursor.so.1 Xi.so.6 xkbcommon.so.0 xkbcommon-x11.so.0 wayland-client.so.0 wayland-egl.so.1 EGL.so.1 GL.so.1 dbus-1.so.3; do printf 'lib%s()(64bit) ' "$l"; done)
Recommends: xdg-desktop-portal ca-certificates xdg-utils
%description
Runs configurations of 1C:Enterprise without the 1C platform. A prototype.
%install
cp -a "$d/." "%{buildroot}/"
%files
/usr/bin/*
/usr/share/applications/*
/usr/share/mime/packages/*
/usr/share/icons/hicolor/*/apps/*
${android:+/usr/share/registr}
%doc /usr/share/doc/registr
EOF
    rpmbuild -bb --quiet --target "$arch" --define "_topdir $tmp/rpm" --define "_rpmdir $tmp/rpms" "$tmp/registr.spec"
    cp "$tmp"/rpms/*/*.rpm "$dist/"
  else echo "no rpmbuild: no .rpm is made"; fi ;;
musl)
  target=${TARGET:-$arch-unknown-linux-musl} manifest=Cargo.toml
  n=registr-cli-$v-linux-$arch-musl; mkdir "$tmp/$n"
  texts "$tmp/$n"
  install -m755 "$core/registr" "$tmp/$n/"
  pack -C "$tmp" -cf - "$n" | gzip -9n > "$dist/$n.tar.gz" ;;
macos)
  target=${TARGET:-$arch-apple-darwin}
  app=$tmp/Registr.app/Contents; mkdir -p "$app/MacOS" "$app/Resources"
  cp "$core/registr" "$studio/registr-studio" "$app/MacOS/"
  sed "s/@VERSION@/$v/" packaging/Info.plist > "$app/Info.plist"
  texts "$app/Resources"
  # Apple silicon starts only signed programs; "-" is a signature without a certificate
  codesign --force --deep --sign - "$tmp/Registr.app"
  hdiutil create -volname Registr -srcfolder "$tmp/Registr.app" -ov -format UDZO "$dist/registr-$v-macos-$arch.dmg" ;;
windows)
  target=${TARGET:-$arch-pc-windows-msvc}
  n=registr-$v-windows-$arch; mkdir "$tmp/$n"
  texts "$tmp/$n"
  cp "$core/registr.exe" "$studio/registr-studio.exe" "$tmp/$n/"
  python3 - "$tmp" "$n" "$dist/$n.zip" <<'P'
import os, sys, time, zipfile
root, name, out = sys.argv[1:]
when = time.gmtime(int(os.environ["SOURCE_DATE_EPOCH"]))[:6]
files = sorted(os.path.relpath(os.path.join(d, f), root).replace(os.sep, "/") for d, _, fs in os.walk(os.path.join(root, name)) for f in fs)
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for f in files:
        i = zipfile.ZipInfo(f, when); i.compress_type, i.external_attr = zipfile.ZIP_DEFLATED, 0o100644 << 16
        with open(os.path.join(root, f), "rb") as x: z.writestr(i, x.read())
# the installer removes one by one what it has put: a base that a person made beside an example must stay
files = [f[len(name) + 1:].replace("/", "\\") for f in files]
dirs = sorted({"\\".join(f.split("\\")[:k]) for f in files for k in range(1, f.count("\\") + 1)}, reverse=True)
with open(os.path.join(root, "files.nsh"), "w", encoding="utf-8-sig", newline="\n") as o:
    o.write("!macro PutFiles\n")
    last = None
    for f in files:
        d = f.rpartition("\\")[0]
        if d != last: o.write('SetOutPath "$INSTDIR%s"\n' % (d and "\\" + d)); last = d
        o.write('File "${DIR}/%s"\n' % f.replace("\\", "/"))
    o.write("!macroend\n!macro RemoveFiles\n")
    for f in files: o.write('Delete "$INSTDIR\\%s"\n' % f)
    for d in dirs: o.write('RMDir "$INSTDIR\\%s"\n' % d)
    o.write("!macroend\n")
P
  case $arch in x86_64) stub=amd64-unicode ;; *) stub=x86-unicode ;; esac
  if command -v makensis > /dev/null; then LC_ALL=C.UTF-8 makensis -V2 "-DSTUB=$stub" -INPUTCHARSET UTF8 "-DVERSION=$v" "-DDIR=$tmp/$n" "-DLIST=$tmp/files.nsh" "-DOUT=$dist/$n-setup.exe" packaging/registr.nsi
  else echo "no makensis: only the .zip is made"; fi ;;
*) echo "unknown system: $system"; exit 1 ;;
esac
ls -l dist
