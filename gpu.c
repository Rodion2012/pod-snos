/* Трассировка лучей на видеочипе (OpenGL ES 3.0). */
#include "core.h"
#include "gl.h"
#include "gpu.h"
#include "shaders.h"

#define BX (SX / 4)
#define BY (SY / 4)
#define BZ (SZ / 4)
#define MAX_PARTICLES (MAX_DEBRIS + MAX_SMOKE + 8)

enum { P_SCENE, P_TEMPORAL, P_SMOOTH, P_COMPOSE, P_TAA, P_COPY, P_PARTICLE, P_DOWN, P_BLUR, P_FINAL, P_FIGURE, PROGRAMS };

typedef struct { GLuint tex, fbo; int w, h; } Target;

#ifdef __APPLE__
/* iPhone: контекст и экран держит оболочка в ios/main.m */
int ios_gl_create(void);
void ios_gl_destroy(void);
bool ios_gl_attach(void *layer);
void ios_gl_detach(void);
bool ios_gl_size(int *w, int *h);
unsigned ios_gl_fbo(void);
bool ios_gl_present(void);
#endif

static struct {
    EGLDisplay display;
    EGLConfig config;
    EGLContext context;
    EGLSurface pbuffer, surface;
    GLuint program[PROGRAMS];
    GLuint vox, occ, hud, atlas, body_data;
    uint32_t atlas_version[MAX_BODIES];
    int hud_w, hud_h;
    uint32_t hud_stamp;
    uint32_t *hud_old;
    /* размер внутренней картинки */
    int rw, rh, height;
    GLuint light_tex, albedo_tex, extra_tex, scene_fbo;
    GLuint acc_tex[2], meta_tex[2], acc_fbo[2];
    Target smooth[2], composed, taa[2], post, glow[2], wide[2];
    GLuint particle_vao, particle_vbo;
    uint8_t shadow[VOL], wet_shadow[VOL], occupied[BX * BY * BZ];
    bool have_shadow, had_water;
    int wrap[2]; /* где окно мира в текстуре */
    int top;
    int which, frame;
    bool history;
    float prev_pos[3], prev_f[3], prev_r[3], prev_u[3], prev_jitter[2], prev_k;
    float time, exposure, slow;
    int since_resize;
} G;

/* ---------- создание ---------- */
static GLuint compile(GLenum kind, const char *source) {
    GLuint s = glCreateShader(kind);
    glShaderSource(s, 1, &source, 0);
    glCompileShader(s);
    GLint ok = 0;
    glGetShaderiv(s, 0x8B81, &ok);
    if (!ok) {
#ifndef __ANDROID__
        static char log[4000];
        glGetShaderInfoLog(s, sizeof log, 0, log);
        printf("шейдер: %s\n", log);
#endif
        return 0;
    }
    return s;
}
static GLuint link_program(const char *vs, const char *fs) {
    GLuint v = compile(0x8B31, vs), f = compile(0x8B30, fs);
    if (!v || !f) return 0;
    GLuint p = glCreateProgram();
    glAttachShader(p, v);
    glAttachShader(p, f);
    glLinkProgram(p);
    GLint ok = 0;
    glGetProgramiv(p, 0x8B82, &ok);
    glDeleteShader(v);
    glDeleteShader(f);
    if (!ok) {
#ifndef __ANDROID__
        static char log[4000];
        glGetProgramInfoLog(p, sizeof log, 0, log);
        printf("сборка: %s\n", log);
#endif
        return 0;
    }
    return p;
}
static GLuint texture2d(GLenum format, int w, int h, GLenum filter) {
    GLuint t;
    glGenTextures(1, &t);
    glActiveTexture(0x84C0 + 15);
    glBindTexture(0x0DE1, t);
    glTexStorage2D(0x0DE1, 1, format, w, h);
    glTexParameteri(0x0DE1, 0x2801, (GLint)filter);
    glTexParameteri(0x0DE1, 0x2800, (GLint)filter);
    glTexParameteri(0x0DE1, 0x2802, 0x812F);
    glTexParameteri(0x0DE1, 0x2803, 0x812F);
    return t;
}
static GLuint texture3d(int w, int h, int d) {
    GLuint t;
    glGenTextures(1, &t);
    glActiveTexture(0x84C0 + 15);
    glBindTexture(0x806F, t);
    glTexStorage3D(0x806F, 1, 0x8232 /* R8UI */, w, h, d);
    glTexParameteri(0x806F, 0x2801, 0x2600);
    glTexParameteri(0x806F, 0x2800, 0x2600);
    return t;
}
static GLuint framebuffer(const GLuint *tex, int n) {
    GLuint f;
    glGenFramebuffers(1, &f);
    glBindFramebuffer(0x8D40, f);
    GLenum list[4];
    for (int i = 0; i < n; i++) {
        list[i] = 0x8CE0 + i;
        glFramebufferTexture2D(0x8D40, list[i], 0x0DE1, tex[i], 0);
    }
    glDrawBuffers(n, list);
    return glCheckFramebufferStatus(0x8D40) == 0x8CD5 ? f : 0;
}
static bool target(Target *t, int w, int h) {
    t->w = w;
    t->h = h;
    t->tex = texture2d(0x881A /* RGBA16F */, w, h, 0x2601);
    t->fbo = framebuffer(&t->tex, 1);
    return t->fbo != 0;
}
static void drop_target(Target *t) {
    if (t->tex) glDeleteTextures(1, &t->tex);
    if (t->fbo) glDeleteFramebuffers(1, &t->fbo);
    *t = (Target){0};
}
static void drop_targets(void) {
    GLuint tex[7] = {G.light_tex, G.albedo_tex, G.extra_tex, G.acc_tex[0], G.acc_tex[1], G.meta_tex[0], G.meta_tex[1]};
    GLuint fbo[3] = {G.scene_fbo, G.acc_fbo[0], G.acc_fbo[1]};
    if (G.rw) {
        glDeleteTextures(7, tex);
        glDeleteFramebuffers(3, fbo);
    }
    Target *all[] = {&G.smooth[0], &G.smooth[1], &G.composed, &G.taa[0], &G.taa[1], &G.post, &G.glow[0], &G.glow[1], &G.wide[0], &G.wide[1]};
    for (int i = 0; i < 10; i++) drop_target(all[i]);
    G.rw = G.rh = 0;
}
static bool make_targets(int w, int h) {
    drop_targets();
    G.rw = w;
    G.rh = h;
    G.light_tex = texture2d(0x881A, w, h, 0x2600);
    G.albedo_tex = texture2d(0x8058 /* RGBA8 */, w, h, 0x2600);
    G.extra_tex = texture2d(0x881A, w, h, 0x2600);
    GLuint scene[3] = {G.light_tex, G.albedo_tex, G.extra_tex};
    G.scene_fbo = framebuffer(scene, 3);
    bool ok = G.scene_fbo != 0;
    for (int i = 0; i < 2; i++) {
        G.acc_tex[i] = texture2d(0x881A, w, h, 0x2600);
        G.meta_tex[i] = texture2d(0x8058, w, h, 0x2600);
        GLuint pair[2] = {G.acc_tex[i], G.meta_tex[i]};
        G.acc_fbo[i] = framebuffer(pair, 2);
        ok = ok && G.acc_fbo[i];
        ok = ok && target(&G.smooth[i], w, h) && target(&G.taa[i], w, h);
        ok = ok && target(&G.glow[i], w / 4, h / 4) && target(&G.wide[i], w / 12, h / 12);
    }
    ok = ok && target(&G.composed, w, h) && target(&G.post, w, h);
    G.history = false;
    return ok;
}

