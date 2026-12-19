/* Весь звук считается на ходу: удары, взрывы, обломки, огонь, ветер, музыка. */
#include "audio.h"

#define VOICES 40
#define QUEUE 128
#define TAU 6.2831853f

typedef struct {
    int kind;
    float volume, pan, muffle;
    int delay, age, length;
    float phase[6], low, band, low2;
    uint32_t noise;
} Voice;
typedef struct { int kind; float volume, pan, muffle, delay; } Request;

static struct {
    float rate;
    Voice voice[VOICES];
    Request queue[QUEUE];
    unsigned head, tail; /* пишет игра, читает звуковой поток */
    float rumble, fire, indoor, slow, want_rumble, want_fire, want_indoor, want_slow;
    float engine, revs, want_engine, want_revs, engine_phase, engine_low, engine_filter;
    float uav, want_uav, uav_pitch, want_uav_pitch, uav_phase[2], uav_filter, uav_wobble;
    float buzz, want_buzz, buzz_pitch, want_buzz_pitch, buzz_phase[4], buzz_filter, buzz_wobble;
    int menu;
    float menu_mix, sound, music, want_sound, want_music;
    uint32_t noise;
    float rumble_low, rumble_low2, fire_low, wind_low, wind_band, wind_phase;
    float crackle, chirp, chirp_phase, chirp_freq;
    int chirp_left, chirp_wait, chirp_notes;
    float beat;
    float pad_phase[12], pad_low[2], pluck_phase, pluck_env, pluck_freq, bass_phase;
    int pluck_index;
    /* отражения помещения */
    float comb[4][4096], comb_low[4];
    int comb_at;
    float duck;
} A;

static inline float white(uint32_t *s) {
    uint32_t x = *s;
    x ^= x << 13; x ^= x >> 17; x ^= x << 5;
    *s = x;
    return (float)(x >> 8) * (2.0f / 16777216.0f) - 1.0f;
}
static inline float osc(float *phase, float freq) {
    *phase += freq / A.rate;
    if (*phase >= 1) *phase -= floorf(*phase);
    return sinf(*phase * TAU);
}
static inline float lowpass(float *state, float in, float hz) {
    float k = hz * TAU / A.rate;
    if (k > 1) k = 1;
    *state += (in - *state) * k;
    return *state;
}
/* затухание: 1 в начале, в e раз меньше через tau секунд */
static inline float aclamp(float x, float lo, float hi) { return x < lo ? lo : x > hi ? hi : x; }
static inline float decay(float t, float tau) { return expf(-t / tau); }

static const float LENGTH[S_KINDS] = {0.45f, 3.2f, 1.3f, 1.1f, 1.4f, 0.7f, 0.22f, 0.35f, 0.25f, 0.16f, 0.2f, 0.25f, 0.09f, 0.3f, 2.2f, 0.8f, 0.7f, 0.9f, 16.5f, 0.5f};

void audio_init(int rate) {
    memset(&A, 0, sizeof A);
    A.rate = (float)rate;
    A.noise = 0x1234567;
    A.sound = A.want_sound = A.music = A.want_music = 1;
    A.slow = A.want_slow = 1;
    A.chirp_wait = rate * 3;
}

void audio_play(int kind, float volume, float pan, float muffle, float delay) {
    if (!A.rate || kind < 0 || kind >= S_KINDS || volume <= 0.002f) return;
    unsigned head = __atomic_load_n(&A.head, __ATOMIC_RELAXED);
    if (head - __atomic_load_n(&A.tail, __ATOMIC_ACQUIRE) >= QUEUE) return;
    A.queue[head % QUEUE] = (Request){kind, volume, pan, muffle, delay};
    __atomic_store_n(&A.head, head + 1, __ATOMIC_RELEASE);
}
void audio_mood(float rumble, float fire, float indoor, bool menu, float slow) {
    A.want_rumble = rumble;
    A.want_fire = fire;
    A.want_indoor = indoor;
    A.want_slow = slow;
    A.menu = menu;
}
void audio_engine(float level, float revs) {
    A.want_engine = level;
    A.want_revs = revs;
}
void audio_uav(float level, float pitch) {
    A.want_uav = level;
    A.want_uav_pitch = pitch;
}
void audio_drone(float level, float pitch) {
    A.want_buzz = level;
    A.want_buzz_pitch = pitch;
}
void audio_options(bool sound, bool music) {
    A.want_sound = sound;
    A.want_music = music;
}

