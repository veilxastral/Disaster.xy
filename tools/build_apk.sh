#!/usr/bin/env bash
# Builds a signed Android 7 (API 24) – Android 17 (API 37) APK with 16 KB ELF + zipalign alignment.
# Usage: tools/build_apk.sh [release|debug]   (ABIs via ABIS env, default: arm64-v8a armeabi-v7a x86 x86_64)
set -euo pipefail
cd "$(dirname "$0")/.."
PROFILE="${1:-release}"
ABIS="${ABIS:-arm64-v8a armeabi-v7a x86 x86_64}"
SDK="${ANDROID_HOME:-/opt/android-sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | sort -V | tail -1)}"
BT="$SDK/build-tools/37.0.0"
JAR="$SDK/platforms/android-37.0/android.jar"
OUT=target/apk
rm -rf "$OUT"; mkdir -p "$OUT/stage/lib" "$OUT/res"

FLAGS=(); [ "$PROFILE" = release ] && FLAGS+=(--release)
TARGETS=(); for a in $ABIS; do TARGETS+=(-t "$a"); done

# 16 KB ELF LOAD segment alignment (mandatory for Android 15/16/17 64-bit devices)
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384"
cargo ndk "${TARGETS[@]}" -P 24 -o "$OUT/stage/lib" build "${FLAGS[@]}" -p disaster-game --lib

# Strip debug symbols in release builds to keep APK fast and lean
if [ "$PROFILE" = release ]; then
  STRIP="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-strip"
  find "$OUT/stage/lib" -name '*.so' -exec "$STRIP" --strip-unneeded {} +
fi

mkdir -p "$OUT/res/mipmap-xxhdpi"
[ -d android/res ] && cp -r android/res/* "$OUT/res/"
cp android/ic_launcher.png "$OUT/res/mipmap-xxhdpi/ic_launcher.png"
"$BT/aapt2" compile --dir "$OUT/res" -o "$OUT/res.zip"
"$BT/aapt2" link -o "$OUT/base.apk" -I "$JAR" --manifest android/AndroidManifest.xml \
  --min-sdk-version 24 --target-sdk-version 37 --version-code 1 --version-name 1.0.0 "$OUT/res.zip"

# Compile MainActivity.java -> classes.dex for true Android 7-17 immersive fullscreen (hides nav bar!)
mkdir -p "$OUT/classes"
javac --release 8 -cp "$JAR" -d "$OUT/classes" android/java/com/the/disaster/MainActivity.java
"$BT/d8" --min-api 24 --lib "$JAR" --output "$OUT/stage" $(find "$OUT/classes" -name '*.class')

# Store native libs & assets uncompressed for direct mmap + 16 KB page alignment
cp -r assets "$OUT/stage/assets"
( cd "$OUT/stage" && zip -q -0 -r ../base.apk lib assets classes.dex )
"$BT/zipalign" -f -P 16 4 "$OUT/base.apk" "$OUT/aligned.apk"

KS=android/debug.keystore
if [ ! -f "$KS" ]; then
  keytool -genkeypair -keystore "$KS" -storepass android -keypass android -alias disaster \
    -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Eaquel,O=Eaquel_Studios,C=TR" >/dev/null 2>&1
fi
APK="$OUT/The_Disaster-v1.0.0-API24-37.apk"
"$BT/apksigner" sign --ks "$KS" --ks-pass pass:android --key-pass pass:android --ks-key-alias disaster \
  --out "$APK" "$OUT/aligned.apk"
"$BT/apksigner" verify --verbose "$APK" | head -6
"$BT/zipalign" -c -P 16 4 "$APK" && echo "16KB ZIPALIGN OK"
ls -lh "$APK"
echo "APK: $APK"