static bool has_extension(const char *want) {
    GLint n = 0;
    glGetIntegerv(0x821D, &n);
    for (int i = 0; i < n; i++) {
        const char *e = (const char *)glGetStringi(0x1F03, (GLuint)i);
        if (!e) continue;
        int k = 0;
        while (want[k] && e[k] == want[k]) k++;
        if (!want[k] && !e[k]) return true;
    }
    return false;
}

static int create_context(void) {
#ifdef __APPLE__
    return ios_gl_create();
#endif
#if defined(__ANDROID__) || defined(HARNESS)
    G.display = eglGetDisplay(0);
    EGLint types = 0x4 | 0x1; /* окно и буфер в памяти */
#else
    G.display = eglGetPlatformDisplay(0x31DD /* surfaceless */, 0, 0);
    EGLint types = 0x1;
#endif
    if (!G.display || !eglInitialize(G.display, 0, 0)) return 1;
    const EGLint want[] = {0x3040, 0x40, 0x3033, types, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3038};
    EGLint count = 0;
    if (!eglChooseConfig(G.display, want, &G.config, 1, &count) || count < 1) return 2;
    const EGLint version[] = {0x3098, 3, 0x3038};
    G.context = eglCreateContext(G.display, G.config, 0, version);
    if (!G.context) return 3;
    const EGLint size[] = {0x3057, 4, 0x3056, 4, 0x3038};
    G.pbuffer = eglCreatePbufferSurface(G.display, G.config, size);
    if (!G.pbuffer || !eglMakeCurrent(G.display, G.pbuffer, G.pbuffer, G.context)) return 4;
    return 0;
}

int gpu_init(void) {
    memset(&G, 0, sizeof G);
    int bad = create_context();
    if (bad) { gpu_shutdown(); return bad; }
    if (!has_extension("GL_EXT_color_buffer_float") && !has_extension("GL_EXT_color_buffer_half_float")) { gpu_shutdown(); return 5; }
    const char *sources[PROGRAMS][2] = {
        {screen_vs, scene_fs}, {screen_vs, temporal_fs}, {screen_vs, smooth_fs}, {screen_vs, compose_fs}, {screen_vs, taa_fs},
        {screen_vs, copy_fs}, {particle_vs, particle_fs}, {screen_vs, down_fs}, {screen_vs, blur_fs}, {screen_vs, final_fs}, {screen_vs, figure_fs}};
    for (int i = 0; i < PROGRAMS; i++) {
        G.program[i] = link_program(sources[i][0], sources[i][1]);
        if (!G.program[i]) { gpu_shutdown(); return 10 + i; }
    }
    glPixelStorei(0x0CF5, 1);
    GLint largest = 0;
    glGetIntegerv(0x8073 /* MAX_3D_TEXTURE_SIZE */, &largest);
    if (largest < SX) { gpu_shutdown(); return 9; }
    G.vox = texture3d(SX, SZ, SY);
    G.occ = texture3d(BX, BZ, BY);
    G.atlas = texture3d(SLOT * 4, SLOT * 4, SLOT * 4);
    G.body_data = texture2d(0x8814 /* RGBA32F */, 6, MAX_BODIES, 0x2600);
    glGenVertexArrays(1, &G.particle_vao);
    glBindVertexArray(G.particle_vao);
    glGenBuffers(1, &G.particle_vbo);
    glBindBuffer(0x8892, G.particle_vbo);
    for (int i = 0; i < 3; i++) {
        glEnableVertexAttribArray((GLuint)i);
        glVertexAttribPointer((GLuint)i, i == 2 ? 1 : 4, 0x1406, 0, 9 * sizeof(float), (const void *)(uintptr_t)(i * 4 * sizeof(float)));
        glVertexAttribDivisor((GLuint)i, 1);
    }
    glBindVertexArray(0);
    if (!make_targets(64, 64)) { gpu_shutdown(); return 6; }
    if (glGetError()) { gpu_shutdown(); return 7; }
    G.height = 432;
    G.exposure = 1;
    G.slow = 0.028f;
    return 0;
}

