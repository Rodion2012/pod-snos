set -e
cd "$(dirname "$0")"
python3 embed.py
SRC="world.c stream.c phys.c town.c water.c car.c drone.c render.c font.c game.c screens.c ui.c audio.c update.c android.c harness.c"
L="/usr/lib/x86_64-linux-gnu/libEGL.so.1 /usr/lib/x86_64-linux-gnu/libGLESv2.so.2 /usr/lib/x86_64-linux-gnu/libX11.so.6 -lm -lpthread"
gcc -O1 -g -fsanitize=address,undefined -DHARNESS $SRC gpu.c -o host_app $L
printf 'int gpu_init(void){return 10;}\nint gpu_attach(void*w){return 0;}\nvoid gpu_detach(void){}\nvoid gpu_shutdown(void){}\nint gpu_visual(void){return 0;}\nint gpu_size(int*a,int*b){return 0;}\nint gpu_frame(void){return 0;}\n' > /tmp/nogpu.c
gcc -O2 -DHARNESS $SRC /tmp/nogpu.c -o host_nogpu $L
