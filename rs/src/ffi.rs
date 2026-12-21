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
    pub fn sinf(x: f32) -> f32;
    pub fn cosf(x: f32) -> f32;
    pub fn atan2f(y: f32, x: f32) -> f32;
    pub fn expf(x: f32) -> f32;
    pub fn exp2f(x: f32) -> f32;
    pub fn fmodf(x: f32, y: f32) -> f32;
    // рендер (render.c)
    pub fn cast_ray(w: *const World, blocks: *const u8, o: *const f32, d: *const f32, max: f32, through_glass: bool) -> crate::types::Hit;

    // машины, дроны, солдаты
    // город (town.c)
    pub fn font_glyph(c: u32) -> *const u8;
    pub fn font_next(s: *mut *const u8) -> u32;
}