void gpu_shutdown(void) {
#ifdef __APPLE__
    ios_gl_destroy();
#endif
#ifndef __APPLE__
    if (G.display) {
        eglMakeCurrent(G.display, 0, 0, 0);
        if (G.surface) eglDestroySurface(G.display, G.surface);
        if (G.pbuffer) eglDestroySurface(G.display, G.pbuffer);
        if (G.context) eglDestroyContext(G.display, G.context);
    }
#endif
    free(G.hud_old);
    memset(&G, 0, sizeof G);
}

int gpu_visual(void) {
#ifdef __APPLE__
    return 0;
#endif
    EGLint format = 0;
    eglGetConfigAttrib(G.display, G.config, 0x302E, &format);
    return format;
}

bool gpu_attach(void *window) {
#ifdef __APPLE__
    if (!ios_gl_attach(window)) return false;
    G.surface = (EGLSurface)1;
    G.history = false;
    return true;
#endif
    G.surface = eglCreateWindowSurface(G.display, G.config, window, 0);
    if (!G.surface) return false;
    if (!eglMakeCurrent(G.display, G.surface, G.surface, G.context)) {
        eglDestroySurface(G.display, G.surface);
        G.surface = 0;
        eglMakeCurrent(G.display, G.pbuffer, G.pbuffer, G.context);
        return false;
    }
    G.history = false;
    return true;
}
void gpu_detach(void) {
#ifdef __APPLE__
    ios_gl_detach();
    G.surface = 0;
    return;
#endif
    if (!G.surface) return;
    eglMakeCurrent(G.display, G.pbuffer, G.pbuffer, G.context);
    eglDestroySurface(G.display, G.surface);
    G.surface = 0;
}
bool gpu_size(int *w, int *h) {
#ifdef __APPLE__
    return G.surface && ios_gl_size(w, h);
#endif
    EGLint a = 0, b = 0;
    if (!G.surface || !eglQuerySurface(G.display, G.surface, 0x3057, &a) || !eglQuerySurface(G.display, G.surface, 0x3056, &b)) return false;
    *w = a;
    *h = b;
    return a > 0 && b > 0;
}

/* ---------- мир ---------- */
/* в видеопамять уходят только изменившиеся куски слоёв.
   Текстура мира лежит «по кругу»: клетка окна (x, z) хранится в ((x + wx) mod SX, (z + wz) mod SZ). Когда окно сдвигается на кусок,
   старые клетки остаются на месте, и переписывается только новая полоса, а не весь мир. */
#define SEG 128
static void upload_world(const World *w) {
    glActiveTexture(0x84C0 + 15);
    glBindTexture(0x806F, G.vox);
    int top = w->top < SY ? w->top : SY;
    if (top > G.top) G.top = top;
    bool water = w->nwet > 0 || G.had_water; /* без воды сравнивать нечего */
    G.had_water = w->nwet > 0;
    int offx = ((w->ox % SX) + SX) % SX, offz = ((w->oz % SZ) + SZ) % SZ;
    G.wrap[0] = offx;
    G.wrap[1] = offz;
    static uint8_t mix[SX * SZ];
    int segs = SX / SEG, bs0[BY], bs1[BY], bz0[BY], bz1[BY];
    for (int b = 0; b < BY; b++) { bs0[b] = segs; bs1[b] = -1; bz0[b] = SZ; bz1[b] = -1; }
    glPixelStorei(0x0CF2 /* UNPACK_ROW_LENGTH */, SX);
    for (int y = 0; y < (G.have_shadow ? G.top : SY); y++) {
        const uint8_t *layer = &w->v[(size_t)y * SX * SZ], *wet = &w->water[(size_t)y * SX * SZ];
        uint8_t *old = &G.shadow[(size_t)y * SX * SZ], *old_wet = &G.wet_shadow[(size_t)y * SX * SZ];
        int s0 = segs, s1 = -1, first = SZ, last = -1;
        for (int tz = 0; tz < SZ; tz++) {
            int z = tz - offz;
            if (z < 0) z += SZ;
            for (int s = 0; s < segs; s++) {
                int x = s * SEG - offx;
                if (x < 0) x += SX;
                const uint8_t *src = layer + (size_t)z * SX + x, *sw = wet + (size_t)z * SX + x;
                uint8_t *dst = old + (size_t)tz * SX + s * SEG, *dw = old_wet + (size_t)tz * SX + s * SEG;
                if (G.have_shadow && !memcmp(src, dst, SEG) && (!water || !memcmp(sw, dw, SEG))) continue;
                memcpy(dst, src, SEG);
                memcpy(dw, sw, SEG);
                if (s < s0) s0 = s;
                if (s > s1) s1 = s;
                if (tz < first) first = tz;
                if (tz > last) last = tz;
            }
        }
        if (last < 0) continue;
        /* в текстуре в одной клетке и кубики, и вода (64 + уровень) */
        for (int tz = first; tz <= last; tz++)
            for (int tx = s0 * SEG; tx < (s1 + 1) * SEG; tx++) {
                size_t i = (size_t)tz * SX + tx;
                mix[i] = old[i] ? old[i] : old_wet[i] ? (uint8_t)(64 + old_wet[i]) : 0;
            }
        glTexSubImage3D(0x806F, 0, s0 * SEG, first, y, (s1 - s0 + 1) * SEG, last - first + 1, 1, 0x8D94 /* RED_INTEGER */, 0x1401,
                        mix + (size_t)first * SX + s0 * SEG);
        int b = y / 4;
        if (s0 < bs0[b]) bs0[b] = s0;
        if (s1 > bs1[b]) bs1[b] = s1;
        if (first < bz0[b]) bz0[b] = first;
        if (last > bz1[b]) bz1[b] = last;
    }
    G.have_shadow = true;
    /* карта занятых блоков 4x4x4: пересчитываем только там, где что-то менялось */
    glBindTexture(0x806F, G.occ);
    glPixelStorei(0x0CF2, BX);
    for (int b = 0; b < BY; b++) {
        if (bs1[b] < 0) continue;
        uint8_t *o = &G.occupied[(size_t)b * BX * BZ];
        int xb0 = bs0[b] * SEG / 4, xb1 = (bs1[b] + 1) * SEG / 4 - 1, zb0 = bz0[b] / 4, zb1 = bz1[b] / 4;
        for (int bz = zb0; bz <= zb1; bz++)
            for (int bx = xb0; bx <= xb1; bx++) {
                uint8_t any = 0;
                for (int yy = b * 4; yy < b * 4 + 4; yy++)
                    for (int dz = 0; dz < 4; dz++) {
                        size_t i = (size_t)yy * SX * SZ + (size_t)(bz * 4 + dz) * SX + bx * 4;
                        any |= G.shadow[i] | G.shadow[i + 1] | G.shadow[i + 2] | G.shadow[i + 3] | G.wet_shadow[i] | G.wet_shadow[i + 1]
                               | G.wet_shadow[i + 2] | G.wet_shadow[i + 3];
                    }
                o[(size_t)bz * BX + bx] = any != 0;
            }
        glTexSubImage3D(0x806F, 0, xb0, zb0, b, xb1 - xb0 + 1, zb1 - zb0 + 1, 1, 0x8D94, 0x1401, o + (size_t)zb0 * BX + xb0);
    }
    glPixelStorei(0x0CF2, 0);
}

