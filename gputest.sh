set -e
cd "$(dirname "$0")"
python3 embed.py
(cd rs && cargo build --release -q)
gcc -O2 -Wall -Wextra -Wno-unused-parameter -Wno-missing-field-initializers -Wno-format-truncation -I. -DGPU_TEST phys.c town.c car.c drone.c render.c font.c game.c screens.c ui.c audio.c update.c gpu.c gpu_test.c rs/target/release/libpodsnos_rs.a -o host_gpu \
  /usr/lib/x86_64-linux-gnu/libEGL.so.1 /usr/lib/x86_64-linux-gnu/libGLESv2.so.2 -lm -lpthread -ldl
