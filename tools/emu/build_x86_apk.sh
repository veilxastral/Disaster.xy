#!/usr/bin/env bash
# Builds an x86_64-only debug-signed APK of current main for the emulator.
set -euo pipefail
SDK="${ANDROID_SDK_ROOT:-$ANDROID_HOME}"
BT=$(ls -d "$SDK"/build-tools/* | sort -V | tail -1)
PLAT=$(ls -d "$SDK"/platforms/android-* | sort -V | tail -1); JAR="$PLAT/android.jar"
NDK="${ANDROID_NDK_LATEST_HOME:-$ANDROID_NDK_HOME}"
TC="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$TC/x86_64-linux-android24-clang"
export CC_x86_64_linux_android="$TC/x86_64-linux-android24-clang"
export AR_x86_64_linux_android="$TC/llvm-ar"
export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
cargo build --release -p disaster-game --lib --target x86_64-linux-android
B=build-emu; rm -rf $B; mkdir -p $B/lib/x86_64 $B/classes $B/dex $B/res/mipmap-xxxhdpi
cp target/x86_64-linux-android/release/libdisaster.so $B/lib/x86_64/
"$TC/llvm-strip" $B/lib/x86_64/libdisaster.so
javac -source 8 -target 8 -bootclasspath "$JAR" -classpath "$JAR" -d $B/classes $(find android/java -name '*.java')
"$BT/d8" --release --min-api 24 --lib "$JAR" --output $B/dex $(find $B/classes -name '*.class')
cp -r android/res/* $B/res/; cp android/ic_launcher.png $B/res/mipmap-xxxhdpi/ic_launcher.png
"$BT/aapt2" compile --dir $B/res -o $B/res.zip
"$BT/aapt2" link -o $B/unsigned.apk -I "$JAR" --manifest android/AndroidManifest.xml -A assets $B/res.zip -0 png -0 ogg -0 opus -0 json
( cd $B && cp dex/classes.dex . && zip -q unsigned.apk classes.dex && zip -q -0 -r unsigned.apk lib )
"$BT/zipalign" -P 16 -f 4 $B/unsigned.apk $B/aligned.apk || "$BT/zipalign" -p -f 4 $B/unsigned.apk $B/aligned.apk
keytool -genkeypair -keystore $B/k.jks -storepass android -keypass android -alias emu -keyalg RSA -keysize 2048 -validity 100 -dname CN=emu >/dev/null 2>&1
"$BT/apksigner" sign --ks $B/k.jks --ks-pass pass:android --out $B/app.apk $B/aligned.apk
ls -la $B/app.apk
