/* Прослойка над NativeActivity: окно, касания, игровой поток. */
#include "core.h"
#include "gpu.h"
#include "audio.h"
#include "net.h"

typedef struct ANativeActivity ANativeActivity;
typedef struct {
    void (*onStart)(ANativeActivity *);
    void (*onResume)(ANativeActivity *);
    void *(*onSaveInstanceState)(ANativeActivity *, size_t *);
    void (*onPause)(ANativeActivity *);
    void (*onStop)(ANativeActivity *);
    void (*onDestroy)(ANativeActivity *);
    void (*onWindowFocusChanged)(ANativeActivity *, int);
    void (*onNativeWindowCreated)(ANativeActivity *, void *);
    void (*onNativeWindowResized)(ANativeActivity *, void *);
    void (*onNativeWindowRedrawNeeded)(ANativeActivity *, void *);
    void (*onNativeWindowDestroyed)(ANativeActivity *, void *);
    void (*onInputQueueCreated)(ANativeActivity *, void *);
    void (*onInputQueueDestroyed)(ANativeActivity *, void *);
    void (*onContentRectChanged)(ANativeActivity *, const void *);
    void (*onConfigurationChanged)(ANativeActivity *);
    void (*onLowMemory)(ANativeActivity *);
} Callbacks;
struct ANativeActivity {
    Callbacks *callbacks;
    void *vm, *env, *clazz;
    const char *internalDataPath;
};
typedef struct { int32_t width, height, stride, format; uint32_t *bits; uint32_t reserved[6]; } Buffer;

void ANativeActivity_setWindowFlags(ANativeActivity *, uint32_t, uint32_t);
int32_t ANativeWindow_getWidth(void *), ANativeWindow_getHeight(void *);
int32_t ANativeWindow_setBuffersGeometry(void *, int32_t, int32_t, int32_t);
int32_t ANativeWindow_lock(void *, Buffer *, void *), ANativeWindow_unlockAndPost(void *);
void *ALooper_forThread(void);
void AInputQueue_attachLooper(void *, void *, int, int (*)(int, int, void *), void *);
void AInputQueue_detachLooper(void *);
int32_t AInputQueue_getEvent(void *, void **), AInputQueue_preDispatchEvent(void *, void *);
void AInputQueue_finishEvent(void *, void *, int);
int32_t AInputEvent_getType(const void *), AMotionEvent_getAction(const void *);
size_t AMotionEvent_getPointerCount(const void *);
int32_t AMotionEvent_getPointerId(const void *, size_t);
float AMotionEvent_getX(const void *, size_t), AMotionEvent_getY(const void *, size_t);
int32_t AKeyEvent_getKeyCode(const void *), AKeyEvent_getAction(const void *);
int32_t AInputEvent_getSource(const void *);
float AMotionEvent_getAxisValue(const void *, int32_t axis, size_t pointer);

#define QUEUE 512
static pthread_mutex_t window_lock, touch_lock;
static void *window;
static bool window_changed_flag;
static Touch touches[QUEUE]; /* координаты в долях экрана */
static int ntouches;
static float screen_w = 1, screen_h = 1;
static int running, quit_flag;
static pthread_t thread;
static bool has_thread;
static Game *game; /* переживает пересоздание Activity */
static int window_generation; /* растёт с каждым новым окном */
static int ui_waiting;        /* системе нужен замок окна: уступаем */
static int takes_back, back_presses, suspended;
static char data_path[240];

