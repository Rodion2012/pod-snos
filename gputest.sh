set -e
cd "$(dirname "$0")"
python3 embed.py
gcc -O2 -Wall -Wextra -Wno-unused-parameter -Wno-missing-field-initializers -Wno-format-truncation -I. -DGPU_TEST world.c stream.c phys.c town.c water.c car.c drone.c render.c font.c game.c screens.c ui.c audio.c update.c gpu.c gpu_test.c -o host_gpu \
  /usr/lib/x86_64-linux-gnu/libEGL.so.1 /usr/lib/x86_64-linux-gnu/libGLESv2.so.2 -lm -lpthread