static void start(const Request *r) {
    Voice *v = 0;
    float quietest = 1e9f;
    for (int i = 0; i < VOICES; i++) {
        Voice *c = &A.voice[i];
        if (!c->length) { v = c; break; }
        float left = c->volume * (1 - (float)c->age / c->length);
        if (left < quietest) { quietest = left; v = c; }
    }
    memset(v, 0, sizeof *v);
    v->kind = r->kind;
    v->volume = r->volume;
    v->pan = r->pan < -1 ? -1 : r->pan > 1 ? 1 : r->pan;
    v->muffle = r->muffle;
    v->delay = (int)(r->delay * A.rate);
    v->length = (int)(LENGTH[r->kind] * A.rate);
    A.noise = A.noise * 1664525u + 1013904223u;
    v->noise = A.noise | 1;
    for (int k = 0; k < 6; k++) v->phase[k] = (white(&v->noise) + 1) * 0.5f;
}

static float voice_sample(Voice *v) {
    float t = v->age / A.rate, n = white(&v->noise), s = 0;
    switch (v->kind) {
    case S_HIT: /* молот по кирпичу: щелчок, крошка, глухой удар */
        s = lowpass(&v->low, n, 2600) * decay(t, 0.05f) * 1.3f + osc(&v->phase[0], 130 - 60 * t) * decay(t, 0.07f) * 0.8f
            + n * decay(t, 0.006f) * 0.5f;
        if (t > 0.04f) s += lowpass(&v->low2, n * n * n, 3200) * decay(t - 0.04f, 0.12f) * 0.9f;
        break;
    case S_BOOM: { /* взрыв: удар, рокот с падающей частотой, долгий хвост */
        float cut = 120 + 3400 * decay(t, 0.18f);
        s = lowpass(&v->low, n, cut);
        s = lowpass(&v->low2, s, cut) * (decay(t, 0.55f) * 2.6f + decay(t, 1.4f) * 0.8f);
        s += osc(&v->phase[0], 34 + 46 * decay(t, 0.25f)) * decay(t, 0.5f) * 1.1f;
        s += n * decay(t, 0.012f) * 0.9f;
        if (white(&v->noise) > 0.9985f && t > 0.2f) v->band = decay(t, 1.1f);
        v->band *= 0.985f;
        s += v->band * n * 0.7f;
        break;
    }
    case S_CRASH: { /* падение тяжёлого: глухой удар и осыпающиеся камни */
        s = osc(&v->phase[0], 75 - 30 * t) * decay(t, 0.14f) * 1.1f + lowpass(&v->low, n, 700) * decay(t, 0.22f) * 1.8f;
        if (white(&v->noise) > 0.996f) v->band = decay(t, 0.45f) * (0.4f + 0.6f * white(&v->noise));
        v->band *= 0.99f;
        s += lowpass(&v->low2, v->band * n, 3800) * 2.2f;
        break;
    }
    case S_GLASS: {
        static const float f[6] = {2310, 3170, 4420, 5630, 6870, 8110};
        for (int k = 0; k < 6; k++) {
            float at = k * 0.035f;
            if (t > at) s += osc(&v->phase[k], f[k] * (1 + 0.03f * (float)(v->noise & 7))) * decay(t - at, 0.07f + 0.03f * k) * 0.17f;
        }
        s += (n - lowpass(&v->low, n, 3500)) * decay(t, 0.07f) * 0.8f;
        break;
    }
    case S_METAL: {
        static const float f[5] = {231, 587, 917, 1423, 2281};
        for (int k = 0; k < 5; k++) s += osc(&v->phase[k], f[k]) * decay(t, 0.5f - 0.07f * k) * 0.24f;
        s += n * decay(t, 0.008f) * 0.7f;
        break;
    }
    case S_WOOD:
        s = osc(&v->phase[0], 190) * decay(t, 0.09f) * 0.8f + osc(&v->phase[1], 437) * decay(t, 0.06f) * 0.5f
            + osc(&v->phase[2], 733) * decay(t, 0.035f) * 0.3f + lowpass(&v->low, n, 1800) * decay(t, 0.02f) * 1.2f;
        if (t > 0.07f) s += osc(&v->phase[3], 263) * decay(t - 0.07f, 0.08f) * 0.3f;
        break;
    case S_SWING: case S_THROW: {
        float len = LENGTH[v->kind], env = sinf(3.14159f * t / len);
        float cut = 500 + 2600 * env;
        s = (lowpass(&v->low, n, cut) - lowpass(&v->low2, n, cut * 0.35f)) * env * env * 0.9f;
        break;
    }
    case S_PLACE:
        s = osc(&v->phase[0], t < 0.1f ? 880 : 1320) * (t < 0.08f || (t > 0.11f && t < 0.2f) ? 0.45f : 0);
        break;
    case S_STEP:
        s = lowpass(&v->low, n, 900 + (v->noise & 511)) * decay(t, 0.03f) * 1.1f + osc(&v->phase[0], 95) * decay(t, 0.025f) * 0.35f;
        break;
    case S_JUMP:
        s = (lowpass(&v->low, n, 1500) - lowpass(&v->low2, n, 300)) * sinf(3.14159f * t / 0.2f) * 0.45f;
        break;
    case S_LAND:
        s = osc(&v->phase[0], 90 - 120 * t) * decay(t, 0.06f) * 0.9f + lowpass(&v->low, n, 800) * decay(t, 0.05f);
        break;
    case S_CLICK:
        s = osc(&v->phase[0], 1850) * decay(t, 0.012f) * 0.5f + osc(&v->phase[1], 920) * decay(t, 0.02f) * 0.25f;
        break;
    case S_CONFIRM:
        s = osc(&v->phase[0], 660) * decay(t, 0.09f) * 0.35f + (t > 0.07f ? osc(&v->phase[1], 990) * decay(t - 0.07f, 0.1f) * 0.35f : 0);
        break;
    case S_WIN: {
        static const float note[5] = {523.25f, 659.25f, 783.99f, 1046.5f, 1318.5f};
        for (int k = 0; k < 5; k++) {
            float at = k * 0.13f;
            if (t > at) s += (osc(&v->phase[k], note[k]) + 0.3f * sinf(v->phase[k] * TAU * 2)) * decay(t - at, 0.55f) * 0.2f;
        }
        break;
    }
    case S_LAUNCH: { /* гулкий выстрел из трубы и уходящее шипение */
        s = osc(&v->phase[0], 62 + 130 * decay(t, 0.05f)) * decay(t, 0.11f) * 1.3f + lowpass(&v->low, n, 1300) * decay(t, 0.05f) * 1.6f
            + n * decay(t, 0.008f) * 0.8f + osc(&v->phase[1], 340) * decay(t, 0.04f) * 0.3f;
        if (t > 0.04f) s += (lowpass(&v->low2, n, 900 + 2600 * t) - lowpass(&v->band, n, 500)) * decay(t - 0.04f, 0.22f) * 0.7f;
        break;
    }
    case S_SPLASH: { /* всплеск: удар о воду и оседающие брызги */
        float n = white(&v->noise), body = lowpass(&v->band, n, t < 0.5f ? 1500 - 1800 * t : 600);
        return body * (decay(t, 0.18f) * 1.3f + 0.25f * decay(t, 0.5f) * (white(&v->noise) > 0.85f ? 3 : 0.6f)) * 0.8f;
    }
    case S_SIREN: { /* электросирена С-40: ротор раскручивается, «вой» ползёт вверх, держится и затихает на выбеге;
                       голос рупора, медленное «вращение» звука, эхо от домов и дальние сирены с запаздыванием и приглушением */
        static const float DELAY[5] = {0, 0.27f, 0.58f, 1.05f, 1.7f}, GAIN[5] = {1.0f, 0.6f, 0.4f, 0.26f, 0.16f}, DETUNE[5] = {1.0f, 1.006f, 0.991f, 1.013f, 0.984f}, CUT[5] = {3400, 2200, 1500, 1100, 800};
        float far_mix = 0;
        for (int k = 0; k < 5; k++) {
            float u = t - DELAY[k];
            if (u < 0) continue;
            float f, amp;
            if (u < 1.4f) {
                float x = u / 1.4f;
                f = 140 + 190 * x * x * (3 - 2 * x);
                amp = 0.12f + 0.88f * aclamp(u / 2.4f, 0, 1);
            } else if (u < 8.0f) {
                float x = (u - 1.4f) / 6.6f;
                f = 330 + 270 * x * x * (3 - 2 * x);
                amp = 1;
            } else if (u < 10.2f) {
                f = 600;
                amp = 1;
            } else {
                f = 330 + 270 * expf(-(u - 10.2f) / 2.6f);
                amp = aclamp(1 - (u - 12.6f) / 3.2f, 0, 1);
            }
            f *= DETUNE[k];
            v->phase[k] += f / A.rate;
            if (v->phase[k] >= 1) v->phase[k] -= floorf(v->phase[k]);
            float ph = v->phase[k] * TAU;
            /* ротор с отверстиями даёт узкие импульсы: богатый ряд гармоник, нечётные сильнее; рупор подчёркивает 800–1800 Гц */
            float w = 0;
            for (int h = 1; h <= 9; h++) {
                float hz = f * (float)h, horn = 1.0f + 1.2f * expf(-((hz - 1200) / 700) * ((hz - 1200) / 700));
                float g = (h & 1 ? 1.0f : 0.35f) / (float)h * horn;
                w += g * sinf(ph * (float)h + 0.4f * (float)h * (float)h);
            }
            float swirl = 1 + 0.16f * sinf(u * TAU * 2.3f + (float)k) + 0.05f * sinf(u * TAU * 7.1f); /* вращение рупора */
            w *= swirl * (1 + 0.04f * n) * amp * GAIN[k] * 0.3f;
            if (k < 3) s += lowpass(k == 0 ? &v->low : k == 1 ? &v->low2 : &v->band, w, CUT[k]);
            else far_mix += w * (k == 3 ? 1.0f : 0.8f);
        }
        s += lowpass(&v->phase[5], far_mix, 950);
        s = s * 0.9f;
        break;
    }
    case S_RIFLE: { /* очередь из трёх выстрелов: сухой щелчок и короткий гул */
        float e = 0;
        for (int k = 0; k < 3; k++) {
            float u = t - 0.12f * k;
            if (u >= 0) e += decay(u, 0.02f) * (1.0f - 0.2f * k);
        }
        s = (lowpass(&v->low, n, 5200) * 1.1f + lowpass(&v->low2, n, 700) * 0.8f) * e;
        break;
    }
    case S_SLOW: {
        float f = 420 * decay(t, 0.35f) + 60;
        s = osc(&v->phase[0], f) * decay(t, 0.3f) * 0.4f + lowpass(&v->low, n, f * 3) * decay(t, 0.3f) * 0.5f;
        break;
    }
    }
    /* короткий подъём и спад в конце, чтобы не щёлкало */
    float edge = (v->length - v->age) / (A.rate * 0.02f);
    if (edge < 1) s *= edge;
    float a = v->age / (A.rate * 0.0015f);
    if (a < 1) s *= a;
    return s;
}

