/* Имитация Android на компьютере: окно X11 вместо ANativeWindow. */
#include "core.h"
typedef struct _XDisplay Display;
Display *XOpenDisplay(const char *);
unsigned long XDefaultRootWindow(Display *), XCreateSimpleWindow(Display *, unsigned long, int, int, unsigned, unsigned, unsigned, unsigned long, unsigned long);
int XMapWindow(Display *, unsigned long), XSync(Display *, int);
typedef struct { int width, height, xoffset, format; char *data; int byte_order, bitmap_unit, bitmap_bit_order, bitmap_pad, depth, bytes_per_line, bits_per_pixel; } XImage;
XImage *XGetImage(Display *, unsigned long, int, int, unsigned, unsigned, unsigned long, int);
int XInitThreads(void);

extern _Bool gpu_windowed; /* окно на экране, а не буфер в памяти */
__attribute__((constructor)) static void harness_window(void) { gpu_windowed = 1; }
#define W 1200
#define H 540
static Display *display;
static unsigned long xwindow;
static uint32_t cpu_bits[1600 * 900];
static int cpu_w, cpu_h, posted;
typedef struct { int32_t width, height, stride, format; uint32_t *bits; uint32_t reserved[6]; } Buffer;
void ANativeActivity_setWindowFlags(void *a, uint32_t b, uint32_t c) {}
int32_t ANativeWindow_getWidth(void *w) { return W; }
int32_t ANativeWindow_getHeight(void *w) { return H; }
int32_t ANativeWindow_setBuffersGeometry(void *w, int32_t a, int32_t b, int32_t f) { cpu_w = a ? a : W; cpu_h = b ? b : H; return 0; }
int32_t ANativeWindow_lock(void *w, Buffer *b, void *r) { *b = (Buffer){cpu_w, cpu_h, cpu_w, 2, cpu_bits, {0}}; return 0; }
int32_t ANativeWindow_unlockAndPost(void *w) { posted++; return 0; }
void *ALooper_forThread(void) { return 0; }
static int (*input_callback)(int, int, void *);
static void *input_queue;
void AInputQueue_attachLooper(void *q, void *l, int id, int (*cb)(int, int, void *), void *data) { input_callback = cb; input_queue = data; }
void AInputQueue_detachLooper(void *q) {}
typedef struct { int action; float x, y; int type, key; int source; float axis[24]; } Input;
static Input pending;
static int has_event;
int32_t AInputQueue_getEvent(void *q, void **ev) { if (!has_event) return -1; has_event = 0; *ev = &pending; return 0; }
int32_t AInputQueue_preDispatchEvent(void *q, void *e) { return 0; }
void AInputQueue_finishEvent(void *q, void *e, int h) {}
int32_t AInputEvent_getType(const void *e) { return ((const Input *)e)->type; }
int32_t AKeyEvent_getKeyCode(const void *e) { return ((const Input *)e)->key; }
int32_t AKeyEvent_getAction(const void *e) { return ((const Input *)e)->action; }
static int last_handled;
int32_t AMotionEvent_getAction(const void *e) { return ((const Input *)e)->action; }
size_t AMotionEvent_getPointerCount(const void *e) { return 1; }
int32_t AMotionEvent_getPointerId(const void *e, size_t i) { return 0; }
float AMotionEvent_getX(const void *e, size_t i) { return ((const Input *)e)->x; }
float AMotionEvent_getY(const void *e, size_t i) { return ((const Input *)e)->y; }
int32_t AInputEvent_getSource(const void *e) { return ((const Input *)e)->source; }
float AMotionEvent_getAxisValue(const void *e, int32_t axis, size_t i) { return ((const Input *)e)->axis[axis]; }

typedef struct { void (*f[16])(void); } Callbacks;
typedef struct { Callbacks *callbacks; void *vm, *env, *clazz; const char *internalDataPath; } Activity;
void ANativeActivity_onCreate(Activity *, void *, size_t);
static Callbacks callbacks;
static void call1(int i, void *a) { ((void (*)(void *))callbacks.f[i])(a); }
static void call2(int i, void *a, void *b) { ((void (*)(void *, void *))callbacks.f[i])(a, b); }
enum { RESUME = 1, PAUSE = 3, DESTROY = 5, CREATED = 7, GONE = 10, INPUT_ON = 11, INPUT_OFF = 12 };

