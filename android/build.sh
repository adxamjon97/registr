#!/bin/sh
# The program for Android without Gradle and without the SDK of Google: everything it needs is built from open sources by Debian and Ubuntu.
#   sudo apt install openjdk-21-jdk-headless aapt apksigner zipalign dalvik-exchange libandroid-23-java
#   android/build.sh <version> <folder for registr-android-<version>.apk>
# The key: REGISTR_ANDROID_KEY (a file made by `keytool`, PKCS12) and REGISTR_ANDROID_PASSWORD_FILE. Without them the key is a new one for a try:
# a phone does not take an update that is signed with another key.
set -eu
version=$1 out=$(realpath "$2")
cd "$(dirname "$0")"
platform=${ANDROID_JAR:-/usr/lib/android-sdk/platforms/android-23/android.jar}
build=$(mktemp -d)
trap 'rm -rf "$build"' EXIT

# the reader of QR codes: ZXing, Apache-2.0
zxing=3.3.3 sum=5820f81e943e4bce0329306621e2d6255d2930b0a6ce934c5c23c0d6d3f20599
way=com/google/zxing/core/$zxing/core-$zxing.jar
if [ -n "${ZXING_JAR:-}" ]; then
  cp "$ZXING_JAR" "$build/zxing.jar"
else
  # the second address is the copy of Maven Central at Google, for the first one turns away those who ask often
  curl -fsSL --retry 3 -o "$build/zxing.jar" "https://repo1.maven.org/maven2/$way" ||
    curl -fsSL --retry 3 -o "$build/zxing.jar" "https://maven-central.storage-download.googleapis.com/maven2/$way"
fi
echo "$sum  $build/zxing.jar" | sha256sum -c --quiet

# 1.2.3 is 10203: each next version has a greater number
number=$(echo "$version" | awk -F. '{ print $1 * 10000 + $2 * 100 + $3 }')
mkdir "$build/java" "$build/classes" "$build/assets"
{ echo "Registr is under MIT or Apache-2.0. It contains ZXing core $zxing, https://github.com/zxing/zxing, under Apache-2.0:"; echo; cat ../LICENSE-APACHE; } > "$build/assets/THIRD-PARTY.txt"
aapt package -f -m -J "$build/java" -M AndroidManifest.xml -S res -A "$build/assets" -I "$platform" -F "$build/bare.apk" \
  --min-sdk-version 24 --target-sdk-version 35 --version-code "$number" --version-name "$version"
find src "$build/java" -name '*.java' > "$build/sources"
javac -nowarn -Xlint:-options -encoding UTF-8 -source 8 -target 8 -bootclasspath "$platform" -cp "$build/zxing.jar" -d "$build/classes" "@$build/sources"
dalvik-exchange --dex --min-sdk-version=24 --output="$build/classes.dex" "$build/classes" "$build/zxing.jar"
(cd "$build" && zip -q -X bare.apk classes.dex)
zipalign -f 4 "$build/bare.apk" "$build/even.apk"
key=${REGISTR_ANDROID_KEY:-} password=${REGISTR_ANDROID_PASSWORD_FILE:-}
if [ -z "$key" ]; then
  key=$build/try.p12 password=$build/try
  echo for-a-try-only > "$password"
  keytool -genkeypair -storetype PKCS12 -keystore "$key" -alias registr -keyalg RSA -keysize 2048 -validity 365 -dname CN=Registr -storepass:file "$password" 2> /dev/null
  echo "signed with a key for a try" >&2
fi
apksigner sign --ks "$key" --ks-pass "file:$password" --out "$out/registr-android-$version.apk" "$build/even.apk"
rm -f "$out/registr-android-$version.apk.idsig"
ls -l "$out/registr-android-$version.apk"
