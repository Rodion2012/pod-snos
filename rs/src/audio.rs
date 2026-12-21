//! Весь звук считается на ходу: удары, взрывы, обломки, огонь, ветер, музыка (бывший audio.c).
use crate::ffi::*;
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering::*};

const VOICES: usize = 40;
const QUEUE: usize = 128;
const TAU: f32 = 6.2831853;

const S_HIT: i32 = 0;
const S_BOOM: i32 = 1;
const S_CRASH: i32 = 2;
const S_GLASS: i32 = 3;
const S_METAL: i32 = 4;
const S_WOOD: i32 = 5;
const S_SWING: i32 = 6;
const S_THROW: i32 = 7;
const S_PLACE: i32 = 8;
const S_STEP: i32 = 9;
const S_JUMP: i32 = 10;
const S_LAND: i32 = 11;
const S_CLICK: i32 = 12;
const S_CONFIRM: i32 = 13;
const S_WIN: i32 = 14;
const S_SLOW: i32 = 15;
const S_LAUNCH: i32 = 16;
const S_SPLASH: i32 = 17;
const S_SIREN: i32 = 18;
const S_RIFLE: i32 = 19;
const S_KINDS: i32 = 20;

#[derive(Clone, Copy)]
struct Voice {
    kind: i32,
    volume: f32, pan: f32, muffle: f32,
    delay: i32, age: i32, length: i32,
    phase: [f32; 6], low: f32, band: f32, low2: f32,
    noise: u32,
}
#[derive(Clone, Copy)]
struct Request { kind: i32, volume: f32, pan: f32, muffle: f32, delay: f32 }

struct Audio {
    rate: f32,
    voice: [Voice; VOICES],
    queue: [Request; QUEUE],
    head: AtomicU32, tail: AtomicU32, // пишет игра, читает звуковой поток
    rumble: f32, fire: f32, indoor: f32, slow: f32, want_rumble: f32, want_fire: f32, want_indoor: f32, want_slow: f32,
    engine: f32, revs: f32, want_engine: f32, want_revs: f32, engine_phase: f32, engine_low: f32, engine_filter: f32,
    uav: f32, want_uav: f32, uav_pitch: f32, want_uav_pitch: f32, uav_phase: [f32; 2], uav_filter: f32, uav_wobble: f32,
    buzz: f32, want_buzz: f32, buzz_pitch: f32, want_buzz_pitch: f32, buzz_phase: [f32; 4], buzz_filter: f32, buzz_wobble: f32,
    menu: i32,
    menu_mix: f32, sound: f32, music: f32, want_sound: f32, want_music: f32,
    noise: u32,
    rumble_low: f32, rumble_low2: f32, fire_low: f32, wind_low: f32, wind_band: f32, wind_phase: f32,
    crackle: f32, chirp: f32, chirp_phase: f32, chirp_freq: f32,
    chirp_left: i32, chirp_wait: i32, chirp_notes: i32,
    beat: f32,
    pad_phase: [f32; 12], pad_low: [f32; 2], pluck_phase: f32, pluck_env: f32, pluck_freq: f32, bass_phase: f32,
    pluck_index: i32,
    // отражения помещения
    comb: [[f32; 4096]; 4], comb_low: [f32; 4],
    comb_at: i32,
    duck: f32,
}
static mut A: Audio = unsafe { core::mem::zeroed() };

#[inline(always)]
unsafe fn white(s: *mut u32) -> f32 {
    let mut x = *s;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *s = x;
    (x >> 8) as f32 * (2.0 / 16777216.0) - 1.0
}
#[inline(always)]
unsafe fn osc(phase: &mut f32, freq: f32) -> f32 {
    *phase += freq / A.rate;
    if *phase >= 1.0 {
        *phase -= floorf(*phase);
    }
    sinf(*phase * TAU)
}
#[inline(always)]
unsafe fn lowpass(state: &mut f32, input: f32, hz: f32) -> f32 {
    let mut k = hz * TAU / A.rate;
    if k > 1.0 {
        k = 1.0;
    }
    *state += (input - *state) * k;
    *state
}
#[inline(always)] fn aclamp(x: f32, lo: f32, hi: f32) -> f32 { if x < lo { lo } else if x > hi { hi } else { x } }
/// затухание: 1 в начале, в e раз меньше через tau секунд
#[inline(always)] unsafe fn decay(t: f32, tau: f32) -> f32 { expf(-t / tau) }

const LENGTH: [f32; 20] = [0.45, 3.2, 1.3, 1.1, 1.4, 0.7, 0.22, 0.35, 0.25, 0.16, 0.2, 0.25, 0.09, 0.3, 2.2, 0.8, 0.7, 0.9, 16.5, 0.5];