/* геймпад: состояние собирает поток ввода, игровой поток раз в кадр забирает его целиком */
static Pad pad_state;
static uint32_t pad_keys, pad_hat;
static float pad_key_lt, pad_key_rt;
static bool pad_seen;
static int pad_button_bit(int key) {
    switch (key) {
    case 96: return PAD_A;      /* A, на DualSense — крест */
    case 97: return PAD_B;      /* B, круг */
    case 99: return PAD_X;      /* X, квадрат */
    case 100: return PAD_Y;     /* Y, треугольник */
    case 102: return PAD_LB;
    case 103: return PAD_RB;
    case 106: return PAD_LS;
    case 107: return PAD_RS;
    case 108: return PAD_START; /* Options */
    case 109: return PAD_BACK;  /* Create/Share */
    case 19: return PAD_UP;
    case 20: return PAD_DOWN;
    case 21: return PAD_LEFT;
    case 22: return PAD_RIGHT;
    }
    return 0;
}
static float pad_axis(const void *ev, int a) { return AMotionEvent_getAxisValue(ev, a, 0); }
static float pad_big(float a, float b) { return __builtin_fabsf(a) >= __builtin_fabsf(b) ? a : b; }
static float pad_pos(float a, float b) { return a > b ? a : b; }
static void pad_motion(const void *ev) {
    pthread_mutex_lock(&touch_lock);
    pad_seen = true;
    pad_state.lx = pad_axis(ev, 0);
    pad_state.ly = pad_axis(ev, 1);
    pad_state.rx = pad_big(pad_axis(ev, 11), pad_axis(ev, 12));
    pad_state.ry = pad_big(pad_axis(ev, 14), pad_axis(ev, 13));
    pad_state.lt = pad_pos(pad_axis(ev, 17), pad_axis(ev, 23));
    pad_state.rt = pad_pos(pad_axis(ev, 18), pad_axis(ev, 22));
    float hx = pad_axis(ev, 15), hy = pad_axis(ev, 16);
    pad_hat = (hx < -0.5f ? PAD_LEFT : 0) | (hx > 0.5f ? PAD_RIGHT : 0) | (hy < -0.5f ? PAD_UP : 0) | (hy > 0.5f ? PAD_DOWN : 0);
    pthread_mutex_unlock(&touch_lock);
}
static void pad_key(int key, int action) {
    bool down = action == 0;
    pthread_mutex_lock(&touch_lock);
    pad_seen = true;
    if (key == 104) pad_key_lt = down ? 1.0f : 0.0f;
    else if (key == 105) pad_key_rt = down ? 1.0f : 0.0f;
    else {
        int bit = pad_button_bit(key);
        if (down) pad_keys |= (uint32_t)bit; else pad_keys &= ~(uint32_t)bit;
    }
    pthread_mutex_unlock(&touch_lock);
}
static void pad_clear(void) {
    pthread_mutex_lock(&touch_lock);
    pad_keys = pad_hat = 0;
    pad_key_lt = pad_key_rt = 0;
    pad_state = (Pad){0};
    pthread_mutex_unlock(&touch_lock);
}
static bool is_pad_key(int key) { return key == 104 || key == 105 || pad_button_bit(key) != 0; }

static double seconds(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + (double)t.tv_nsec * 1e-9;
}

static void take_touches(int width, int height) {
    if (__atomic_exchange_n(&suspended, 0, __ATOMIC_SEQ_CST)) game_suspend(game);
    static Touch taken[QUEUE];
    pthread_mutex_lock(&touch_lock);
    int n = ntouches;
    memcpy(taken, touches, n * sizeof *taken);
    ntouches = 0;
    pthread_mutex_unlock(&touch_lock);
    for (int i = 0; i < n; i++) {
        Touch t = taken[i];
        t.x *= (float)width;
        t.y *= (float)height;
        game_touch(game, t);
    }
    static double pad_last;
    double now = seconds();
    float pad_dt = pad_last > 0 ? (float)(now - pad_last) : 0.016f;
    pad_last = now;
    if (pad_dt > 0.1f) pad_dt = 0.1f;
    pthread_mutex_lock(&touch_lock);
    Pad p = pad_state;
    p.connected = pad_seen;
    p.buttons = pad_keys | pad_hat;
    if (pad_key_lt > p.lt) p.lt = pad_key_lt;
    if (pad_key_rt > p.rt) p.rt = pad_key_rt;
    pthread_mutex_unlock(&touch_lock);
    game_pad(game, &p, pad_dt);
    for (int back = __atomic_exchange_n(&back_presses, 0, __ATOMIC_SEQ_CST); back > 0; back--) game_back(game);
    __atomic_store_n(&takes_back, game_takes_back(game), __ATOMIC_SEQ_CST);
}

