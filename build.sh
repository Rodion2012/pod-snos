#!/usr/bin/env bash
# Сборка APK без Android SDK: clang + lld + make_apk.py
set -euo pipefail
cd "$(dirname "$0")"
T=--target=aarch64-linux-android24
rm -rf out && mkdir -p out/obj out/stubs
python3 embed.py
# ядро на Rust: готовую библиотеку для arm64 собирает GitHub Actions (rust-libs.yml), локально её скачивают в RS_LIB
RS_LIB=${RS_LIB:-rs/libpodsnos_rs-android-arm64.a}
[ -f "$RS_LIB" ] || { echo "нет $RS_LIB: скачайте её из релиза rs-libs"; exit 1; }
# C-кода в сборке больше нет: всё, включая окно, видеочип и сеть, лежит в библиотеке на Rust
# заглушки системных библиотек: компоновщику нужны только имена функций
llvm-nm -u "$RS_LIB" 2>/dev/null | awk '$1=="U"{print $2}' | sort -u > out/undefined
llvm-nm --defined-only -g "$RS_LIB" 2>/dev/null | awk 'NF==3{print $3}' | sort -u > out/defined
comm -23 out/undefined out/defined | grep -v '^_GLOBAL_OFFSET_TABLE_$' > out/imports
grep -E '^(ANative|ALooper|AInput|AMotion)' out/imports > out/android.sym
grep -E '^egl[A-Z]' out/imports > out/EGL.sym
grep -E '^gl[A-Z]' out/imports > out/GLESv3.sym
grep -xE '(sin|cos|sincos|sqrt|floor|ceil|exp|exp2|atan2|fmod|fabs|pow)f' out/imports > out/m.sym
grep -E '^dl(open|sym)$' out/imports > out/dl.sym
grep -vxF -f out/dl.sym -f out/android.sym -f out/EGL.sym -f out/GLESv3.sym -f out/m.sym out/imports > out/c.sym
for lib in android EGL GLESv3 m dl c; do
  { echo .text; while read -r s; do printf '.globl %s\n.type %s,%%function\n%s: ret\n' "$s" "$s" "$s"; done < out/$lib.sym; } > out/stubs/$lib.s
  clang $T -shared -nostdlib -fuse-ld=lld -Wl,-soname,lib$lib.so out/stubs/$lib.s -o out/stubs/lib$lib.so
done
clang $T -shared -nostdlib -fuse-ld=lld -Wl,--whole-archive "$RS_LIB" -Wl,--no-whole-archive -Wl,--export-dynamic -Wl,--gc-sections -Lout/stubs -landroid -lEGL -lGLESv3 -lm -ldl -lc \
  -Wl,-soname,libpodsnos.so -Wl,-z,max-page-size=16384 -Wl,-z,now -Wl,-z,relro -Wl,--no-undefined \
  -Wl,--hash-style=both -Wl,--build-id -o out/libpodsnos.so
llvm-strip --strip-unneeded out/libpodsnos.so
python3 make_apk.py out/libpodsnos.so out/pod-snos.apk