#[no_mangle]
pub unsafe extern "C" fn audio_init(rate: i32) {
    core::ptr::write_bytes(core::ptr::addr_of_mut!(A), 0, 1);
    A.rate = rate as f32;
    A.noise = 0x1234567;
    A.sound = 1.0; A.want_sound = 1.0; A.music = 1.0; A.want_music = 1.0;
    A.slow = 1.0; A.want_slow = 1.0;
    A.chirp_wait = rate * 3;
}

#[no_mangle]
pub unsafe extern "C" fn audio_play(kind: i32, volume: f32, pan: f32, muffle: f32, delay: f32) {
    if A.rate == 0.0 || kind < 0 || kind >= S_KINDS || volume <= 0.002 {
        return;
    }
    let head = A.head.load(Relaxed);
    if head.wrapping_sub(A.tail.load(Acquire)) >= QUEUE as u32 {
        return;
    }
    A.queue[head as usize % QUEUE] = Request { kind, volume, pan, muffle, delay };
    A.head.store(head.wrapping_add(1), Release);
}
#[no_mangle]
pub unsafe extern "C" fn audio_mood(rumble: f32, fire: f32, indoor: f32, menu: bool, slow: f32) {
    A.want_rumble = rumble;
    A.want_fire = fire;
    A.want_indoor = indoor;
    A.want_slow = slow;
    A.menu = menu as i32;
}
#[no_mangle]
pub unsafe extern "C" fn audio_engine(level: f32, revs: f32) {
    A.want_engine = level;
    A.want_revs = revs;
}
#[no_mangle]
pub unsafe extern "C" fn audio_uav(level: f32, pitch: f32) {
    A.want_uav = level;
    A.want_uav_pitch = pitch;
}
#[no_mangle]
pub unsafe extern "C" fn audio_drone(level: f32, pitch: f32) {
    A.want_buzz = level;
    A.want_buzz_pitch = pitch;
}
#[no_mangle]
pub unsafe extern "C" fn audio_options(sound: bool, music: bool) {
    A.want_sound = sound as i32 as f32;
    A.want_music = music as i32 as f32;
}

unsafe fn start(r: &Request) {
    let mut vi = 0usize;
    let mut quietest = 1e9f32;
    for i in 0..VOICES {
        let c = &A.voice[i];
        if c.length == 0 {
            vi = i;
            break;
        }
        let left = c.volume * (1.0 - c.age as f32 / c.length as f32);
        if left < quietest {
            quietest = left;
            vi = i;
        }
    }
    let v = &mut A.voice[vi];
    core::ptr::write_bytes(v as *mut Voice, 0, 1);
    v.kind = r.kind;
    v.volume = r.volume;
    v.pan = if r.pan < -1.0 { -1.0 } else if r.pan > 1.0 { 1.0 } else { r.pan };
    v.muffle = r.muffle;
    v.delay = (r.delay * A.rate) as i32;
    v.length = (LENGTH[r.kind as usize] * A.rate) as i32;
    A.noise = A.noise.wrapping_mul(1664525).wrapping_add(1013904223);
    v.noise = A.noise | 1;
    for k in 0..6 {
        v.phase[k] = (white(&mut v.noise) + 1.0) * 0.5;
    }
}