/* Основной путь: всё считает видеочип. Возвращает false, если он не справился. */
static bool gpu_loop(void) {
    int attached = 0, sw = 0, sh = 0, width = 0, height = 0, capacity = 0, lost = 0;
    uint32_t *hud = 0;
    double last = seconds();
    bool alive = true;
    while (alive && !__atomic_load_n(&quit_flag, __ATOMIC_SEQ_CST)) {
        if (__atomic_load_n(&ui_waiting, __ATOMIC_SEQ_CST)) usleep(2000);
        audio_check();
        pthread_mutex_lock(&window_lock);
        if (attached && (!window || attached != window_generation || !__atomic_load_n(&running, __ATOMIC_SEQ_CST))) {
            gpu_detach();
            attached = 0;
        }
        if (!window || !__atomic_load_n(&running, __ATOMIC_SEQ_CST)) {
            pthread_mutex_unlock(&window_lock);
            usleep(30000);
            last = seconds();
            continue;
        }
        if (!attached) {
            ANativeWindow_setBuffersGeometry(window, 0, 0, gpu_visual());
            if (gpu_attach(window)) attached = window_generation;
            else alive = false;
        }
        if (alive && gpu_size(&sw, &sh)) {
            height = sh < 720 ? sh : 720; /* слой интерфейса */
            width = height * sw / sh / 2 * 2;
            pthread_mutex_lock(&touch_lock);
            screen_w = (float)sw;
            screen_h = (float)sh;
            pthread_mutex_unlock(&touch_lock);
            double now = seconds();
            float dt = (float)(now - last);
            last = now;
            take_touches(width, height);
            game_update(game, dt);
            if (width * height > capacity) {
                capacity = width * height;
                hud = realloc(hud, (size_t)capacity * 4);
            }
            if (!gpu_frame(game, hud, width, height, dt)) {
                /* контекст пропал: создаём всё заново */
                gpu_shutdown();
                attached = 0;
                alive = ++lost < 3 && !gpu_init();
            } else
                window_changed_flag = false;
        }
        pthread_mutex_unlock(&window_lock);
    }
    pthread_mutex_lock(&window_lock);
    gpu_shutdown();
    pthread_mutex_unlock(&window_lock);
    free(hud);
    return alive;
}