static inline float midi(float n) { return 440.0f * exp2f((n - 69) / 12.0f); }

/* спокойная музыка: мягкие аккорды и редкие капли нот */
static void music_sample(float *l, float *r) {
    static const int chords[4][4] = {{57, 60, 64, 71}, {53, 57, 60, 64}, {48, 55, 59, 64}, {55, 59, 62, 69}};
    static const int order[8] = {0, 2, 1, 3, 2, 0, 3, 1};
    float bar = 4.8f;
    A.beat += 1.0f / A.rate;
    if (A.beat >= bar * 4) A.beat -= bar * 4;
    int c = (int)(A.beat / bar) % 4;
    float in = fmodf(A.beat, bar) / bar;
    float swell = in < 0.18f ? in / 0.18f : in > 0.85f ? (1 - in) / 0.15f : 1;
    float left = 0, right = 0;
    for (int k = 0; k < 4; k++) {
        float f = midi((float)chords[c][k]);
        for (int d = 0; d < 3; d++) {
            float *p = &A.pad_phase[k * 3 + d];
            *p += f * (1 + (d - 1) * 0.0045f) / A.rate;
            if (*p >= 1) *p -= 1;
            float saw = sinf(*p * TAU) + 0.28f * sinf(*p * TAU * 2) + 0.12f * sinf(*p * TAU * 3);
            if (d == 0) left += saw;
            else if (d == 2) right += saw;
            else { left += saw * 0.6f; right += saw * 0.6f; }
        }
    }
    float cut = 900 + 500 * sinf(A.beat * 0.33f);
    *l += lowpass(&A.pad_low[0], left, cut) * swell * 0.024f;
    *r += lowpass(&A.pad_low[1], right, cut) * swell * 0.024f;
    float bass = osc(&A.bass_phase, midi((float)chords[c][0] - 24)) * swell * 0.09f;
    *l += bass;
    *r += bass;
    int step = (int)(A.beat / 0.6f);
    if (step != A.pluck_index) {
        A.pluck_index = step;
        if (step % 7 != 3) {
            A.pluck_freq = midi((float)chords[c][order[step % 8]] + 12);
            A.pluck_env = 1;
        }
    }
    float p = (osc(&A.pluck_phase, A.pluck_freq) + 0.2f * sinf(A.pluck_phase * TAU * 3) * A.pluck_env) * A.pluck_env * 0.07f;
    A.pluck_env *= 1 - 3.2f / A.rate;
    float side = (step & 1) ? 0.7f : 0.3f;
    *l += p * (1 - side);
    *r += p * side;
}