/* для проверок: следующий кадр записывает весь мир заново */
void gpu_force_upload(void) { G.have_shadow = false; }

/* ---------- кадр ---------- */
static void use(int program) { glUseProgram(G.program[program]); }
static GLint at(int program, const char *name) { return glGetUniformLocation(G.program[program], name); }
static void bind(int program, const char *name, int unit, GLenum kind, GLuint tex) {
    glActiveTexture(0x84C0 + unit);
    glBindTexture(kind, tex);
    glUniform1i(at(program, name), unit);
}
static void set3(int p, const char *name, const float v[3]) { glUniform3f(at(p, name), v[0], v[1], v[2]); }
static void camera_uniforms(int p, const View *v, const float f[3], const float r[3], const float u[3], const float jitter[2]) {
    set3(p, "uCam", v->cam.pos);
    set3(p, "uF", f);
    set3(p, "uR", r);
    set3(p, "uU", u);
    set3(p, "uPrevCam", G.prev_pos);
    set3(p, "uPF", G.prev_f);
    set3(p, "uPR", G.prev_r);
    set3(p, "uPU", G.prev_u);
    glUniform2f(at(p, "uRes"), (float)G.rw, (float)G.rh);
    glUniform2f(at(p, "uJitter"), jitter[0], jitter[1]);
    glUniform2f(at(p, "uPrevJitter"), G.prev_jitter[0], G.prev_jitter[1]);
}
static void draw_to(GLuint fbo, int w, int h) {
#ifdef __APPLE__
    if (!fbo) fbo = ios_gl_fbo(); /* на iPhone «экран» — это буфер, а не нулевой кадр */
#endif
    glBindFramebuffer(0x8D40, fbo);
    glViewport(0, 0, w, h);
}
static void full_screen(void) { glDrawArrays(0x0004, 0, 3); }

static float halton(int i, int base) {
    float f = 1, r = 0;
    for (; i > 0; i /= base) {
        f /= (float)base;
        r += f * (float)(i % base);
    }
    return r;
}
static float linear(float c) {
    float x = c / 255.0f;
    return x * x * (0.25f + 0.75f * x); /* близко к гамме 2.2 */
}