unsafe fn voice_sample(v: &mut Voice) -> f32 {
    let t = v.age as f32 / A.rate;
    let n = white(&mut v.noise);
    let mut s = 0.0f32;
    match v.kind {
        S_HIT => {
            // молот по кирпичу: щелчок, крошка, глухой удар
            s = lowpass(&mut v.low, n, 2600.0) * decay(t, 0.05) * 1.3 + osc(&mut v.phase[0], 130.0 - 60.0 * t) * decay(t, 0.07) * 0.8 + n * decay(t, 0.006) * 0.5;
            if t > 0.04 {
                s += lowpass(&mut v.low2, n * n * n, 3200.0) * decay(t - 0.04, 0.12) * 0.9;
            }
        }
        S_BOOM => {
            // взрыв: удар, рокот с падающей частотой, долгий хвост
            let cut = 120.0 + 3400.0 * decay(t, 0.18);
            s = lowpass(&mut v.low, n, cut);
            s = lowpass(&mut v.low2, s, cut) * (decay(t, 0.55) * 2.6 + decay(t, 1.4) * 0.8);
            s += osc(&mut v.phase[0], 34.0 + 46.0 * decay(t, 0.25)) * decay(t, 0.5) * 1.1;
            s += n * decay(t, 0.012) * 0.9;
            if white(&mut v.noise) > 0.9985 && t > 0.2 {
                v.band = decay(t, 1.1);
            }
            v.band *= 0.985;
            s += v.band * n * 0.7;
        }
        S_CRASH => {
            // падение тяжёлого: глухой удар и осыпающиеся камни
            s = osc(&mut v.phase[0], 75.0 - 30.0 * t) * decay(t, 0.14) * 1.1 + lowpass(&mut v.low, n, 700.0) * decay(t, 0.22) * 1.8;
            if white(&mut v.noise) > 0.996 {
                v.band = decay(t, 0.45) * (0.4 + 0.6 * white(&mut v.noise));
            }
            v.band *= 0.99;
            s += lowpass(&mut v.low2, v.band * n, 3800.0) * 2.2;
        }
        S_GLASS => {
            const F: [f32; 6] = [2310.0, 3170.0, 4420.0, 5630.0, 6870.0, 8110.0];
            for k in 0..6 {
                let at = k as f32 * 0.035;
                if t > at {
                    s += osc(&mut v.phase[k], F[k] * (1.0 + 0.03 * (v.noise & 7) as f32)) * decay(t - at, 0.07 + 0.03 * k as f32) * 0.17;
                }
            }
            s += (n - lowpass(&mut v.low, n, 3500.0)) * decay(t, 0.07) * 0.8;
        }
        S_METAL => {
            const F: [f32; 5] = [231.0, 587.0, 917.0, 1423.0, 2281.0];
            for k in 0..5 {
                s += osc(&mut v.phase[k], F[k]) * decay(t, 0.5 - 0.07 * k as f32) * 0.24;
            }
            s += n * decay(t, 0.008) * 0.7;
        }
        S_WOOD => {
            s = osc(&mut v.phase[0], 190.0) * decay(t, 0.09) * 0.8 + osc(&mut v.phase[1], 437.0) * decay(t, 0.06) * 0.5
                + osc(&mut v.phase[2], 733.0) * decay(t, 0.035) * 0.3 + lowpass(&mut v.low, n, 1800.0) * decay(t, 0.02) * 1.2;
            if t > 0.07 {
                s += osc(&mut v.phase[3], 263.0) * decay(t - 0.07, 0.08) * 0.3;
            }
        }
        S_SWING | S_THROW => {
            let len = LENGTH[v.kind as usize];
            let env = sinf(3.14159 * t / len);
            let cut = 500.0 + 2600.0 * env;
            s = (lowpass(&mut v.low, n, cut) - lowpass(&mut v.low2, n, cut * 0.35)) * env * env * 0.9;
        }
        S_PLACE => {
            s = osc(&mut v.phase[0], if t < 0.1 { 880.0 } else { 1320.0 }) * (if t < 0.08 || (t > 0.11 && t < 0.2) { 0.45 } else { 0.0 });
        }
        S_STEP => {
            s = lowpass(&mut v.low, n, 900.0 + (v.noise & 511) as f32) * decay(t, 0.03) * 1.1 + osc(&mut v.phase[0], 95.0) * decay(t, 0.025) * 0.35;
        }
        S_JUMP => {
            s = (lowpass(&mut v.low, n, 1500.0) - lowpass(&mut v.low2, n, 300.0)) * sinf(3.14159 * t / 0.2) * 0.45;
        }
        S_LAND => {
            s = osc(&mut v.phase[0], 90.0 - 120.0 * t) * decay(t, 0.06) * 0.9 + lowpass(&mut v.low, n, 800.0) * decay(t, 0.05);
        }
        S_CLICK => {
            s = osc(&mut v.phase[0], 1850.0) * decay(t, 0.012) * 0.5 + osc(&mut v.phase[1], 920.0) * decay(t, 0.02) * 0.25;
        }
        S_CONFIRM => {
            s = osc(&mut v.phase[0], 660.0) * decay(t, 0.09) * 0.35 + (if t > 0.07 { osc(&mut v.phase[1], 990.0) * decay(t - 0.07, 0.1) * 0.35 } else { 0.0 });
        }
        S_WIN => {
            const NOTE: [f32; 5] = [523.25, 659.25, 783.99, 1046.5, 1318.5];
            for k in 0..5 {
                let at = k as f32 * 0.13;
                if t > at {
                    s += (osc(&mut v.phase[k], NOTE[k]) + 0.3 * sinf(v.phase[k] * TAU * 2.0)) * decay(t - at, 0.55) * 0.2;
                }
            }
        }
        S_LAUNCH => {
            // гулкий выстрел из трубы и уходящее шипение
            s = osc(&mut v.phase[0], 62.0 + 130.0 * decay(t, 0.05)) * decay(t, 0.11) * 1.3 + lowpass(&mut v.low, n, 1300.0) * decay(t, 0.05) * 1.6
                + n * decay(t, 0.008) * 0.8 + osc(&mut v.phase[1], 340.0) * decay(t, 0.04) * 0.3;
            if t > 0.04 {
                s += (lowpass(&mut v.low2, n, 900.0 + 2600.0 * t) - lowpass(&mut v.band, n, 500.0)) * decay(t - 0.04, 0.22) * 0.7;
            }
        }
        S_SPLASH => {
            // всплеск: удар о воду и оседающие брызги
            let n = white(&mut v.noise);
            let body = lowpass(&mut v.band, n, if t < 0.5 { 1500.0 - 1800.0 * t } else { 600.0 });
            return body * (decay(t, 0.18) * 1.3 + 0.25 * decay(t, 0.5) * (if white(&mut v.noise) > 0.85 { 3.0 } else { 0.6 })) * 0.8;
        }
        S_SIREN => {
            // электросирена С-40: ротор раскручивается, «вой» ползёт вверх, держится и затихает на выбеге;
            // голос рупора, медленное «вращение» звука, эхо от домов и дальние сирены с запаздыванием и приглушением
            const DELAY: [f32; 5] = [0.0, 0.27, 0.58, 1.05, 1.7];
            const GAIN: [f32; 5] = [1.0, 0.6, 0.4, 0.26, 0.16];
            const DETUNE: [f32; 5] = [1.0, 1.006, 0.991, 1.013, 0.984];
            const CUT: [f32; 5] = [3400.0, 2200.0, 1500.0, 1100.0, 800.0];
            let mut far_mix = 0.0f32;
            for k in 0..5 {
                let u = t - DELAY[k];
                if u < 0.0 {
                    continue;
                }
                let f;
                let amp;
                if u < 1.4 {
                    let x = u / 1.4;
                    f = 140.0 + 190.0 * x * x * (3.0 - 2.0 * x);
                    amp = 0.12 + 0.88 * aclamp(u / 2.4, 0.0, 1.0);
                } else if u < 8.0 {
                    let x = (u - 1.4) / 6.6;
                    f = 330.0 + 270.0 * x * x * (3.0 - 2.0 * x);
                    amp = 1.0;
                } else if u < 10.2 {
                    f = 600.0;
                    amp = 1.0;
                } else {
                    f = 330.0 + 270.0 * expf(-(u - 10.2) / 2.6);
                    amp = aclamp(1.0 - (u - 12.6) / 3.2, 0.0, 1.0);
                }
                let f = f * DETUNE[k];
                v.phase[k] += f / A.rate;
                if v.phase[k] >= 1.0 {
                    v.phase[k] -= floorf(v.phase[k]);
                }
                let ph = v.phase[k] * TAU;
                // ротор с отверстиями даёт узкие импульсы: богатый ряд гармоник, нечётные сильнее; рупор подчёркивает 800–1800 Гц
                let mut w = 0.0f32;
                for h in 1..=9 {
                    let hz = f * h as f32;
                    let horn = 1.0 + 1.2 * expf(-((hz - 1200.0) / 700.0) * ((hz - 1200.0) / 700.0));
                    let g = (if h & 1 != 0 { 1.0 } else { 0.35 }) / h as f32 * horn;
                    w += g * sinf(ph * h as f32 + 0.4 * h as f32 * h as f32);
                }
                let swirl = 1.0 + 0.16 * sinf(u * TAU * 2.3 + k as f32) + 0.05 * sinf(u * TAU * 7.1); // вращение рупора
                w *= swirl * (1.0 + 0.04 * n) * amp * GAIN[k] * 0.3;
                if k < 3 {
                    s += match k {
                        0 => lowpass(&mut v.low, w, CUT[k]),
                        1 => lowpass(&mut v.low2, w, CUT[k]),
                        _ => lowpass(&mut v.band, w, CUT[k]),
                    };
                } else {
                    far_mix += w * (if k == 3 { 1.0 } else { 0.8 });
                }
            }
            s += lowpass(&mut v.phase[5], far_mix, 950.0);
            s = s * 0.9;
        }
        S_RIFLE => {
            // очередь из трёх выстрелов: сухой щелчок и короткий гул
            let mut e = 0.0f32;
            for k in 0..3 {
                let u = t - 0.12 * k as f32;
                if u >= 0.0 {
                    e += decay(u, 0.02) * (1.0 - 0.2 * k as f32);
                }
            }
            s = (lowpass(&mut v.low, n, 5200.0) * 1.1 + lowpass(&mut v.low2, n, 700.0) * 0.8) * e;
        }
        S_SLOW => {
            let f = 420.0 * decay(t, 0.35) + 60.0;
            s = osc(&mut v.phase[0], f) * decay(t, 0.3) * 0.4 + lowpass(&mut v.low, n, f * 3.0) * decay(t, 0.3) * 0.5;
        }
        _ => {}
    }
    // короткий подъём и спад в конце, чтобы не щёлкало
    let edge = (v.length - v.age) as f32 / (A.rate * 0.02);
    if edge < 1.0 {
        s *= edge;
    }
    let a = v.age as f32 / (A.rate * 0.0015);
    if a < 1.0 {
        s *= a;
    }
    s
}

