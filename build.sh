#!/usr/bin/env bash
# Сборка APK без Android SDK: clang + lld + make_apk.py
set -euo pipefail
cd "$(dirname "$0")"
T=--target=aarch64-linux-android24
rm -rf out && mkdir -p out/obj out/stubs
python3 embed.py
for f in world stream phys town water car drone render font game screens ui audio gpu update net_android android; do
  clang $T -O3 -fno-math-errno -fPIC -fvisibility=hidden -nostdlibinc -mno-outline-atomics -fno-stack-protector \
    -Wall -Wextra -Wno-unused-parameter -Wno-missing-field-initializers -c $f.c -o out/obj/$f.o
done
# заглушки системных библиотек: компоновщику нужны только имена функций
llvm-nm -u out/obj/*.o | awk '$1=="U"{print $2}' | sort -u > out/undefined
llvm-nm --defined-only -g out/obj/*.o | awk 'NF==3{print $3}' | sort -u > out/defined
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
clang $T -shared -nostdlib -fuse-ld=lld out/obj/*.o -Lout/stubs -landroid -lEGL -lGLESv3 -lm -ldl -lc \
  -Wl,-soname,libpodsnos.so -Wl,-z,max-page-size=16384 -Wl,-z,now -Wl,-z,relro -Wl,--no-undefined \
  -Wl,--hash-style=both -Wl,--build-id -o out/libpodsnos.so
llvm-strip --strip-unneeded out/libpodsnos.so
python3 make_apk.py out/libpodsnos.so out/pod-snos.apk