void audio_render(float *out, int frames) {
    unsigned head = __atomic_load_n(&A.head, __ATOMIC_ACQUIRE), tail = __atomic_load_n(&A.tail, __ATOMIC_RELAXED);
    for (; tail != head; tail++) start(&A.queue[tail % QUEUE]);
    __atomic_store_n(&A.tail, tail, __ATOMIC_RELEASE);
    static const int delays[4] = {1433, 1777, 2137, 2557};
    for (int i = 0; i < frames; i++) {
        float glide = 1.0f / (A.rate * 0.25f);
        A.rumble += (A.want_rumble - A.rumble) * glide;
        A.fire += (A.want_fire - A.fire) * glide;
        A.indoor += (A.want_indoor - A.indoor) * glide;
        A.slow += (A.want_slow - A.slow) * glide * 2;
        A.sound += (A.want_sound - A.sound) * glide * 4;
        A.music += (A.want_music - A.music) * glide * 2;
        A.menu_mix += ((float)A.menu - A.menu_mix) * glide * 0.5f;

        float l = 0, r = 0, send = 0;
        for (int k = 0; k < VOICES; k++) {
            Voice *v = &A.voice[k];
            if (!v->length) continue;
            if (v->delay > 0) { v->delay--; continue; }
            float s = voice_sample(v);
            /* замедленное время звучит глуше и протяжнее */
            int ui = v->kind == S_CLICK || v->kind == S_CONFIRM || v->kind == S_WIN || v->kind == S_SLOW;
            float speed = ui ? 1 : A.slow;
            if (speed >= 0.99f || (int)((v->age + 1) * speed) != (int)(v->age * speed)) v->age++;
            else if (white(&v->noise) > 0.4f) v->age++;
            if (v->muffle > 0.01f && !ui) {
                float k2 = 1 - v->muffle * 0.93f;
                v->phase[5] += (s - v->phase[5]) * (k2 * k2);
                if (v->kind != S_GLASS && v->kind != S_WIN) s = v->phase[5];
            }
            s *= v->volume;
            float pan = (v->pan + 1) * 0.5f;
            l += s * sqrtf(1 - pan);
            r += s * sqrtf(pan);
            if (!ui) send += s;
            if (v->age >= v->length) v->length = 0;
        }
        /* грохот обвала */
        float n = white(&A.noise);
        float deep = lowpass(&A.rumble_low, n, 140);
        deep = lowpass(&A.rumble_low2, deep, 140) * A.rumble * 5.5f;
        l += deep;
        r += deep;
        send += deep * 0.4f;
        /* мотор: пара пилообразных и бубнящий низ */
        A.engine += (A.want_engine - A.engine) * glide * 3;
        A.revs += (A.want_revs - A.revs) * glide * 2;
        if (A.engine > 0.002f) {
            float hz = (36 + 120 * A.revs) * A.slow;
            osc(&A.engine_phase, hz);
            float low = osc(&A.engine_low, hz * 0.5f), saw;
            saw = A.engine_phase * 2 - 1;
            float m = lowpass(&A.engine_filter, saw * 0.6f + (A.engine_low < 0.5f ? 0.35f : -0.35f) + n * 0.12f, 320 + 1500 * A.revs);
            m = (m + low * 0.25f) * A.engine * 0.2f;
            l += m;
            r += m;
        }
        /* дрон: четыре чуть разошедшихся мотора и шорох лопастей */
        A.buzz += (A.want_buzz - A.buzz) * glide * 3;
        A.buzz_pitch += (A.want_buzz_pitch - A.buzz_pitch) * glide * 6;
        if (A.buzz > 0.002f) {
            float hz = (210 + 420 * A.buzz_pitch) * A.slow, mix = 0;
            for (int i = 0; i < 4; i++) {
                osc(&A.buzz_phase[i], hz * (0.97f + 0.02f * i));
                mix += A.buzz_phase[i] * 2 - 1;
            }
            osc(&A.buzz_wobble, 9.0f);
            float m = lowpass(&A.buzz_filter, mix * 0.25f + n * (0.18f + 0.2f * A.buzz_pitch), 1400 + 3200 * A.buzz_pitch);
            m *= A.buzz * (0.16f + 0.05f * sinf(A.buzz_wobble * TAU));
            l += m;
            r += m;
        }
        /* камикадзе: низкий рваный «мопедный» двигатель, тон растёт по мере приближения */
        A.uav += (A.want_uav - A.uav) * glide * 4;
        A.uav_pitch += (A.want_uav_pitch - A.uav_pitch) * glide * 5;
        if (A.uav > 0.002f) {
            float hz = 95 + 55 * A.uav_pitch;
            osc(&A.uav_phase[0], hz);
            osc(&A.uav_phase[1], hz * 2.01f);
            osc(&A.uav_wobble, 23.0f + 6 * A.uav_pitch);
            float saw = (A.uav_phase[0] * 2 - 1) * 0.7f + (A.uav_phase[1] * 2 - 1) * 0.25f;
            float m = lowpass(&A.uav_filter, saw * (0.75f + 0.25f * sinf(A.uav_wobble * TAU)) + n * 0.25f, 700 + 1700 * A.uav_pitch);
            m *= A.uav * 0.3f;
            l += m;
            r += m;
        }
        /* огонь: ровное шипение и треск */
        if (A.fire > 0.001f) {
            if (white(&A.noise) > 1 - 0.0008f * A.fire) A.crackle = 0.4f + 0.6f * (white(&A.noise) + 1) * 0.5f;
            A.crackle *= 0.992f;
            float f = (lowpass(&A.fire_low, n, 1800) * 0.16f + n * A.crackle * 0.35f) * A.fire;
            l += f;
            r += f;
        }
        /* ветер и птицы снаружи, тишина с гулом внутри */
        float outside = (1 - A.indoor) * (1 - A.menu_mix * 0.6f);
        A.wind_phase += 0.07f / A.rate;
        if (A.wind_phase > 1) A.wind_phase -= 1;
        float gust = 0.6f + 0.4f * sinf(A.wind_phase * TAU);
        float wind = (lowpass(&A.wind_low, n, 300 + 350 * gust) - lowpass(&A.wind_band, n, 90)) * 0.1f * gust * (0.25f + 0.75f * outside);
        l += wind * 0.9f;
        r += wind;
        if (--A.chirp_wait <= 0 && !A.chirp_left) {
            A.chirp_notes = 2 + (int)((white(&A.noise) + 1) * 2);
            A.chirp_freq = 2600 + (white(&A.noise) + 1) * 900;
            A.chirp_left = (int)(A.rate * 0.09f);
            A.chirp_wait = (int)(A.rate * (2.5f + (white(&A.noise) + 1) * 4));
        }
        if (A.chirp_left > 0) {
            float t = 1 - A.chirp_left / (A.rate * 0.09f);
            float c = osc(&A.chirp_phase, A.chirp_freq * (1 + 0.35f * sinf(t * 3.14159f))) * sinf(t * 3.14159f) * 0.045f * outside;
            l += c * 0.4f;
            r += c;
            if (!--A.chirp_left && --A.chirp_notes > 0) {
                A.chirp_left = (int)(A.rate * 0.09f);
                A.chirp_freq *= 1.07f;
            }
        }
        /* отражения: в помещении слышнее */
        float wet = 0;
        for (int k = 0; k < 4; k++) {
            float echo = A.comb[k][(A.comb_at + 4096 - delays[k]) & 4095];
            A.comb_low[k] += (echo - A.comb_low[k]) * 0.45f;
            wet += A.comb_low[k] * (k & 1 ? -1 : 1);
            A.comb[k][A.comb_at] = send * 0.3f + A.comb_low[k] * (0.55f + 0.25f * A.indoor);
        }
        A.comb_at = (A.comb_at + 1) & 4095;
        float mix = 0.08f + 0.4f * A.indoor;
        l += wet * mix;
        r -= wet * mix * 0.6f;
        l *= A.sound;
        r *= A.sound;

        float music = A.music * (0.3f + 0.7f * A.menu_mix);
        if (music > 0.002f) {
            float ml = 0, mr = 0;
            music_sample(&ml, &mr);
            l += ml * music * 1.5f;
            r += mr * music * 1.5f;
        }
        /* мягкий ограничитель */
        l *= 0.55f;
        r *= 0.55f;
        out[i * 2] = l / sqrtf(1 + l * l);
        out[i * 2 + 1] = r / sqrtf(1 + r * r);
    }
}