#[inline(always)]
unsafe fn midi(n: f32) -> f32 { 440.0 * exp2f((n - 69.0) / 12.0) }

/// спокойная музыка: мягкие аккорды и редкие капли нот
unsafe fn music_sample(l: &mut f32, r: &mut f32) {
    const CHORDS: [[i32; 4]; 4] = [[57, 60, 64, 71], [53, 57, 60, 64], [48, 55, 59, 64], [55, 59, 62, 69]];
    const ORDER: [usize; 8] = [0, 2, 1, 3, 2, 0, 3, 1];
    let bar = 4.8f32;
    A.beat += 1.0 / A.rate;
    if A.beat >= bar * 4.0 {
        A.beat -= bar * 4.0;
    }
    let c = ((A.beat / bar) as i32 % 4) as usize;
    let inn = fmodf(A.beat, bar) / bar;
    let swell = if inn < 0.18 { inn / 0.18 } else if inn > 0.85 { (1.0 - inn) / 0.15 } else { 1.0 };
    let mut left = 0.0f32;
    let mut right = 0.0f32;
    for k in 0..4 {
        let f = midi(CHORDS[c][k] as f32);
        for d in 0..3 {
            let p = &mut A.pad_phase[k * 3 + d];
            *p += f * (1.0 + (d as i32 - 1) as f32 * 0.0045) / A.rate;
            if *p >= 1.0 {
                *p -= 1.0;
            }
            let saw = sinf(*p * TAU) + 0.28 * sinf(*p * TAU * 2.0) + 0.12 * sinf(*p * TAU * 3.0);
            if d == 0 {
                left += saw;
            } else if d == 2 {
                right += saw;
            } else {
                left += saw * 0.6;
                right += saw * 0.6;
            }
        }
    }
    let cut = 900.0 + 500.0 * sinf(A.beat * 0.33);
    *l += lowpass(&mut A.pad_low[0], left, cut) * swell * 0.024;
    *r += lowpass(&mut A.pad_low[1], right, cut) * swell * 0.024;
    let bass = osc(&mut A.bass_phase, midi((CHORDS[c][0] - 24) as f32)) * swell * 0.09;
    *l += bass;
    *r += bass;
    let step = (A.beat / 0.6) as i32;
    if step != A.pluck_index {
        A.pluck_index = step;
        if step % 7 != 3 {
            A.pluck_freq = midi((CHORDS[c][ORDER[(step % 8) as usize]] + 12) as f32);
            A.pluck_env = 1.0;
        }
    }
    let p = (osc(&mut A.pluck_phase, A.pluck_freq) + 0.2 * sinf(A.pluck_phase * TAU * 3.0) * A.pluck_env) * A.pluck_env * 0.07;
    A.pluck_env *= 1.0 - 3.2 / A.rate;
    let side = if step & 1 != 0 { 0.7 } else { 0.3 };
    *l += p * (1.0 - side);
    *r += p * side;
}