static int particles(const View *v, const float f[3], float out[][9]) {
    const World *w = v->world;
    int n = 0;
    for (int i = 0; i < w->ndebris && n < MAX_PARTICLES; i++) {
        const Debris *d = &w->debris[i];
        float c[3];
        material_color(d->mat, c);
        if (d->mat == WATER) { c[0] = 0.62f; c[1] = 0.78f; c[2] = 0.88f; } /* брызги светлее самой воды */
        float *p = out[n++];
        memcpy(p, d->pos, 12);
        p[3] = d->mat == WATER ? 0.24f : 0.32f;
        for (int k = 0; k < 3; k++) p[4 + k] = linear(c[k]) * 1.7f;
        p[7] = 1;
        p[8] = 0;
    }
    for (int i = 0; i < v->ngrenades && n < MAX_PARTICLES; i++) {
        float *p = out[n++];
        memcpy(p, v->grenade[i], 12);
        p[3] = v->rocket[i] ? 0.6f : 0.55f;
        if (v->rocket[i]) { p[4] = 9.0f; p[5] = 4.0f; p[6] = 0.8f; }
        else { p[4] = 0.1f; p[5] = 0.18f; p[6] = 0.07f; }
        p[7] = 1;
        p[8] = 0;
    }
    /* дым — от дальнего к ближнему */
    int order[MAX_SMOKE];
    float depth[MAX_SMOKE];
    int ns = 0;
    for (int i = 0; i < w->nsmoke; i++) {
        const Puff *s = &w->smoke[i];
        float z = 0;
        for (int k = 0; k < 3; k++) z += (s->pos[k] - v->cam.pos[k]) * f[k];
        int k = ns++;
        while (k > 0 && depth[k - 1] < z) {
            depth[k] = depth[k - 1];
            order[k] = order[k - 1];
            k--;
        }
        depth[k] = z;
        order[k] = i;
    }
    for (int q = 0; q < ns && n < MAX_PARTICLES; q++) {
        const Puff *s = &w->smoke[order[q]];
        float age = clampf(s->life / s->max, 0, 1);
        float *p = out[n++];
        memcpy(p, s->pos, 12);
        p[3] = s->radius * 1.15f;
        if (s->fire) {
            float hot = age * age * age;
            p[4] = 0.08f + hot * 9; p[5] = 0.06f + hot * 3.6f; p[6] = 0.05f + hot * 0.8f;
        } else { p[4] = 0.42f; p[5] = 0.36f; p[6] = 0.29f; }
        p[7] = (age < 0.75f ? age : 0.75f) * (s->fire ? 1.0f : 0.75f);
        p[8] = 1;
    }
    return n;
}

#define NEAR_LAMPS 32
/* ламп в городе много: в шейдер идут только ближайшие к камере */
static void lamp_uniforms(const World *w, const float eye[3]) {
    static float lamps[NEAR_LAMPS][4], zones[NEAR_LAMPS][4];
    int pick[NEAR_LAMPS], n = 0, count = 0;
    float far[NEAR_LAMPS];
    for (int i = 0; i < w->nlamps; i++) {
        const int *l = w->lamp[i];
        if (get_voxel(w, l[0], l[1], l[2]) != LAMP) continue;
        float d = 0;
        for (int k = 0; k < 3; k++) d += (l[k] - eye[k]) * (l[k] - eye[k]);
        if (d > 160.0f * 160.0f || (count == NEAR_LAMPS && d >= far[count - 1])) continue;
        int at = count < NEAR_LAMPS ? count++ : count - 1;
        while (at > 0 && far[at - 1] > d) { far[at] = far[at - 1]; pick[at] = pick[at - 1]; at--; }
        far[at] = d;
        pick[at] = i;
    }
    for (int j = 0; j < count; j++) {
        const int *l = w->lamp[pick[j]];
        for (int k = 0; k < 3; k++) lamps[n][k] = l[k] + 0.5f;
        zones[n][0] = zones[n][1] = -1e6f;
        zones[n][2] = zones[n][3] = 1e6f;
        for (int r = 0; r < w->nregions; r++) {
            const Region *g = &w->region[r];
            if (l[0] >= g->x0 && l[0] <= g->x1 && l[2] >= g->z0 && l[2] <= g->z1) {
                zones[n][0] = (float)g->x0; zones[n][1] = (float)g->z0;
                zones[n][2] = (float)g->x1 + 1; zones[n][3] = (float)g->z1 + 1;
                break;
            }
        }
        n++;
    }
    glUniform1i(at(P_SCENE, "uNumLamps"), n);
    if (n) {
        glUniform4fv(at(P_SCENE, "uLamps"), n, &lamps[0][0]);
        glUniform4fv(at(P_SCENE, "uZones"), n, &zones[0][0]);
    }
}

/* тела: сетка уходит в память только когда меняется форма, положение — каждый кадр */
static void body_uniforms(const World *w) {
    static float data[MAX_BODIES][24];
    float all_lo[3] = {1e9f, 1e9f, 1e9f}, all_hi[3] = {-1e9f, -1e9f, -1e9f};
    int n = 0;
    for (int i = 0; i < MAX_BODIES; i++) {
        const Body *b = &w->body[i];
        if (!b->used) continue;
        if (G.atlas_version[i] != b->version) {
            glActiveTexture(0x84C0 + 15);
            glBindTexture(0x806F, G.atlas);
            glTexSubImage3D(0x806F, 0, i % 4 * SLOT, i / 4 % 4 * SLOT, i / 16 * SLOT, b->w, b->h, b->d, 0x8D94, 0x1401, b->vox);
            G.atlas_version[i] = b->version;
        }
        float *d = data[n];
        memcpy(d, b->pos, 12);
        d[3] = (float)i;
        memcpy(d + 4, b->q, 16);
        memcpy(d + 8, b->com, 12);
        d[11] = (float)b->d;
        d[12] = b->asleep ? 0 : 1;
        for (int k = 0; k < 3; k++) {
            d[16 + k] = b->lo[k];
            d[20 + k] = b->hi[k];
            if (b->lo[k] < all_lo[k]) all_lo[k] = b->lo[k];
            if (b->hi[k] > all_hi[k]) all_hi[k] = b->hi[k];
        }
        d[19] = (float)b->w;
        d[23] = (float)b->h;
        n++;
    }
    glUniform1i(at(P_SCENE, "uNumBodies"), n);
    bind(P_SCENE, "uAtlas", 2, 0x806F, G.atlas);
    bind(P_SCENE, "uBodyData", 3, 0x0DE1, G.body_data);
    if (!n) return;
    glActiveTexture(0x84C0 + 15);
    glBindTexture(0x0DE1, G.body_data);
    glTexSubImage2D(0x0DE1, 0, 0, 0, 6, n, 0x1908, 0x1406, data);
    set3(P_SCENE, "uAllLo", all_lo);
    set3(P_SCENE, "uAllHi", all_hi);
}