#ifdef __ANDROID__
/* AAudio есть с Android 8; библиотеку открываем по ходу, чтобы на старых игра просто молчала */
void *dlopen(const char *, int);
void *dlsym(void *, const char *);
typedef struct AAudioStream AAudioStream;
typedef struct AAudioStreamBuilder AAudioStreamBuilder;
typedef int (*DataCallback)(AAudioStream *, void *, void *, int32_t);
typedef void (*ErrorCallback)(AAudioStream *, void *, int);
static struct {
    int (*create)(AAudioStreamBuilder **);
    void (*format)(AAudioStreamBuilder *, int32_t);
    void (*channels)(AAudioStreamBuilder *, int32_t);
    void (*rate)(AAudioStreamBuilder *, int32_t);
    void (*mode)(AAudioStreamBuilder *, int32_t);
    void (*data)(AAudioStreamBuilder *, DataCallback, void *);
    void (*error)(AAudioStreamBuilder *, ErrorCallback, void *);
    int (*open)(AAudioStreamBuilder *, AAudioStream **);
    int (*remove)(AAudioStreamBuilder *);
    int32_t (*actual_rate)(AAudioStream *);
    int (*start)(AAudioStream *);
    int (*stop)(AAudioStream *);
    int (*close)(AAudioStream *);
} api;
static AAudioStream *stream;
static int broken, paused, playing, ready;

