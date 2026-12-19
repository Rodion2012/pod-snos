//! Всё, что Rust берёт у C: libc, математика и ещё не переписанные модули (физика, машины, дроны, город).
#![allow(dead_code)]
use crate::types::World;

extern "C" {
    pub fn abort() -> !;
    pub fn malloc(n: usize) -> *mut u8;
    pub fn realloc(p: *mut u8, n: usize) -> *mut u8;
    pub fn free(p: *mut u8);

    pub fn sqrtf(x: f32) -> f32;
    pub fn floorf(x: f32) -> f32;
    pub fn ceilf(x: f32) -> f32;

    // машины, дроны, солдаты
    pub fn car_forces(w: *mut World, dt: f32);
    pub fn car_hit(w: *mut World, car: i32, at: *const f32, speed: f32);
    pub fn car_carve(w: *mut World, body: i32, at: *const f32, r: f32, push: *const f32);
    pub fn car_supported(w: *const World, b: *const crate::types::Body) -> bool;
    pub fn drone_forces(w: *mut World, dt: f32);
    pub fn drone_hit(w: *mut World, at: *const f32, speed: f32);
    pub fn car_blast(w: *mut World, c: *const f32, r: f32);
    pub fn car_update(w: *mut World, dt: f32);
    pub fn car_register_type(w: *mut World, x: i32, z: i32, paint: u8, heading: i32, kind: i32) -> i32;
    pub fn drone_blast(w: *mut World, c: *const f32, r: f32);
    pub fn drone_update(w: *mut World, dt: f32);
    pub fn uav_update(w: *mut World, dt: f32);
    pub fn bot_blast(w: *mut World, c: *const f32, r: f32);
    pub fn bots_update(w: *mut World, dt: f32);
    pub fn bots_spawn(w: *mut World, spots: *const [i32; 2], n: i32);
    // город (town.c)
    pub fn gen_chunk(w: *mut World, gcx: i32, gcz: i32, bx: i32, bz: i32);
}