static void upload_hud(const uint32_t *hud, int w, int h) {
    size_t bytes = (size_t)w * h * 4;
    bool fresh = false;
    if (w != G.hud_w || h != G.hud_h) {
        if (G.hud) glDeleteTextures(1, &G.hud);
        G.hud = texture2d(0x8058, w, h, 0x2601);
        G.hud_old = realloc(G.hud_old, bytes);
        G.hud_w = w;
        G.hud_h = h;
        fresh = true;
    }
    if (!fresh && !memcmp(hud, G.hud_old, bytes)) return;
    memcpy(G.hud_old, hud, bytes);
    glActiveTexture(0x84C0 + 15);
    glBindTexture(0x0DE1, G.hud);
    glTexSubImage2D(0x0DE1, 0, 0, 0, w, h, 0x1908, 0x1401, hud);
}

static void render_view(const View *v, int sw, int sh, GLuint output, float dt) {
    const World *w = v->world;
    /* быстро: маленькая картинка; красиво: крупная; авто: по скорости */
    int chosen = v->quality == 1 ? 324 : v->quality == 2 ? 756 : G.height;
    int want_h = chosen < sh ? chosen : sh;
    int want_w = (want_h * sw / sh + 2) / 4 * 4;
    want_h = want_h / 4 * 4;
    if (want_w != G.rw || want_h != G.rh) make_targets(want_w, want_h);
    upload_world(w);

    float f[3], r[3], u[3];
    camera_basis(&v->cam, f, r, u);
    /* обзор шире или уже обычного: вместо отдельной константы в каждом шейдере растягиваем базисные векторы.
       Для лучей их умножаем на k, а для обратной проекции (прошлый кадр, частицы, солнце) делим. */
    float kf = (v->cam.fov > 0 ? v->cam.fov : FOV) / FOV, rk[3], uk[3], rn[3], un[3];
    for (int k = 0; k < 3; k++) { rk[k] = r[k] * kf; uk[k] = u[k] * kf; rn[k] = r[k] / kf; un[k] = u[k] / kf; }
    if (fabsf(kf - G.prev_k) > 1e-4f) G.history = false;
    G.frame++;
    G.time += dt;
    float jitter[2] = {halton(G.frame % 8 + 1, 2) - 0.5f, halton(G.frame % 8 + 1, 3) - 0.5f};
    float sun[3] = {w->sun[0], w->sun[1], w->sun[2]};
    float len = sqrtf(sun[0] * sun[0] + sun[1] * sun[1] + sun[2] * sun[2]);
    for (int k = 0; k < 3; k++) sun[k] /= len;
    /* после прыжка камеры прошлые кадры не годятся */
    float jump = 0;
    for (int k = 0; k < 3; k++) jump += (v->cam.pos[k] - G.prev_pos[k]) * (v->cam.pos[k] - G.prev_pos[k]);
    if (jump > 100) G.history = false;
    int now = G.which, was = !G.which;

    glDisable(0x0BE2);
    glBindVertexArray(0);
    draw_to(G.scene_fbo, G.rw, G.rh);
    use(P_SCENE);
    bind(P_SCENE, "uVox", 0, 0x806F, G.vox);
    bind(P_SCENE, "uOcc", 1, 0x806F, G.occ);
    camera_uniforms(P_SCENE, v, f, rk, uk, jitter);
    set3(P_SCENE, "uSun", sun);
    glUniform2f(at(P_SCENE, "uWrap"), (float)G.wrap[0], (float)G.wrap[1]);
    glUniform1i(at(P_SCENE, "uGround"), w->ground);
    glUniform1i(at(P_SCENE, "uFrame"), G.frame);
    glUniform1i(at(P_SCENE, "uRays"), v->rays);
    glUniform1i(at(P_SCENE, "uUnder"), v->under);
    glUniform1f(at(P_SCENE, "uTime"), G.time);
    glUniform1f(at(P_SCENE, "uTop"), (float)(w->top < SY ? w->top : SY));
    lamp_uniforms(w, v->cam.pos);
    body_uniforms(w);
    float flash[5][4];
    int nflash = 0;
    for (int i = 0; i < w->nflash; i++, nflash++) {
        memcpy(flash[nflash], w->flash[i].pos, 12);
        flash[nflash][3] = w->flash[i].life;
    }
    /* пожар сам освещает всё вокруг мерцающим светом */
    for (int k = 0; k < 2 && w->nburn > k * 40; k++, nflash++) {
        int c = w->burn[(size_t)w->nburn * (2 * k + 1) / 4].i;
        flash[nflash][0] = (float)(c % SX) + 0.5f;
        flash[nflash][1] = (float)(c / (SX * SZ)) + 2.0f;
        flash[nflash][2] = (float)(c / SX % SZ) + 0.5f;
        flash[nflash][3] = 0.2f + 0.045f * sinf(G.time * 17 + k * 2) + 0.03f * sinf(G.time * 31);
    }
    glUniform1i(at(P_SCENE, "uNumFlash"), nflash);
    if (nflash) glUniform4fv(at(P_SCENE, "uFlash"), nflash, &flash[0][0]);
    full_screen();

    draw_to(G.acc_fbo[now], G.rw, G.rh);
    use(P_TEMPORAL);
    bind(P_TEMPORAL, "uLight", 0, 0x0DE1, G.light_tex);
    bind(P_TEMPORAL, "uAlbedo", 1, 0x0DE1, G.albedo_tex);
    bind(P_TEMPORAL, "uHist", 2, 0x0DE1, G.acc_tex[was]);
    bind(P_TEMPORAL, "uMeta", 3, 0x0DE1, G.meta_tex[was]);
    camera_uniforms(P_TEMPORAL, v, f, rk, uk, jitter);
    glUniform1i(at(P_TEMPORAL, "uValid"), G.history);
    full_screen();

    use(P_SMOOTH);
    bind(P_SMOOTH, "uAlbedo", 1, 0x0DE1, G.albedo_tex);
    bind(P_SMOOTH, "uMeta", 3, 0x0DE1, G.meta_tex[now]);
    camera_uniforms(P_SMOOTH, v, f, rk, uk, jitter);
    GLuint from = G.acc_tex[now];
    const int steps[3] = {1, 2, 4};
    for (int i = 0; i < 3; i++) {
        draw_to(G.smooth[i & 1].fbo, G.rw, G.rh);
        bind(P_SMOOTH, "uLight", 0, 0x0DE1, from);
        glUniform1i(at(P_SMOOTH, "uStep"), steps[i]);
        full_screen();
        from = G.smooth[i & 1].tex;
    }

    draw_to(G.composed.fbo, G.rw, G.rh);
    use(P_COMPOSE);
    bind(P_COMPOSE, "uLight", 0, 0x0DE1, from);
    bind(P_COMPOSE, "uAlbedo", 1, 0x0DE1, G.albedo_tex);
    bind(P_COMPOSE, "uExtra", 2, 0x0DE1, G.extra_tex);
    camera_uniforms(P_COMPOSE, v, f, rk, uk, jitter);
    set3(P_COMPOSE, "uSun", sun);
    {
        float fg[4] = {-1e5f, -1e5f, 1e5f, 1e5f};
        if (w->fog_on) memcpy(fg, w->fog, sizeof fg);
        glUniform4fv(at(P_COMPOSE, "uFog"), 1, fg);
    }
    full_screen();

    draw_to(G.taa[now].fbo, G.rw, G.rh);
    use(P_TAA);
    bind(P_TAA, "uColor", 0, 0x0DE1, G.composed.tex);
    bind(P_TAA, "uHist", 1, 0x0DE1, G.taa[was].tex);
    camera_uniforms(P_TAA, v, f, rk, uk, jitter);
    glUniform1i(at(P_TAA, "uValid"), G.history);
    full_screen();

    draw_to(G.post.fbo, G.rw, G.rh);
    use(P_COPY);
    bind(P_COPY, "uColor", 0, 0x0DE1, G.taa[now].tex);
    full_screen();

    if (v->figure) { /* игрок от третьего лица: рисуем поверх готовой картинки, расстояние берём из неё же */
        use(P_FIGURE);
        bind(P_FIGURE, "uScene", 0, 0x0DE1, G.taa[now].tex);
        const float nojit[2] = {0, 0};
        camera_uniforms(P_FIGURE, v, f, rk, uk, nojit);
        set3(P_FIGURE, "uFeet", v->fig_pos);
        set3(P_FIGURE, "uSide", v->fig_side);
        set3(P_FIGURE, "uAhead", v->fig_ahead);
        set3(P_FIGURE, "uSun", sun);
        glUniform1f(at(P_FIGURE, "uSwing"), v->fig_swing);
        glEnable(0x0BE2);
        glBlendFunc(1, 0x0303);
        glColorMask(1, 1, 1, 0);
        full_screen();
        glColorMask(1, 1, 1, 1);
        glDisable(0x0BE2);
    }

    static float list[MAX_PARTICLES][9];
    int np = particles(v, f, list);
    if (np) {
        glBindVertexArray(G.particle_vao);
        glBindBuffer(0x8892, G.particle_vbo);
        glBufferData(0x8892, (GLsizeiptr)(np * sizeof list[0]), list, 0x88E0);
        use(P_PARTICLE);
        bind(P_PARTICLE, "uScene", 0, 0x0DE1, G.taa[now].tex);
        set3(P_PARTICLE, "uCam", v->cam.pos);
        set3(P_PARTICLE, "uF", f);
        set3(P_PARTICLE, "uR", rn);
        set3(P_PARTICLE, "uU", un);
        glUniform2f(at(P_PARTICLE, "uRes"), (float)G.rw, (float)G.rh);
        glEnable(0x0BE2);
        glBlendFunc(1, 0x0303);
        glColorMask(1, 1, 1, 0); /* в прозрачности лежит расстояние */
        glDrawArraysInstanced(0x0005, 0, 4, np);
        glColorMask(1, 1, 1, 1);
        glDisable(0x0BE2);
        glBindVertexArray(0);
    }

    /* свечение: маленькое и широкое */
    Target *chain[2] = {G.glow, G.wide};
    GLuint source = G.post.tex;
    int source_w = G.rw, source_h = G.rh;
    for (int c = 0; c < 2; c++) {
        Target *t = chain[c];
        draw_to(t[0].fbo, t[0].w, t[0].h);
        use(P_DOWN);
        bind(P_DOWN, "uColor", 0, 0x0DE1, source);
        glUniform2f(at(P_DOWN, "uTexel"), (c ? 1.0f : 1.0f) / (float)source_w, 1.0f / (float)source_h);
        glUniform2f(at(P_DOWN, "uOut"), (float)t[0].w, (float)t[0].h);
        glUniform1f(at(P_DOWN, "uCut"), c ? 0.0f : 1.3f);
        full_screen();
        use(P_BLUR);
        for (int i = 0; i < 2; i++) {
            draw_to(t[!i].fbo, t[0].w, t[0].h);
            bind(P_BLUR, "uColor", 0, 0x0DE1, t[i].tex);
            glUniform2f(at(P_BLUR, "uOut"), (float)t[0].w, (float)t[0].h);
            glUniform2f(at(P_BLUR, "uDir"), i ? 0 : 1.0f / (float)t[0].w, i ? 1.0f / (float)t[0].h : 0);
            full_screen();
        }
        source = t[0].tex;
        source_w = t[0].w;
        source_h = t[0].h;
    }

    /* в помещении глаз привыкает к темноте */
    float target_exposure = 0.82f;
    int cx = (int)v->cam.pos[0], cy = (int)v->cam.pos[1], cz = (int)v->cam.pos[2];
    for (int k = 2; k < 24; k++)
        if (get_voxel(w, cx, cy + k, cz) != AIR) { target_exposure = 0.9f; break; }
    G.exposure += (target_exposure - G.exposure) * clampf(dt * 3, 0, 1);

    float z = sun[0] * f[0] + sun[1] * f[1] + sun[2] * f[2];
    float sx = 0.5f, sy = 0.5f, strength = 0;
    if (z > 0.15f) {
        float asp = (float)G.rw / (float)G.rh;
        sx = 0.5f + 0.5f * (sun[0] * rn[0] + sun[1] * rn[1] + sun[2] * rn[2]) / (z * FOV * asp);
        sy = 0.5f + 0.5f * (sun[0] * un[0] + sun[1] * un[1] + sun[2] * un[2]) / (z * FOV);
        strength = clampf((z - 0.15f) * 2.5f, 0, 1);
    }

    draw_to(output, sw, sh);
    use(P_FINAL);
    bind(P_FINAL, "uColor", 0, 0x0DE1, G.post.tex);
    bind(P_FINAL, "uGlow", 1, 0x0DE1, G.glow[0].tex);
    bind(P_FINAL, "uWide", 2, 0x0DE1, G.wide[0].tex);
    bind(P_FINAL, "uHud", 3, 0x0DE1, G.hud);
    glUniform2f(at(P_FINAL, "uScreen"), (float)sw, (float)sh);
    glUniform2f(at(P_FINAL, "uRes"), (float)G.rw, (float)G.rh);
    glUniform3f(at(P_FINAL, "uSunPos"), sx, sy, strength);
    glUniform1f(at(P_FINAL, "uExposure"), G.exposure);
    glUniform1f(at(P_FINAL, "uBlur"), v->blur ? 1.0f : 0.0f);
    glUniform3f(at(P_FINAL, "uAnalog"), v->analog, v->noise, G.time);
    full_screen();

    G.which = was;
    G.history = true;
    memcpy(G.prev_pos, v->cam.pos, 12);
    memcpy(G.prev_f, f, 12);
    memcpy(G.prev_r, rn, 12);
    memcpy(G.prev_u, un, 12);
    G.prev_k = kf;
    memcpy(G.prev_jitter, jitter, 8);
}