static int on_data(AAudioStream *s, void *user, void *data, int32_t frames) {
    audio_render(data, frames);
    return 0;
}
static void on_error(AAudioStream *s, void *user, int error) { __atomic_store_n(&broken, 1, __ATOMIC_SEQ_CST); }

void audio_check(void);
void audio_open(void) {
    static bool loaded;
    if (!loaded) {
        void *lib = dlopen("libaaudio.so", 2 /* RTLD_NOW */);
        if (!lib) return;
        const char *names[13] = {"AAudio_createStreamBuilder", "AAudioStreamBuilder_setFormat", "AAudioStreamBuilder_setChannelCount",
            "AAudioStreamBuilder_setSampleRate", "AAudioStreamBuilder_setPerformanceMode", "AAudioStreamBuilder_setDataCallback",
            "AAudioStreamBuilder_setErrorCallback", "AAudioStreamBuilder_openStream", "AAudioStreamBuilder_delete",
            "AAudioStream_getSampleRate", "AAudioStream_requestStart", "AAudioStream_requestStop", "AAudioStream_close"};
        void **slot = (void **)&api;
        for (int i = 0; i < 13; i++)
            if (!(slot[i] = dlsym(lib, names[i]))) return;
        loaded = true;
    }
    AAudioStreamBuilder *b = 0;
    if (api.create(&b) || !b) return;
    api.format(b, 2 /* float */);
    api.channels(b, 2);
    api.rate(b, 48000);
    api.mode(b, 12 /* низкая задержка */);
    api.data(b, on_data, 0);
    api.error(b, on_error, 0);
    int bad = api.open(b, &stream);
    api.remove(b);
    if (bad || !stream) { stream = 0; return; }
    int rate = api.actual_rate(stream);
    if (!ready) { audio_init(rate > 0 ? rate : 48000); ready = 1; }
    else A.rate = (float)(rate > 0 ? rate : 48000);
    __atomic_store_n(&broken, 0, __ATOMIC_SEQ_CST);
    playing = 0;
    audio_check();
}
void audio_close(void) {
    if (!stream) return;
    api.stop(stream);
    api.close(stream);
    stream = 0;
}
/* зовётся из любого потока; сам поток звука трогает только игровой, в audio_check */
void audio_pause(bool p) { __atomic_store_n(&paused, p, __ATOMIC_SEQ_CST); }
void audio_check(void) {
    if (!stream) return;
    /* выдернули наушники и т.п.: открываем поток заново */
    if (__atomic_load_n(&broken, __ATOMIC_SEQ_CST)) {
        audio_close();
        audio_open();
        return;
    }
    int want = !__atomic_load_n(&paused, __ATOMIC_SEQ_CST);
    if (want == playing) return;
    playing = want;
    if (want) api.start(stream);
    else api.stop(stream);
}
#elif !defined(__APPLE__) /* на iPhone звук в ios/audio_ios.c */
void audio_open(void) {}
void audio_close(void) {}
void audio_pause(bool p) {}
void audio_check(void) {}
#endif
