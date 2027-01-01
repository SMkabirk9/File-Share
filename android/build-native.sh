#!/bin/sh
# Builds the engine for real phones (arm) and for the emulator (x86_64).
set -e
cd "$(dirname "$0")/.."
BIN=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin
for t in aarch64-linux-android:arm64-v8a:aarch64-linux-android armv7-linux-androideabi:armeabi-v7a:armv7a-linux-androideabi x86_64-linux-android:x86_64:x86_64-linux-android; do
  T=${t%%:*}; R=${t#*:}; ABI=${R%%:*}; C=${R#*:}
  U=$(echo $T | tr a-z- A-Z_); L=$(echo $T | tr - _)
  env CARGO_TARGET_${U}_LINKER=$BIN/${C}26-clang CC_$L=$BIN/${C}26-clang AR_$L=$BIN/llvm-ar RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384" cargo build --release --target $T -p filezy-android
  mkdir -p android/app/src/main/jniLibs/$ABI
  cp target/$T/release/libfilezy.so android/app/src/main/jniLibs/$ABI/
done
