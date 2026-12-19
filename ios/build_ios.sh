#!/bin/bash
# Сборка IPA без подписи: нужен Mac с Xcode (на GitHub это делает macos-runner).
set -e
cd "$(dirname "$0")/.."
python3 embed.py
# ядро игры на Rust (мир, вода, подгрузка карты): статическая библиотека без std
rustup target add aarch64-apple-ios
(cd rs && cargo build --release --target aarch64-apple-ios)
SDK=$(xcrun --sdk iphoneos --show-sdk-path)
APP=build/Payload/PodSnos.app
rm -rf build
mkdir -p "$APP"
xcrun --sdk iphoneos clang -arch arm64 -isysroot "$SDK" -miphoneos-version-min=14.0 \
  -O3 -fno-math-errno -fobjc-arc -DGLES_SILENCE_DEPRECATION -Wno-everything -I. \
  phys.c town.c car.c drone.c render.c font.c game.c screens.c ui.c audio.c gpu.c update.c \
  rs/target/aarch64-apple-ios/release/libpodsnos_rs.a \
  ios/audio_ios.c ios/net_ios.m ios/main.m \
  -framework UIKit -framework Foundation -framework OpenGLES -framework QuartzCore -framework AudioToolbox -framework CoreGraphics -framework GameController \
  -lm -o "$APP/PodSnos"
cp ios/Info.plist "$APP/Info.plist"
cp ios/Icon-60@2x.png ios/Icon-60@3x.png "$APP/"
cp -R ios/ru.lproj ios/en.lproj "$APP/"
echo -n "APPL????" > "$APP/PkgInfo"
codesign -f -s - "$APP" || true
(cd build && zip -qr PodSnos.ipa Payload)
ls -la build/PodSnos.ipa