static void *game_loop(void *arg) {
    if (!game) game = game_new(data_path[0] ? data_path : 0);
    audio_open();
    int reason = gpu_init();
    if (!reason) {
        if (gpu_loop()) return 0;
        reason = 8;
    }
    window_changed_flag = true;
    long cores = sysconf(NPROC);
    int threads = cores < 1 ? 4 : cores > 8 ? 8 : (int)cores;
    int height = 270, width = 480, applied = 0, capacity = 0;
    uint32_t *frame = 0, *overlay = 0;
    int hud_capacity = 0;
    double last = seconds();
    float slow = 0.025f;
    while (!__atomic_load_n(&quit_flag, __ATOMIC_SEQ_CST)) {
        audio_check();
        pthread_mutex_lock(&window_lock);
        if (!window || !__atomic_load_n(&running, __ATOMIC_SEQ_CST)) {
            pthread_mutex_unlock(&window_lock);
            usleep(30000);
            last = seconds();
            continue;
        }
        if (window_changed_flag || applied != height) {
            ANativeWindow_setBuffersGeometry(window, 0, 0, 0);
            int sw = ANativeWindow_getWidth(window), sh = ANativeWindow_getHeight(window);
            if (sw < 1) sw = 1;
            if (sh < 1) sh = 1;
            pthread_mutex_lock(&touch_lock);
            screen_w = (float)sw;
            screen_h = (float)sh;
            pthread_mutex_unlock(&touch_lock);
            width = height * sw / sh;
            width = (width < 160 ? 160 : width > 1000 ? 1000 : width) / 2 * 2;
            /* 2 = RGBX_8888; картинку растягивает сама система */
            ANativeWindow_setBuffersGeometry(window, width, height, 2);
            window_changed_flag = false;
            applied = height;
        }
        pthread_mutex_unlock(&window_lock);

        double now = seconds();
        float dt = (float)(now - last);
        last = now;

        take_touches(width, height);
        game_update(game, dt);
        if (width * height > capacity) {
            capacity = width * height;
            frame = realloc(frame, (size_t)capacity * 4);
        }
        double started = seconds();
        game_draw(game, frame, width, height, threads);
        if (width * height > hud_capacity) {
            hud_capacity = width * height;
            overlay = realloc(overlay, (size_t)hud_capacity * 4);
        }
        memset(overlay, 0, (size_t)width * height * 4);
        game_hud(game, overlay, width, height);
        for (int i = 0; i < width * height; i++) {
            uint32_t o = overlay[i];
            if (!o) continue;
            uint32_t p = frame[i], k = 256 - (o >> 24);
            frame[i] = 0xFF000000u | ((((p & 0xFF00FF) * k >> 8) & 0xFF00FF) + (o & 0xFF00FF)) | ((((p & 0xFF00) * k >> 8) & 0xFF00) + (o & 0xFF00));
        }
        char note[48];
        snprintf(note, sizeof note, "БЕЗ ВИДЕОЧИПА, КОД %d", reason);
        draw_text(frame, width, height, 8, height - 14, 1, 0xFFFFFFFF, note);
        slow = slow * 0.95f + (float)(seconds() - started) * 0.05f;

        pthread_mutex_lock(&window_lock);
        if (window && !window_changed_flag) {
            Buffer b;
            if (ANativeWindow_lock(window, &b, 0) == 0) {
                int rows = height < b.height ? height : b.height, cols = width < b.width ? width : b.width;
                for (int y = 0; y < rows; y++) memcpy(b.bits + (size_t)y * b.stride, frame + (size_t)y * width, (size_t)cols * 4);
                ANativeWindow_unlockAndPost(window);
            }
        }
        pthread_mutex_unlock(&window_lock);
        /* подбираем разрешение под скорость телефона */
        if (slow > 0.040f && height > 180) { height -= 45; slow = 0.028f; }
        else if (slow < 0.018f && height < 450) { height += 45; slow = 0.025f; }
    }
    free(frame);
    free(overlay);
    return 0;
}

static void push_touch(int id, int phase, float x, float y) {
    if (ntouches < QUEUE) touches[ntouches++] = (Touch){id, phase, x, y};
}
static int on_input(int fd, int events, void *queue) {
    void *ev = 0;
    while (AInputQueue_getEvent(queue, &ev) >= 0) {
        if (AInputQueue_preDispatchEvent(queue, ev)) continue;
        int handled = 0;
        int32_t source = AInputEvent_getSource(ev);
        if (AInputEvent_getType(ev) == 1 && (source & 0x401) && is_pad_key(AKeyEvent_getKeyCode(ev))) {
            pad_key(AKeyEvent_getKeyCode(ev), AKeyEvent_getAction(ev));
            AInputQueue_finishEvent(queue, ev, 1);
            continue;
        }
        if (AInputEvent_getType(ev) == 2 && (source & 0x10)) { /* стики и триггеры */
            if (AMotionEvent_getAction(ev) == 2) pad_motion(ev);
            AInputQueue_finishEvent(queue, ev, 1);
            continue;
        }
        if (AInputEvent_getType(ev) == 1 && AKeyEvent_getKeyCode(ev) == 4 /* назад */) {
            handled = __atomic_load_n(&takes_back, __ATOMIC_SEQ_CST);
            if (handled && AKeyEvent_getAction(ev) == 1) __atomic_add_fetch(&back_presses, 1, __ATOMIC_SEQ_CST);
        }
        if (AInputEvent_getType(ev) == 2) {
            handled = 1;
            int action = AMotionEvent_getAction(ev), kind = action & 0xff;
            size_t index = (action >> 8) & 0xff, count = AMotionEvent_getPointerCount(ev);
            pthread_mutex_lock(&touch_lock);
            for (size_t i = 0; i < count; i++) {
                int phase = -1;
                if ((kind == 0 || kind == 5) && i == index) phase = PHASE_DOWN;
                else if ((kind == 1 || kind == 6) && i == index) phase = PHASE_UP;
                else if (kind == 2) phase = PHASE_MOVE;
                else if (kind == 3) phase = PHASE_UP;
                if (phase >= 0)
                    push_touch(AMotionEvent_getPointerId(ev, i), phase, AMotionEvent_getX(ev, i) / screen_w, AMotionEvent_getY(ev, i) / screen_h);
            }
            pthread_mutex_unlock(&touch_lock);
        }
        /* громкость и «назад» из главного меню оставляем системе */
        AInputQueue_finishEvent(queue, ev, handled);
    }
    return 1;
}

