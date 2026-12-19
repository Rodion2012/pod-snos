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

    // physics (phys.c)
    pub fn emit(w: *mut World, kind: i32, pos: *const f32, power: f32, mat: u8);
    pub fn settle_loose(w: *mut World);
    pub fn phys_reset(w: *mut World);
    pub fn phys_step(w: *mut World, dt: f32) -> f32;
    pub fn phys_blast(w: *mut World, c: *const f32, r: f32);
    pub fn phys_wake(w: *mut World, c: *const f32, r: f32);
    pub fn body_free(w: *mut World, body: i32);
    // машины, дроны, солдаты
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
