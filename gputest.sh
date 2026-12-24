set -e
cd "$(dirname "$0")"
python3 embed.py
(cd rs && cargo build --release -q)
gcc -O2 -Wall -Wextra -Wno-unused-parameter -Wno-missing-field-initializers -Wno-format-truncation -I. -DGPU_TEST net_weak.c gpu_test.c rs/target/release/libpodsnos_rs.a -Wl,--gc-sections -o host_gpu \
  /usr/lib/x86_64-linux-gnu/libEGL.so.1 /usr/lib/x86_64-linux-gnu/libGLESv2.so.2 -lm -lpthread -ldl