static void touch(int action, float x, float y) {
    pending = (Input){action, x, y, 2, 0};
    has_event = 1;
    input_callback(0, 0, input_queue);
}
static void tap(float x, float y) { touch(0, x, y); usleep(700000); touch(1, x, y); usleep(700000); }
static void back(void) {
    for (int action = 0; action < 2; action++) {
        pending = (Input){action, 0, 0, 1, 4};
        has_event = 1;
        input_callback(0, 0, input_queue);
        usleep(200000);
    }
    usleep(900000);
}
/* геймпад: кнопки и стики идут мимо касаний и не роняют игру */
static void pad_key(int key, int action) {
    pending = (Input){action, 0, 0, 1, key, 0x401};
    has_event = 1;
    input_callback(0, 0, input_queue);
}
static void pad_sticks(float lx, float ly, float rx, float rt) {
    pending = (Input){2, 0, 0, 2, 0, 0x01000010};
    pending.axis[0] = lx; pending.axis[1] = ly; pending.axis[11] = rx; pending.axis[18] = rt;
    has_event = 1;
    input_callback(0, 0, input_queue);
}
static void shot(const char *name, bool cpu) {
    char path[128];
    snprintf(path, sizeof path, "/tmp/h_%s.ppm", name);
    FILE *f = fopen(path, "wb");
    if (cpu) {
        fprintf(f, "P6 %d %d 255\n", cpu_w, cpu_h);
        for (int i = 0; i < cpu_w * cpu_h; i++) fwrite(&cpu_bits[i], 1, 3, f);
    } else {
        XImage *im = XGetImage(display, xwindow, 0, 0, W, H, ~0ul, 2);
        fprintf(f, "P6 %d %d 255\n", W, H);
        for (int y = 0; y < H; y++)
            for (int x = 0; x < W; x++) {
                const unsigned char *p = (const unsigned char *)im->data + y * im->bytes_per_line + x * 4;
                unsigned char c[3] = {p[2], p[1], p[0]};
                fwrite(c, 1, 3, f);
            }
    }
    fclose(f);
    printf("кадр %s\n", name);
    fflush(stdout);
}

int main(int argc, char **argv) {
    bool cpu = argc > 1;
    XInitThreads();
    display = XOpenDisplay(0);
    if (!display) { puts("нет X"); return 1; }
    xwindow = XCreateSimpleWindow(display, XDefaultRootWindow(display), 0, 0, W, H, 0, 0, 0);
    XMapWindow(display, xwindow);
    XSync(display, 0);
    remove("/tmp/settings.bin");
    Activity a = {&callbacks, 0, 0, 0, "/tmp"};
    ANativeActivity_onCreate(&a, 0, 0);
    call1(RESUME, &a);
    call2(INPUT_ON, &a, (void *)1);
    call2(CREATED, &a, (void *)xwindow);
    float u = H / 100.0f;
    sleep(9);
    shot("menu", cpu);
    tap(40 * u, 53.7f * u); /* ИГРАТЬ */
    sleep(4);
    shot("play", cpu);
    pad_sticks(0, -1, 0.7f, 0); usleep(900000);
    shot("pad_walk", cpu);
    pad_key(96, 0); usleep(100000); pad_key(96, 1); /* A — прыжок */
    pad_key(105, 0); usleep(300000); pad_key(105, 1); /* R2 — действие */
    pad_sticks(0, 0, 0, 0); usleep(300000);
    back(); /* «назад» открывает паузу */
    sleep(2);
    shot("pause", cpu);
    tap(W / 2, 79.5f * u); /* В МЕНЮ */
    tap(40 * u, 68.5f * u); /* КАРТЫ */
    sleep(3);
    shot("maps", cpu);
    float cw = (W - 10 * u - 7.5f * u) / 4;
    tap(5 * u + (cw + 2.5f * u) * 3 + cw / 2, 50 * u); /* пятиэтажка */
    sleep(3);
    tap(W - 20 * u, 73 * u); /* УДАР */
    sleep(2);
    shot("house", cpu);
    /* свернуть и вернуться: окно пересоздаётся, игра должна встать на паузу */
    call1(PAUSE, &a);
    call2(GONE, &a, (void *)xwindow);
    sleep(1);
    call1(RESUME, &a);
    call2(CREATED, &a, (void *)xwindow);
    sleep(4);
    shot("back", cpu);
    /* пересоздание Activity: поток завершается и запускается снова */
    call1(PAUSE, &a);
    call2(GONE, &a, (void *)xwindow);
    call2(INPUT_OFF, &a, (void *)1);
    call1(DESTROY, &a);
    ANativeActivity_onCreate(&a, 0, 0);
    call1(RESUME, &a);
    call2(INPUT_ON, &a, (void *)1);
    call2(CREATED, &a, (void *)xwindow);
    sleep(9);
    shot("again", cpu);
    call1(PAUSE, &a);
    call2(GONE, &a, (void *)xwindow);
    call1(DESTROY, &a);
    puts("жизненный цикл пройден");
    return 0;
}