bool gpu_frame(Game *game, uint32_t *hud, int hud_w, int hud_h, float dt) {
    int sw, sh;
    if (!gpu_size(&sw, &sh)) return true;
    uint32_t stamp = game_hud_stamp(game, hud_w, hud_h);
    if (stamp != G.hud_stamp || hud_w != G.hud_w || hud_h != G.hud_h) {
        memset(hud, 0, (size_t)hud_w * hud_h * 4);
        game_hud(game, hud, hud_w, hud_h);
        upload_hud(hud, hud_w, hud_h);
        G.hud_stamp = stamp;
    }
    View v;
    game_view(game, &v);
    render_view(&v, sw, sh, 0, dt);
#ifdef __APPLE__
    if (!ios_gl_present()) return false;
#else
    if (!eglSwapBuffers(G.display, G.surface)) return eglGetError() != 0x300E;
#endif
    /* подбираем разрешение, чтобы держать плавность */
    G.slow += (clampf(dt, 0, 0.1f) - G.slow) * 0.05f;
    if (++G.since_resize > 45) {
        if (G.slow > 0.037f && G.height > 270) { G.height -= 54; G.since_resize = 0; }
        else if (G.slow < 0.019f && G.height < 864) { G.height += 54; G.since_resize = 0; }
    }
    return true;
}

#ifndef __ANDROID__
/* для проверки на компьютере: кадр в память вместо окна */
void gpu_shot(const View *v, const uint32_t *hud, int hud_w, int hud_h, int w, int h, int height, int frames, uint8_t *rgba) {
    static GLuint tex, fbo;
    static int fw, fh;
    if (w != fw || h != fh) {
        tex = texture2d(0x8058, w, h, 0x2600);
        fbo = framebuffer(&tex, 1);
        fw = w;
        fh = h;
    }
    G.height = height;
    upload_hud(hud, hud_w, hud_h);
    for (int i = 0; i < frames; i++) render_view(v, w, h, fbo, 1.0f / 30);
    glBindFramebuffer(0x8D40, fbo);
    glReadPixels(0, 0, w, h, 0x1908, 0x1401, rgba);
    GLenum err = glGetError();
    if (err) printf("GL ошибка %x\n", err);
}
void gpu_reset_history(void) { G.history = false; }
#endif
