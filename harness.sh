set -e
cd "$(dirname "$0")"
python3 embed.py
(cd rs && cargo build --release -q)
RS=rs/target/release/libpodsnos_rs.a
SRC="net_weak.c harness.c"
L="/usr/lib/x86_64-linux-gnu/libEGL.so.1 /usr/lib/x86_64-linux-gnu/libGLESv2.so.2 /usr/lib/x86_64-linux-gnu/libX11.so.6 -lm -lpthread -ldl"
gcc -O1 -g -fsanitize=address,undefined -DHARNESS $SRC $RS -Wl,--gc-sections -o host_app $L
printf '#include <stdlib.h>\n__attribute__((constructor)) static void off(void){ setenv("POD_NOGPU", "1", 1); }\n' > /tmp/nogpu.c
gcc -O2 -DHARNESS $SRC /tmp/nogpu.c $RS -Wl,--gc-sections -o host_nogpu $L
