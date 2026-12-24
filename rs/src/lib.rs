//! Под снос: ядро игры на Rust. Подключается к C-коду через тот же интерфейс, что описан в core.h.
//! Без std: только core и функции libc (malloc, memset, математика), поэтому один и тот же код
//! собирается и для компьютера (тесты), и для Android/iOS.
#![no_std]
#![allow(clippy::all)]
#![allow(static_mut_refs)]

#[cfg(not(target_os = "ios"))]
mod android;
mod audio;
mod car;
mod drone;
mod ffi;
mod font;
mod game;
mod gpu;
mod shaders;
mod fontdata;
#[cfg(any(target_os = "android", feature = "jni"))]
mod netjni;
mod phys;
mod gundata;
mod render;
mod screens;
mod thumbs;
mod stream;
mod town;
mod types;
mod ui;
mod update;
mod water;
mod world;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { ffi::abort() }
}

/// Раскладка структур для проверки совпадения с C: индекс → смещение или размер.
#[no_mangle]
pub extern "C" fn rs_layout(i: i32) -> usize {
    use core::mem::{offset_of, size_of};
    use types::*;
    match i {
        0 => size_of::<World>(),
        1 => size_of::<Body>(),
        2 => size_of::<Car>(),
        3 => size_of::<Drone>(),
        4 => size_of::<Bot>(),
        5 => size_of::<Uav>(),
        6 => size_of::<Region>(),
        7 => size_of::<Source>(),
        8 => size_of::<Debris>(),
        9 => size_of::<Puff>(),
        10 => offset_of!(World, body),
        11 => offset_of!(World, burn),
        12 => offset_of!(World, event),
        13 => offset_of!(World, pending),
        14 => offset_of!(World, debris),
        15 => offset_of!(World, smoke),
        16 => offset_of!(World, flash),
        17 => offset_of!(World, rng),
        18 => offset_of!(World, region),
        19 => offset_of!(World, lamp),
        20 => offset_of!(World, sun),
        21 => offset_of!(World, water),
        22 => offset_of!(World, listed),
        23 => offset_of!(World, wet),
        24 => offset_of!(World, water_wait),
        25 => offset_of!(World, source),
        26 => offset_of!(World, car),
        27 => offset_of!(World, drone),
        28 => offset_of!(World, uav),
        29 => offset_of!(World, bot),
        30 => offset_of!(World, alarm),
        31 => offset_of!(World, fog_on),
        32 => offset_of!(World, stream),
        33 => offset_of!(World, ox),
        34 => offset_of!(World, uav_boom),
        35 => offset_of!(World, top),
        36 => offset_of!(World, ground),
        37 => offset_of!(World, nwet),
        38 => offset_of!(World, water_tick),
        39 => offset_of!(Body, pos),
        40 => offset_of!(Body, wet),
        41 => offset_of!(Body, scooter),
        42 => offset_of!(Car, lane),
        43 => offset_of!(Car, wheels),
        44 => offset_of!(Drone, phase),
        45 => offset_of!(Bot, pose),
        46 => size_of::<Game>(),
        47 => offset_of!(Game, set),
        48 => offset_of!(Game, cam),
        49 => offset_of!(Game, held),
        50 => offset_of!(Game, pad),
        51 => offset_of!(Game, frame),
        52 => offset_of!(Game, msg),
        53 => offset_of!(Game, uav_cam),
        54 => offset_of!(Game, ring_n),
        55 => offset_of!(Game, destroyed),
        _ => 0,
    }
}

// Предкомпилированные части core ссылаются на personality-функцию раскрутки стека; при panic=abort она не нужна.
#[no_mangle]
pub extern "C" fn rust_eh_personality() {}