#[no_mangle]
pub unsafe extern "C" fn audio_render(out: *mut f32, frames: i32) {
    let head = A.head.load(Acquire);
    let mut tail = A.tail.load(Relaxed);
    while tail != head {
        let rq = A.queue[tail as usize % QUEUE];
        start(&rq);
        tail = tail.wrapping_add(1);
    }
    A.tail.store(tail, Release);
    const DELAYS: [i32; 4] = [1433, 1777, 2137, 2557];
    for i in 0..frames as usize {
        let glide = 1.0 / (A.rate * 0.25);
        A.rumble += (A.want_rumble - A.rumble) * glide;
        A.fire += (A.want_fire - A.fire) * glide;
        A.indoor += (A.want_indoor - A.indoor) * glide;
        A.slow += (A.want_slow - A.slow) * glide * 2.0;
        A.sound += (A.want_sound - A.sound) * glide * 4.0;
        A.music += (A.want_music - A.music) * glide * 2.0;
        A.menu_mix += (A.menu as f32 - A.menu_mix) * glide * 0.5;

        let mut l = 0.0f32;
        let mut r = 0.0f32;
        let mut send = 0.0f32;
        for k in 0..VOICES {
            let vp = &mut A.voice[k] as *mut Voice;
            let v = &mut *vp;
            if v.length == 0 {
                continue;
            }
            if v.delay > 0 {
                v.delay -= 1;
                continue;
            }
            let mut s = voice_sample(v);
            // замедленное время звучит глуше и протяжнее
            let ui = v.kind == S_CLICK || v.kind == S_CONFIRM || v.kind == S_WIN || v.kind == S_SLOW;
            let speed = if ui { 1.0 } else { A.slow };
            if speed >= 0.99 || ((v.age + 1) as f32 * speed) as i32 != (v.age as f32 * speed) as i32 {
                v.age += 1;
            } else if white(&mut v.noise) > 0.4 {
                v.age += 1;
            }
            if v.muffle > 0.01 && !ui {
                let k2 = 1.0 - v.muffle * 0.93;
                v.phase[5] += (s - v.phase[5]) * (k2 * k2);
                if v.kind != S_GLASS && v.kind != S_WIN {
                    s = v.phase[5];
                }
            }
            s *= v.volume;
            let pan = (v.pan + 1.0) * 0.5;
            l += s * sqrtf(1.0 - pan);
            r += s * sqrtf(pan);
            if !ui {
                send += s;
            }
            if v.age >= v.length {
                v.length = 0;
            }
        }
        // грохот обвала
        let n = white(&mut A.noise);
        let mut deep = lowpass(&mut A.rumble_low, n, 140.0);
        deep = lowpass(&mut A.rumble_low2, deep, 140.0) * A.rumble * 5.5;
        l += deep;
        r += deep;
        send += deep * 0.4;
        // мотор: пара пилообразных и бубнящий низ
        A.engine += (A.want_engine - A.engine) * glide * 3.0;
        A.revs += (A.want_revs - A.revs) * glide * 2.0;
        if A.engine > 0.002 {
            let hz = (36.0 + 120.0 * A.revs) * A.slow;
            osc(&mut A.engine_phase, hz);
            let low = osc(&mut A.engine_low, hz * 0.5);
            let saw = A.engine_phase * 2.0 - 1.0;
            let mut m = lowpass(&mut A.engine_filter, saw * 0.6 + (if A.engine_low < 0.5 { 0.35 } else { -0.35 }) + n * 0.12, 320.0 + 1500.0 * A.revs);
            m = (m + low * 0.25) * A.engine * 0.2;
            l += m;
            r += m;
        }
        // дрон: четыре чуть разошедшихся мотора и шорох лопастей
        A.buzz += (A.want_buzz - A.buzz) * glide * 3.0;
        A.buzz_pitch += (A.want_buzz_pitch - A.buzz_pitch) * glide * 6.0;
        if A.buzz > 0.002 {
            let hz = (210.0 + 420.0 * A.buzz_pitch) * A.slow;
            let mut mix = 0.0f32;
            for j in 0..4 {
                osc(&mut A.buzz_phase[j], hz * (0.97 + 0.02 * j as f32));
                mix += A.buzz_phase[j] * 2.0 - 1.0;
            }
            osc(&mut A.buzz_wobble, 9.0);
            let mut m = lowpass(&mut A.buzz_filter, mix * 0.25 + n * (0.18 + 0.2 * A.buzz_pitch), 1400.0 + 3200.0 * A.buzz_pitch);
            m *= A.buzz * (0.16 + 0.05 * sinf(A.buzz_wobble * TAU));
            l += m;
            r += m;
        }
        // камикадзе: низкий рваный «мопедный» двигатель, тон растёт по мере приближения
        A.uav += (A.want_uav - A.uav) * glide * 4.0;
        A.uav_pitch += (A.want_uav_pitch - A.uav_pitch) * glide * 5.0;
        if A.uav > 0.002 {
            let hz = 95.0 + 55.0 * A.uav_pitch;
            osc(&mut A.uav_phase[0], hz);
            osc(&mut A.uav_phase[1], hz * 2.01);
            osc(&mut A.uav_wobble, 23.0 + 6.0 * A.uav_pitch);
            let saw = (A.uav_phase[0] * 2.0 - 1.0) * 0.7 + (A.uav_phase[1] * 2.0 - 1.0) * 0.25;
            let mut m = lowpass(&mut A.uav_filter, saw * (0.75 + 0.25 * sinf(A.uav_wobble * TAU)) + n * 0.25, 700.0 + 1700.0 * A.uav_pitch);
            m *= A.uav * 0.3;
            l += m;
            r += m;
        }
        // огонь: ровное шипение и треск
        if A.fire > 0.001 {
            if white(&mut A.noise) > 1.0 - 0.0008 * A.fire {
                A.crackle = 0.4 + 0.6 * (white(&mut A.noise) + 1.0) * 0.5;
            }
            A.crackle *= 0.992;
            let f = (lowpass(&mut A.fire_low, n, 1800.0) * 0.16 + n * A.crackle * 0.35) * A.fire;
            l += f;
            r += f;
        }
        // ветер и птицы снаружи, тишина с гулом внутри
        let outside = (1.0 - A.indoor) * (1.0 - A.menu_mix * 0.6);
        A.wind_phase += 0.07 / A.rate;
        if A.wind_phase > 1.0 {
            A.wind_phase -= 1.0;
        }
        let gust = 0.6 + 0.4 * sinf(A.wind_phase * TAU);
        let wind = (lowpass(&mut A.wind_low, n, 300.0 + 350.0 * gust) - lowpass(&mut A.wind_band, n, 90.0)) * 0.1 * gust * (0.25 + 0.75 * outside);
        l += wind * 0.9;
        r += wind;
        A.chirp_wait -= 1;
        if A.chirp_wait <= 0 && A.chirp_left == 0 {
            A.chirp_notes = 2 + ((white(&mut A.noise) + 1.0) * 2.0) as i32;
            A.chirp_freq = 2600.0 + (white(&mut A.noise) + 1.0) * 900.0;
            A.chirp_left = (A.rate * 0.09) as i32;
            A.chirp_wait = (A.rate * (2.5 + (white(&mut A.noise) + 1.0) * 4.0)) as i32;
        }
        if A.chirp_left > 0 {
            let t = 1.0 - A.chirp_left as f32 / (A.rate * 0.09);
            let c = osc(&mut A.chirp_phase, A.chirp_freq * (1.0 + 0.35 * sinf(t * 3.14159))) * sinf(t * 3.14159) * 0.045 * outside;
            l += c * 0.4;
            r += c;
            A.chirp_left -= 1;
            if A.chirp_left == 0 {
                A.chirp_notes -= 1;
                if A.chirp_notes > 0 {
                    A.chirp_left = (A.rate * 0.09) as i32;
                    A.chirp_freq *= 1.07;
                }
            }
        }
        // отражения: в помещении слышнее
        let mut wet = 0.0f32;
        for k in 0..4 {
            let echo = A.comb[k][((A.comb_at + 4096 - DELAYS[k]) & 4095) as usize];
            A.comb_low[k] += (echo - A.comb_low[k]) * 0.45;
            wet += A.comb_low[k] * (if k & 1 != 0 { -1.0 } else { 1.0 });
            A.comb[k][A.comb_at as usize] = send * 0.3 + A.comb_low[k] * (0.55 + 0.25 * A.indoor);
        }
        A.comb_at = (A.comb_at + 1) & 4095;
        let mix = 0.08 + 0.4 * A.indoor;
        l += wet * mix;
        r -= wet * mix * 0.6;
        l *= A.sound;
        r *= A.sound;

        let music = A.music * (0.3 + 0.7 * A.menu_mix);
        if music > 0.002 {
            let mut ml = 0.0f32;
            let mut mr = 0.0f32;
            music_sample(&mut ml, &mut mr);
            l += ml * music * 1.5;
            r += mr * music * 1.5;
        }
        // мягкий ограничитель
        l *= 0.55;
        r *= 0.55;
        *out.add(i * 2) = l / sqrtf(1.0 + l * l);
        *out.add(i * 2 + 1) = r / sqrtf(1.0 + r * r);
    }
}