static void on_resume(ANativeActivity *a) {
    __atomic_store_n(&running, 1, __ATOMIC_SEQ_CST);
    audio_pause(false);
}
static void on_pause(ANativeActivity *a) {
    __atomic_store_n(&running, 0, __ATOMIC_SEQ_CST);
    __atomic_store_n(&suspended, 1, __ATOMIC_SEQ_CST);
    audio_pause(true);
    pthread_mutex_lock(&touch_lock);
    for (int id = 0; id < 10; id++) push_touch(id, PHASE_UP, 0, 0);
    pthread_mutex_unlock(&touch_lock);
    pad_clear();
}
static void lock_window(void) {
    __atomic_add_fetch(&ui_waiting, 1, __ATOMIC_SEQ_CST);
    pthread_mutex_lock(&window_lock);
}
static void unlock_window(void) {
    pthread_mutex_unlock(&window_lock);
    __atomic_sub_fetch(&ui_waiting, 1, __ATOMIC_SEQ_CST);
}
static void on_window_created(ANativeActivity *a, void *w) {
    lock_window();
    window = w;
    window_generation++;
    window_changed_flag = true;
    unlock_window();
}
static void on_window_changed(ANativeActivity *a, void *w) {
    lock_window();
    window_changed_flag = true;
    unlock_window();
}
static void on_window_destroyed(ANativeActivity *a, void *w) {
    /* замок гарантирует, что поток сейчас не рисует в это окно */
    lock_window();
    window = 0;
    window_generation++;
    unlock_window();
}
static void on_input_created(ANativeActivity *a, void *q) { AInputQueue_attachLooper(q, ALooper_forThread(), 1, on_input, q); }
static void on_input_destroyed(ANativeActivity *a, void *q) { AInputQueue_detachLooper(q); }
static void on_destroy(ANativeActivity *a) {
    __atomic_store_n(&quit_flag, 1, __ATOMIC_SEQ_CST);
    if (has_thread) pthread_join(thread, 0);
    has_thread = false;
    audio_close();
}

__attribute__((visibility("default"))) void ANativeActivity_onCreate(ANativeActivity *a, void *state, size_t size) {
    Callbacks *c = a->callbacks;
    c->onResume = on_resume;
    c->onPause = on_pause;
    c->onDestroy = on_destroy;
    c->onNativeWindowCreated = on_window_created;
    c->onNativeWindowResized = on_window_changed;
    c->onNativeWindowRedrawNeeded = on_window_changed;
    c->onNativeWindowDestroyed = on_window_destroyed;
    c->onInputQueueCreated = on_input_created;
    c->onInputQueueDestroyed = on_input_destroyed;
    net_set_activity(a->vm, a->clazz);
    if (a->internalDataPath) snprintf(data_path, sizeof data_path, "%s", a->internalDataPath);
    ANativeActivity_setWindowFlags(a, 0x400 | 0x80, 0); /* полный экран, не гаснет */
    __atomic_store_n(&quit_flag, 0, __ATOMIC_SEQ_CST);
    has_thread = pthread_create(&thread, 0, game_loop, 0) == 0;
}