// ---------- вывод звука ----------
#[cfg(target_os = "android")]
mod out {
    use super::*;
    use core::ffi::c_void;
    extern "C" {
        fn dlopen(name: *const u8, flags: i32) -> *mut c_void;
        fn dlsym(lib: *mut c_void, name: *const u8) -> *mut c_void;
    }
    type DataCallback = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, i32) -> i32;
    type ErrorCallback = extern "C" fn(*mut c_void, *mut c_void, i32);
    #[repr(C)]
    struct Api {
        create: unsafe extern "C" fn(*mut *mut c_void) -> i32,
        format: unsafe extern "C" fn(*mut c_void, i32),
        channels: unsafe extern "C" fn(*mut c_void, i32),
        rate: unsafe extern "C" fn(*mut c_void, i32),
        mode: unsafe extern "C" fn(*mut c_void, i32),
        data: unsafe extern "C" fn(*mut c_void, DataCallback, *mut c_void),
        error: unsafe extern "C" fn(*mut c_void, ErrorCallback, *mut c_void),
        open: unsafe extern "C" fn(*mut c_void, *mut *mut c_void) -> i32,
        remove: unsafe extern "C" fn(*mut c_void) -> i32,
        actual_rate: unsafe extern "C" fn(*mut c_void) -> i32,
        start: unsafe extern "C" fn(*mut c_void) -> i32,
        stop: unsafe extern "C" fn(*mut c_void) -> i32,
        close: unsafe extern "C" fn(*mut c_void) -> i32,
    }
    static mut API: [*mut c_void; 13] = [core::ptr::null_mut(); 13];
    static mut STREAM: *mut c_void = core::ptr::null_mut();
    static BROKEN: AtomicI32 = AtomicI32::new(0);
    static PAUSED: AtomicI32 = AtomicI32::new(0);
    static mut PLAYING: i32 = 0;
    static mut READY: bool = false;
    static mut LOADED: bool = false;

    extern "C" fn on_data(_s: *mut c_void, _user: *mut c_void, data: *mut c_void, frames: i32) -> i32 {
        unsafe { audio_render(data as *mut f32, frames) };
        0
    }
    extern "C" fn on_error(_s: *mut c_void, _user: *mut c_void, _error: i32) {
        BROKEN.store(1, SeqCst);
    }
    unsafe fn api() -> &'static Api { &*(core::ptr::addr_of!(API) as *const Api) }

    /// AAudio есть с Android 8; библиотеку открываем по ходу, чтобы на старых игра просто молчала
    #[no_mangle]
    pub unsafe extern "C" fn audio_open() {
        if !LOADED {
            let lib = dlopen(b"libaaudio.so\0".as_ptr(), 2);
            if lib.is_null() {
                return;
            }
            const NAMES: [&[u8]; 13] = [
                b"AAudio_createStreamBuilder\0", b"AAudioStreamBuilder_setFormat\0", b"AAudioStreamBuilder_setChannelCount\0",
                b"AAudioStreamBuilder_setSampleRate\0", b"AAudioStreamBuilder_setPerformanceMode\0", b"AAudioStreamBuilder_setDataCallback\0",
                b"AAudioStreamBuilder_setErrorCallback\0", b"AAudioStreamBuilder_openStream\0", b"AAudioStreamBuilder_delete\0",
                b"AAudioStream_getSampleRate\0", b"AAudioStream_requestStart\0", b"AAudioStream_requestStop\0", b"AAudioStream_close\0",
            ];
            for i in 0..13 {
                API[i] = dlsym(lib, NAMES[i].as_ptr());
                if API[i].is_null() {
                    return;
                }
            }
            LOADED = true;
        }
        let a = api();
        let mut b: *mut c_void = core::ptr::null_mut();
        if (a.create)(&mut b) != 0 || b.is_null() {
            return;
        }
        (a.format)(b, 2); // float
        (a.channels)(b, 2);
        (a.rate)(b, 48000);
        (a.mode)(b, 12); // низкая задержка
        (a.data)(b, on_data, core::ptr::null_mut());
        (a.error)(b, on_error, core::ptr::null_mut());
        let bad = (a.open)(b, core::ptr::addr_of_mut!(STREAM));
        (a.remove)(b);
        if bad != 0 || STREAM.is_null() {
            STREAM = core::ptr::null_mut();
            return;
        }
        let rate = (a.actual_rate)(STREAM);
        if !READY {
            audio_init(if rate > 0 { rate } else { 48000 });
            READY = true;
        } else {
            A.rate = (if rate > 0 { rate } else { 48000 }) as f32;
        }
        BROKEN.store(0, SeqCst);
        PLAYING = 0;
        audio_check();
    }
    #[no_mangle]
    pub unsafe extern "C" fn audio_close() {
        if STREAM.is_null() {
            return;
        }
        let a = api();
        (a.stop)(STREAM);
        (a.close)(STREAM);
        STREAM = core::ptr::null_mut();
    }
    /// зовётся из любого потока; сам поток звука трогает только игровой, в audio_check
    #[no_mangle]
    pub unsafe extern "C" fn audio_pause(p: bool) {
        PAUSED.store(p as i32, SeqCst);
    }
    #[no_mangle]
    pub unsafe extern "C" fn audio_check() {
        if STREAM.is_null() {
            return;
        }
        // выдернули наушники и т.п.: открываем поток заново
        if BROKEN.load(SeqCst) != 0 {
            audio_close();
            audio_open();
            return;
        }
        let want = (PAUSED.load(SeqCst) == 0) as i32;
        if want == PLAYING {
            return;
        }
        PLAYING = want;
        let a = api();
        if want != 0 {
            (a.start)(STREAM);
        } else {
            (a.stop)(STREAM);
        }
    }
}
// на iPhone звук в ios/audio_ios.c
#[cfg(not(any(target_os = "android", target_vendor = "apple")))]
mod out {
    #[no_mangle] pub extern "C" fn audio_open() {}
    #[no_mangle] pub extern "C" fn audio_close() {}
    #[no_mangle] pub extern "C" fn audio_pause(_p: bool) {}
    #[no_mangle] pub extern "C" fn audio_check() {}
}
