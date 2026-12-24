//! Машины (бывший car.c). Припаркованная — обычные кубики мира; стоит сесть в неё или взорвать рядом,
//! она становится твёрдым телом на четырёх колёсах с подвеской. Бьётся, мнётся, горит, тонет.
use crate::ffi::*;
use crate::phys::{body_spawn, emit};
use crate::types::*;
use crate::world::{after_damage, blast, break_voxel, puff, rng_f, rng_next, set_voxel, spawn_debris};
use core::ptr::null_mut;

const SPRING: f32 = 2.85; // длина луча подвески: 2.5 до земли и ход пружины
const MOUNT: f32 = 2.5;
const CAR_W: usize = 7;
const CAR_H: usize = 7;
const CAR_D: usize = 15;
const VT_COUNT: usize = 13;
const HWY_CZ: i32 = 3;

const VT_SEDAN: i32 = 0;
const VT_SPORT: i32 = 1;
const VT_JEEP: i32 = 2;
const VT_PICKUP: i32 = 3;
const VT_VAN: i32 = 4;
const VT_TAXI: i32 = 5;
const VT_POLICE: i32 = 6;
const VT_AMBULANCE: i32 = 7;
const VT_FIRE: i32 = 8;
const VT_TRUCK: i32 = 9;
const VT_BUS: i32 = 10;
const VT_SCOOTER: i32 = 11;
const VT_MOPED: i32 = 12;

const CONCRETE_: u8 = CONCRETE;
const TILE: u8 = 14;

type Model = [[[u8; CAR_W]; CAR_H]; CAR_D];

#[inline(always)] fn fabs(x: f32) -> f32 { f32::from_bits(x.to_bits() & 0x7fff_ffff) }
#[inline(always)]
fn mv(m: &[f32], v: &[f32], o: &mut [f32; 3]) {
    for k in 0..3 {
        o[k] = m[k * 3] * v[0] + m[k * 3 + 1] * v[1] + m[k * 3 + 2] * v[2];
    }
}
#[inline(always)]
fn mtv(m: &[f32], v: &[f32], o: &mut [f32; 3]) {
    for k in 0..3 {
        o[k] = m[k] * v[0] + m[3 + k] * v[1] + m[6 + k] * v[2];
    }
}
#[inline(always)] fn dot(a: &[f32], b: &[f32]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
#[inline(always)]
fn cross(a: &[f32], b: &[f32], o: &mut [f32; 3]) {
    o[0] = a[1] * b[2] - a[2] * b[1];
    o[1] = a[2] * b[0] - a[0] * b[2];
    o[2] = a[0] * b[1] - a[1] * b[0];
}
#[inline(always)]
unsafe fn get_voxel(w: *const World, x: i32, y: i32, z: i32) -> u8 {
    if inside(x, y, z) { (*w).v[idx(x, y, z)] } else { AIR }
}

/// Виды машин: все помещаются в одну сетку 7×7×15 с теми же местами колёс, поэтому физика у них общая, а характер разный.
#[repr(C)]
pub struct VType { pub name: *const u8, pub paint: u8, pub power: f32, pub top: f32, pub grip: f32 }
#[repr(transparent)]
pub struct VTypes(pub [VType; VT_COUNT]);
unsafe impl Sync for VTypes {}
macro_rules! vt {
    ($n:expr, $p:expr, $pw:expr, $top:expr, $g:expr) => { VType { name: concat!($n, "\0").as_ptr(), paint: $p, power: $pw, top: $top, grip: $g } };
}
#[no_mangle]
pub static VTYPES: VTypes = VTypes([
    vt!("СЕДАН", BLUE, 1.00, 52.0, 1.00),
    vt!("СПОРТКАР", RED, 1.40, 72.0, 1.20),
    vt!("ВНЕДОРОЖНИК", GREEN, 1.15, 46.0, 1.25),
    vt!("ПИКАП", YELLOW, 1.05, 50.0, 1.05),
    vt!("ФУРГОН", WHITE, 0.85, 44.0, 0.95),
    vt!("ТАКСИ", YELLOW, 1.05, 54.0, 1.00),
    vt!("ПОЛИЦИЯ", WHITE, 1.30, 64.0, 1.10),
    vt!("СКОРАЯ", WHITE, 0.95, 50.0, 1.00),
    vt!("ПОЖАРНАЯ", RED, 0.80, 40.0, 0.95),
    vt!("ГРУЗОВИК", BLUE, 0.75, 40.0, 0.95),
    vt!("МАРШРУТКА", YELLOW, 0.80, 42.0, 0.95),
    vt!("САМОКАТ", GREEN, 1.25, 34.0, 0.90),
    vt!("ЭЛЕКТРОСКУТЕР", RED, 1.45, 48.0, 1.00),
]);
#[inline(always)]
fn vtype(t: u8) -> &'static VType { &VTYPES.0[t as usize % VT_COUNT] }
#[inline(always)]
fn is_scooter(t: i32) -> bool { t == VT_SCOOTER || t == VT_MOPED }

/// Цвет краски для значка в меню.
#[no_mangle]
pub extern "C" fn car_paint_rgb(m: u8) -> u32 {
    match m {
        RED => 0xD8402F,
        BLUE => 0x2F6FD0,
        GREEN => 0x3E9A52,
        YELLOW => 0xE8B823,
        WHITE => 0xE8ECF1,
        _ => 0xB0B8C4,
    }
}

// m[b][y][a]: a — вдоль ширины, b — вдоль длины
macro_rules! cu {
    ($m:expr, $a0:expr, $y0:expr, $b0:expr, $a1:expr, $y1:expr, $b1:expr, $mat:expr) => {
        for b in ($b0 as usize)..=($b1 as usize) {
            for y in ($y0 as usize)..=($y1 as usize) {
                for a in ($a0 as usize)..=($a1 as usize) {
                    $m[b][y][a] = $mat;
                }
            }
        }
    };
}

fn wheels_and_axles(m: &mut Model) {
    let mut w = 1usize;
    while w <= 11 {
        cu!(m, 0, 0, w, 0, 1, w + 2, BLACK);
        cu!(m, 6, 0, w, 6, 1, w + 2, BLACK);
        cu!(m, 1, 1, w + 1, 5, 1, w + 1, METAL);
        w += 10;
    }
}

#[no_mangle]
pub unsafe extern "C" fn car_model(out: *mut Model, paint: u8, kind: i32) {
    let m = &mut *out;
    *m = [[[AIR; CAR_W]; CAR_H]; CAR_D];
    if !is_scooter(kind) {
        wheels_and_axles(m);
    }
    match kind {
        VT_SCOOTER => {
            // электросамокат: колёса друг за другом, площадка с батареей, стойка и руль
            cu!(m, 3, 0, 1, 3, 1, 3, BLACK); cu!(m, 3, 0, 11, 3, 1, 13, BLACK); // колёса
            cu!(m, 3, 1, 2, 3, 1, 2, METAL); cu!(m, 3, 1, 12, 3, 1, 12, METAL); // оси
            cu!(m, 2, 2, 4, 4, 2, 12, paint); // площадка
            cu!(m, 2, 3, 6, 4, 3, 10, BLACK); // батарея под ногами
            cu!(m, 3, 2, 3, 3, 2, 3, METAL); // вилка
            cu!(m, 3, 3, 3, 3, 6, 3, METAL); // стойка
            cu!(m, 1, 6, 3, 5, 6, 3, BLACK); // руль
            cu!(m, 3, 3, 1, 3, 3, 1, LAMPGLASS); // фара
            cu!(m, 3, 3, 13, 3, 3, 13, RED); // стоп-сигнал на крыле
            cu!(m, 3, 4, 11, 3, 4, 12, BLACK); // заднее крыло
        }
        VT_MOPED => {
            // электроскутер: сиденье, щиток, фара, багажник
            cu!(m, 3, 0, 1, 3, 1, 3, BLACK); cu!(m, 3, 0, 11, 3, 1, 13, BLACK);
            cu!(m, 3, 1, 2, 3, 1, 2, METAL); cu!(m, 3, 1, 12, 3, 1, 12, METAL);
            cu!(m, 2, 2, 4, 4, 2, 12, paint); // низкая подножка
            cu!(m, 2, 3, 9, 4, 4, 13, paint); // кузов под сиденьем
            cu!(m, 2, 5, 9, 4, 5, 12, BLACK); // сиденье
            cu!(m, 2, 3, 4, 4, 5, 5, paint); // щиток спереди
            cu!(m, 3, 3, 3, 3, 3, 3, METAL); cu!(m, 3, 4, 3, 3, 6, 3, METAL); // вилка и стойка
            cu!(m, 1, 6, 3, 5, 6, 3, BLACK); // руль
            cu!(m, 3, 4, 2, 3, 5, 2, LAMPGLASS); // фара
            cu!(m, 2, 3, 14, 4, 3, 14, RED); // задний свет
            cu!(m, 2, 6, 13, 4, 6, 14, METAL); // багажник
            cu!(m, 3, 4, 11, 3, 4, 12, BLACK);
        }
        VT_SPORT => {
            // низкий клин, длинный капот, антикрыло
            cu!(m, 0, 2, 0, 6, 2, 14, paint);
            cu!(m, 0, 3, 2, 6, 3, 13, paint);
            cu!(m, 1, 4, 5, 5, 4, 10, GLASS);
            cu!(m, 1, 5, 6, 5, 5, 9, paint);
            cu!(m, 0, 4, 5, 0, 4, 10, paint); cu!(m, 6, 4, 5, 6, 4, 10, paint);
            cu!(m, 3, 3, 2, 3, 3, 4, WHITE); // полоса на капоте
            cu!(m, 0, 4, 13, 0, 5, 13, BLACK); cu!(m, 6, 4, 13, 6, 5, 13, BLACK);
            cu!(m, 0, 5, 13, 6, 5, 14, BLACK);
            cu!(m, 1, 2, 0, 1, 2, 0, LAMPGLASS); cu!(m, 5, 2, 0, 5, 2, 0, LAMPGLASS);
            cu!(m, 1, 3, 14, 1, 3, 14, RED); cu!(m, 5, 3, 14, 5, 3, 14, RED);
            cu!(m, 2, 4, 7, 2, 4, 7, DARKWOOD); cu!(m, 4, 4, 7, 4, 4, 7, DARKWOOD);
        }
        VT_JEEP => {
            // высокий кузов, запаска сзади, кенгурятник
            cu!(m, 0, 2, 0, 6, 4, 14, paint);
            cu!(m, 0, 5, 3, 6, 5, 11, GLASS);
            cu!(m, 1, 5, 4, 5, 5, 10, AIR);
            cu!(m, 0, 5, 3, 0, 5, 3, paint); cu!(m, 6, 5, 3, 6, 5, 3, paint); cu!(m, 0, 5, 11, 0, 5, 11, paint); cu!(m, 6, 5, 11, 6, 5, 11, paint);
            cu!(m, 0, 6, 3, 6, 6, 11, paint);
            cu!(m, 0, 2, 0, 6, 2, 0, METAL); cu!(m, 1, 3, 0, 1, 3, 0, LAMPGLASS); cu!(m, 5, 3, 0, 5, 3, 0, LAMPGLASS);
            cu!(m, 2, 3, 14, 4, 5, 14, BLACK); cu!(m, 0, 3, 14, 0, 3, 14, RED); cu!(m, 6, 3, 14, 6, 3, 14, RED);
            cu!(m, 1, 6, 5, 1, 6, 10, METAL); cu!(m, 5, 6, 5, 5, 6, 10, METAL); // багажник
            cu!(m, 2, 5, 7, 2, 5, 7, DARKWOOD); cu!(m, 4, 5, 7, 4, 5, 7, DARKWOOD);
        }
        VT_PICKUP => {
            // кабина впереди, открытый кузов с ящиками
            cu!(m, 0, 2, 0, 6, 3, 7, paint);
            cu!(m, 0, 4, 2, 6, 5, 7, GLASS);
            cu!(m, 1, 4, 3, 5, 5, 6, AIR);
            cu!(m, 0, 4, 2, 0, 5, 2, paint); cu!(m, 6, 4, 2, 6, 5, 2, paint); cu!(m, 0, 4, 7, 6, 5, 7, paint);
            cu!(m, 0, 6, 2, 6, 6, 7, paint);
            cu!(m, 0, 2, 8, 6, 2, 14, paint);
            cu!(m, 0, 3, 8, 0, 4, 14, paint); cu!(m, 6, 3, 8, 6, 4, 14, paint); cu!(m, 0, 3, 14, 6, 4, 14, paint);
            cu!(m, 1, 3, 9, 3, 4, 11, GOODS); cu!(m, 4, 3, 12, 5, 3, 13, GOODS);
            cu!(m, 1, 3, 0, 1, 3, 0, LAMPGLASS); cu!(m, 5, 3, 0, 5, 3, 0, LAMPGLASS);
            cu!(m, 1, 3, 14, 1, 3, 14, RED); cu!(m, 5, 3, 14, 5, 3, 14, RED);
            cu!(m, 2, 4, 4, 2, 4, 4, DARKWOOD); cu!(m, 4, 4, 4, 4, 4, 4, DARKWOOD);
        }
        VT_VAN | VT_AMBULANCE => {
            // кабина и высокий кузов-фургон
            cu!(m, 0, 2, 0, 6, 3, 14, paint);
            cu!(m, 0, 4, 2, 6, 5, 4, GLASS);
            cu!(m, 1, 4, 3, 5, 5, 4, AIR);
            cu!(m, 0, 4, 2, 0, 5, 2, paint); cu!(m, 6, 4, 2, 6, 5, 2, paint);
            cu!(m, 0, 4, 5, 6, 6, 14, paint);
            cu!(m, 0, 6, 2, 6, 6, 4, paint);
            cu!(m, 0, 5, 6, 0, 5, 7, GLASS); cu!(m, 6, 5, 6, 6, 5, 7, GLASS);
            cu!(m, 1, 3, 0, 1, 3, 0, LAMPGLASS); cu!(m, 5, 3, 0, 5, 3, 0, LAMPGLASS);
            cu!(m, 1, 3, 14, 1, 3, 14, RED); cu!(m, 5, 3, 14, 5, 3, 14, RED);
            cu!(m, 3, 4, 14, 3, 5, 14, BLACK); // створки сзади
            cu!(m, 2, 4, 3, 2, 4, 3, DARKWOOD); cu!(m, 4, 4, 3, 4, 4, 3, DARKWOOD);
            if kind == VT_AMBULANCE {
                cu!(m, 0, 3, 6, 0, 3, 14, RED); cu!(m, 6, 3, 6, 6, 3, 14, RED); // полоса
                cu!(m, 0, 5, 10, 0, 5, 12, RED); cu!(m, 0, 4, 11, 0, 6, 11, RED); // крест
                cu!(m, 6, 5, 10, 6, 5, 12, RED); cu!(m, 6, 4, 11, 6, 6, 11, RED);
                cu!(m, 1, 6, 3, 2, 6, 3, RED); cu!(m, 4, 6, 3, 5, 6, 3, BLUE); // мигалки
            }
        }
        VT_FIRE => {
            // кабина, цистерна и лестница на крыше
            cu!(m, 0, 2, 0, 6, 3, 14, paint);
            cu!(m, 0, 4, 0, 6, 5, 5, paint);
            cu!(m, 0, 4, 1, 6, 5, 2, GLASS);
            cu!(m, 1, 4, 1, 5, 5, 2, AIR);
            cu!(m, 0, 4, 6, 6, 5, 14, paint);
            cu!(m, 0, 3, 6, 0, 3, 14, WHITE); cu!(m, 6, 3, 6, 6, 3, 14, WHITE);
            cu!(m, 1, 6, 6, 1, 6, 14, METAL); cu!(m, 5, 6, 6, 5, 6, 14, METAL);
            let mut k = 7usize;
            while k <= 14 {
                cu!(m, 2, 6, k, 4, 6, k, METAL);
                k += 2;
            }
            cu!(m, 2, 6, 1, 2, 6, 1, RED); cu!(m, 4, 6, 1, 4, 6, 1, BLUE);
            cu!(m, 1, 3, 0, 1, 3, 0, LAMPGLASS); cu!(m, 5, 3, 0, 5, 3, 0, LAMPGLASS);
            cu!(m, 1, 3, 14, 1, 3, 14, YELLOW); cu!(m, 5, 3, 14, 5, 3, 14, YELLOW);
        }
        VT_TRUCK => {
            // кабина и грузовой фургон
            cu!(m, 0, 2, 0, 6, 3, 14, METAL);
            cu!(m, 0, 4, 0, 6, 5, 4, paint);
            cu!(m, 0, 4, 1, 6, 5, 2, GLASS);
            cu!(m, 1, 4, 1, 5, 5, 2, AIR);
            cu!(m, 0, 4, 5, 6, 6, 14, WHITE);
            cu!(m, 0, 6, 0, 6, 6, 4, paint);
            cu!(m, 0, 4, 5, 0, 5, 6, paint); cu!(m, 6, 4, 5, 6, 5, 6, paint);
            cu!(m, 1, 3, 0, 1, 3, 0, LAMPGLASS); cu!(m, 5, 3, 0, 5, 3, 0, LAMPGLASS);
            cu!(m, 1, 3, 14, 1, 3, 14, RED); cu!(m, 5, 3, 14, 5, 3, 14, RED);
            cu!(m, 0, 5, 8, 0, 5, 12, paint); cu!(m, 6, 5, 8, 6, 5, 12, paint); // полоса по борту
        }
        VT_BUS => {
            // маршрутка: длинная, с окнами по бортам и пустым салоном
            cu!(m, 0, 2, 0, 6, 3, 14, paint);
            cu!(m, 0, 4, 0, 6, 6, 14, paint);
            cu!(m, 1, 4, 1, 5, 5, 13, AIR);
            let mut k = 2usize;
            while k <= 12 {
                cu!(m, 0, 4, k, 0, 5, k + 1, GLASS);
                cu!(m, 6, 4, k, 6, 5, k + 1, GLASS);
                k += 2;
            }
            cu!(m, 1, 4, 0, 5, 5, 1, GLASS); // лобовое
            cu!(m, 1, 4, 1, 5, 5, 1, AIR);
            cu!(m, 2, 4, 3, 2, 4, 3, DARKWOOD); cu!(m, 4, 4, 3, 4, 4, 3, DARKWOOD);
            cu!(m, 2, 4, 6, 2, 4, 6, DARKWOOD); cu!(m, 4, 4, 6, 4, 4, 6, DARKWOOD);
            cu!(m, 2, 4, 9, 2, 4, 9, DARKWOOD); cu!(m, 4, 4, 9, 4, 4, 9, DARKWOOD);
            cu!(m, 0, 6, 0, 6, 6, 14, WHITE);
            cu!(m, 1, 3, 0, 1, 3, 0, LAMPGLASS); cu!(m, 5, 3, 0, 5, 3, 0, LAMPGLASS);
            cu!(m, 1, 3, 14, 1, 3, 14, RED); cu!(m, 5, 3, 14, 5, 3, 14, RED);
        }
        _ => {
            // седан; такси и полиция — с отличиями
            cu!(m, 0, 2, 0, 6, 3, 14, paint);
            cu!(m, 0, 4, 4, 6, 5, 11, GLASS);
            cu!(m, 1, 4, 5, 5, 5, 10, AIR);
            cu!(m, 0, 4, 4, 0, 5, 4, paint); cu!(m, 6, 4, 4, 6, 5, 4, paint);
            cu!(m, 0, 4, 11, 0, 5, 11, paint); cu!(m, 6, 4, 11, 6, 5, 11, paint);
            cu!(m, 0, 6, 4, 6, 6, 11, paint);
            cu!(m, 1, 3, 0, 1, 3, 0, LAMPGLASS); cu!(m, 5, 3, 0, 5, 3, 0, LAMPGLASS);
            cu!(m, 1, 3, 14, 1, 3, 14, RED); cu!(m, 5, 3, 14, 5, 3, 14, RED);
            cu!(m, 2, 2, 0, 4, 2, 0, BLACK);
            cu!(m, 2, 4, 8, 2, 4, 8, DARKWOOD); cu!(m, 4, 4, 8, 4, 4, 8, DARKWOOD);
            if kind == VT_TAXI {
                cu!(m, 2, 6, 7, 4, 6, 8, LAMPGLASS); // светящийся фонарь на крыше
                let mut b = 1usize;
                while b <= 13 {
                    m[b][3][0] = BLACK; // шашечки
                    m[b][3][6] = BLACK;
                    b += 2;
                }
            }
            if kind == VT_POLICE {
                cu!(m, 0, 3, 3, 0, 3, 12, BLUE); cu!(m, 6, 3, 3, 6, 3, 12, BLUE);
                cu!(m, 0, 2, 3, 0, 2, 12, BLACK); cu!(m, 6, 2, 3, 6, 2, 12, BLACK);
                cu!(m, 1, 6, 6, 2, 6, 9, RED); cu!(m, 4, 6, 6, 5, 6, 9, BLUE); // мигалки
            }
        }
    }
}

/// Клетка модели (a, b) припаркованной машины в мире.
fn grid_cell(c: &Car, a: i32, b: i32) -> (i32, i32) {
    let (cw, cd) = (CAR_W as i32, CAR_D as i32);
    match c.heading {
        0 => (c.x + a, c.z + b),
        1 => (c.x + b, c.z + cw - 1 - a),
        2 => (c.x + cw - 1 - a, c.z + cd - 1 - b),
        _ => (c.x + cd - 1 - b, c.z + a),
    }
}

#[no_mangle]
pub unsafe extern "C" fn car_register(w: *mut World, x: i32, z: i32, paint: u8, heading: i32) -> i32 {
    car_register_type(w, x, z, paint, heading, VT_SEDAN)
}
#[no_mangle]
pub unsafe extern "C" fn car_register_type(wp: *mut World, x: i32, z: i32, paint: u8, heading: i32, kind: i32) -> i32 {
    let w = &mut *wp;
    let mut slot: i32 = -1;
    for k in 0..w.ncar as usize {
        if w.car[k].state == CAR_NONE && !w.car[k].driven {
            slot = k as i32;
            break;
        }
    }
    if slot < 0 {
        if w.ncar as usize >= MAX_CARS {
            return -1;
        }
        slot = w.ncar;
        w.ncar += 1;
    }
    let c = &mut w.car[slot as usize];
    core::ptr::write_bytes(c as *mut Car as *mut u8, 0, core::mem::size_of::<Car>());
    c.state = CAR_PARKED;
    c.kind = (kind % VT_COUNT as i32) as u8;
    c.paint = paint;
    c.heading = heading as u8;
    c.x = x;
    c.z = z;
    c.hp = 100.0;
    c.wheels = 15;
    c.body = -1;
    slot
}

static mut PLACE_M: Model = [[[0; CAR_W]; CAR_H]; CAR_D];
static mut WAKE_M: Model = [[[0; CAR_W]; CAR_H]; CAR_D];
static mut WAKE_VOX: [u8; CAR_W * CAR_H * CAR_D] = [0; CAR_W * CAR_H * CAR_D];

#[no_mangle]
pub unsafe extern "C" fn car_place(w: *mut World, i: i32) {
    let c = (*w).car[i as usize];
    car_model(&mut PLACE_M, c.paint, c.kind as i32);
    for b in 0..CAR_D {
        for y in 0..CAR_H {
            for a in 0..CAR_W {
                let v = PLACE_M[b][y][a];
                if v == AIR {
                    continue;
                }
                let (x, z) = grid_cell(&c, a as i32, b as i32);
                set_voxel(w, x, GROUND + y as i32, z, v);
            }
        }
    }
}

fn yaw_quat(yaw: f32) -> [f32; 4] {
    unsafe { [0.0, sinf(yaw * 0.5), 0.0, cosf(yaw * 0.5)] }
}
/// Где начало сетки модели в мире при таком повороте.
fn grid_origin(c: &Car) -> [f32; 3] {
    let (cw, cd) = (CAR_W as f32, CAR_D as f32);
    [
        c.x as f32 + if c.heading == 2 { cw } else if c.heading == 3 { cd } else { 0.0 },
        GROUND as f32,
        c.z as f32 + if c.heading == 1 { cw } else if c.heading == 2 { cd } else { 0.0 },
    ]
}

#[no_mangle]
pub unsafe extern "C" fn car_wake(wp: *mut World, i: i32) -> bool {
    let w = &mut *wp;
    let c = &mut w.car[i as usize] as *mut Car;
    if (*c).state != CAR_PARKED {
        return (*c).state == CAR_LIVE;
    }
    car_model(&mut WAKE_M, (*c).paint, (*c).kind as i32);
    let mut all = 0i32;
    let mut here = 0i32;
    WAKE_VOX = [AIR; CAR_W * CAR_H * CAR_D];
    for b in 0..CAR_D {
        for y in 0..CAR_H {
            for a in 0..CAR_W {
                let m = WAKE_M[b][y][a];
                if m == AIR {
                    continue;
                }
                all += 1;
                let (x, z) = grid_cell(&*c, a as i32, b as i32);
                if get_voxel(wp, x, GROUND + y as i32, z) != m {
                    continue;
                }
                WAKE_VOX[a + y * CAR_W + b * CAR_W * CAR_H] = m;
                here += 1;
            }
        }
    }
    if here < all * 2 / 5 {
        // от машины мало что осталось: пусть лежит как есть
        (*c).state = CAR_NONE;
        return false;
    }
    for b in 0..CAR_D {
        for y in 0..CAR_H {
            for a in 0..CAR_W {
                if WAKE_VOX[a + y * CAR_W + b * CAR_W * CAR_H] == 0 {
                    continue;
                }
                let (x, z) = grid_cell(&*c, a as i32, b as i32);
                w.v[idx(x, GROUND + y as i32, z)] = AIR;
                crate::world::mark_damage(x, GROUND + y as i32, z, x, GROUND + y as i32, z);
            }
        }
    }
    let origin = grid_origin(&*c);
    let q = yaw_quat((*c).heading as f32 * 1.5707963);
    (*c).body = body_spawn(wp, WAKE_VOX.as_ptr(), CAR_W as i32, CAR_H as i32, CAR_D as i32, origin.as_ptr(), q.as_ptr(), i + 1);
    if (*c).body >= 0 {
        w.body[(*c).body as usize].scooter = is_scooter((*c).kind as i32);
    }
    (*c).state = CAR_LIVE;
    (*c).hp = 100.0 * here as f32 / all as f32;
    (*c).still = 0.0;
    w.dirty = true;
    true
}

unsafe fn body_of(w: *mut World, i: i32) -> *mut Body {
    let c = &(*w).car[i as usize];
    if c.state != CAR_LIVE {
        return null_mut();
    }
    let b = &mut (*w).body[c.body as usize] as *mut Body;
    if (*b).used && (*b).car == i + 1 { b } else { null_mut() }
}

#[no_mangle]
pub unsafe extern "C" fn car_center(w: *const World, i: i32, out: *mut f32) -> bool {
    let c = &(*w).car[i as usize];
    let out = core::slice::from_raw_parts_mut(out, 3);
    if c.state == CAR_PARKED {
        let turned = c.heading & 1 != 0;
        out[0] = c.x as f32 + (if turned { CAR_D } else { CAR_W }) as f32 * 0.5;
        out[1] = GROUND as f32 + 3.5;
        out[2] = c.z as f32 + (if turned { CAR_W } else { CAR_D }) as f32 * 0.5;
        return true;
    }
    if c.state != CAR_LIVE {
        return false;
    }
    let b = &(*w).body[c.body as usize];
    if !b.used || b.car != i + 1 {
        return false;
    }
    for k in 0..3 {
        out[k] = (b.lo[k] + b.hi[k]) * 0.5;
    }
    true
}

unsafe fn world_of(b: *const Body, x: f32, y: f32, z: f32, out: &mut [f32; 3]) {
    let b = &*b;
    let l = [x - b.com[0], y - b.com[1], z - b.com[2]];
    mv(&b.rot, &l, out);
    for k in 0..3 {
        out[k] += b.pos[k];
    }
}

unsafe fn solid_under(w: *const World, selfb: *const Body, p: &[f32; 3], world: &mut bool) -> bool {
    *world = false;
    if p[1] < GROUND as f32 {
        *world = true;
        return true;
    }
    if get_voxel(w, floorf(p[0]) as i32, floorf(p[1]) as i32, floorf(p[2]) as i32) != AIR {
        *world = true;
        return true;
    }
    for i in 0..MAX_BODIES {
        let b = &(*w).body[i];
        if !b.used || (b as *const Body) == selfb || p[0] < b.lo[0] || p[0] > b.hi[0] || p[1] < b.lo[1] || p[1] > b.hi[1] || p[2] < b.lo[2] || p[2] > b.hi[2] {
            continue;
        }
        let rel = [p[0] - b.pos[0], p[1] - b.pos[1], p[2] - b.pos[2]];
        let mut l = [0.0f32; 3];
        mtv(&b.rot, &rel, &mut l);
        let x = floorf(l[0] + b.com[0]) as i32;
        let y = floorf(l[1] + b.com[1]) as i32;
        let z = floorf(l[2] + b.com[2]) as i32;
        if x >= 0 && y >= 0 && z >= 0 && x < b.w && y < b.h && z < b.d && *b.vox.add((x + y * b.w + z * b.w * b.h) as usize) != 0 {
            return true;
        }
    }
    false
}

const WHEEL: [[f32; 2]; 4] = [[0.6, 2.5], [6.4, 2.5], [0.6, 12.5], [6.4, 12.5]];
// у самоката и скутера колёса друг за другом посередине: узкая колея, поэтому их держит стабилизатор
const WHEEL_S: [[f32; 2]; 4] = [[2.6, 2.5], [4.4, 2.5], [2.6, 12.5], [4.4, 12.5]];

/// Расстояние от крепления колеса до опоры вдоль «низа» машины; SPRING — колесо в воздухе.
unsafe fn wheel_ray(w: *const World, b: *const Body, wheel: usize, up: &[f32; 3], mount: &mut [f32; 3]) -> f32 {
    let wp = if (*b).scooter { &WHEEL_S } else { &WHEEL };
    world_of(b, wp[wheel][0], MOUNT, wp[wheel][1], mount);
    let mut d = 0.6f32;
    while d < SPRING {
        let p = [mount[0] - up[0] * d, mount[1] - up[1] * d, mount[2] - up[2] * d];
        let mut world = false;
        if !solid_under(w, b, &p, &mut world) {
            d += 0.12;
            continue;
        }
        if world && up[1] > 0.5 {
            // точная высота верха клетки
            let mut exact = (mount[1] - (floorf(p[1]) + 1.0)) / up[1];
            if p[1] < GROUND as f32 {
                exact = (mount[1] - GROUND as f32) / up[1];
            }
            return clampf(exact, 0.6, d);
        }
        return d;
    }
    SPRING
}

#[no_mangle]
pub unsafe extern "C" fn car_supported(w: *const World, b: *const Body) -> bool {
    let bb = &*b;
    let up = [bb.rot[1], bb.rot[4], bb.rot[7]];
    let mut mount = [0.0f32; 3];
    let mut on = 0;
    for k in 0..4 {
        on += (wheel_ray(w, b, k, &up, &mut mount) < SPRING) as i32;
    }
    on >= 2
}

unsafe fn impulse(b: *mut Body, r: &[f32], j: &[f32]) {
    let b = &mut *b;
    let mut t = [0.0f32; 3];
    let mut dw = [0.0f32; 3];
    for k in 0..3 {
        b.vel[k] += j[k] * b.inv_mass;
    }
    cross(r, j, &mut t);
    mv(&b.inv_world, &t, &mut dw);
    for k in 0..3 {
        b.ang[k] += dw[k];
    }
}
unsafe fn heft(b: *const Body, r: &[f32], n: &[f32]) -> f32 {
    let b = &*b;
    let mut rn = [0.0f32; 3];
    let mut t = [0.0f32; 3];
    let mut u = [0.0f32; 3];
    cross(r, n, &mut rn);
    mv(&b.inv_world, &rn, &mut t);
    cross(&t, r, &mut u);
    1.0 / (b.inv_mass + dot(n, &u))
}

/// С какой скорости машина прошибает материал.
fn ram_speed(m: u8) -> f32 {
    match m {
        GLASS | LAMP | LAMPGLASS | LEAF => 6.0,
        WOOD | DARKWOOD | PARQUET | BOOKS | GOODS | CARPET | BARREL => 10.0,
        CONCRETE_ => 27.0,
        METAL => 36.0,
        BRICK | TILE => 17.0,
        TRUNK => 22.0,
        _ => 14.0,
    }
}

/// На скорости машина проламывает клетки, в которые вот-вот въедет.
unsafe fn ram(wp: *mut World, i: i32, b: *mut Body) {
    let c = &mut (*wp).car[i as usize] as *mut Car;
    let speed = sqrtf(dot(&(*b).vel, &(*b).vel));
    if speed < 7.0 {
        return;
    }
    let ahead = 0.05f32;
    let mut lo = [0i32; 3];
    let mut hi = [0i32; 3];
    for k in 0..3 {
        let a = (*b).vel[k] * ahead;
        lo[k] = floorf((*b).lo[k] + if a < 0.0 { a } else { 0.0 }) as i32;
        hi[k] = floorf((*b).hi[k] + if a > 0.0 { a } else { 0.0 }) as i32;
    }
    if lo[1] < GROUND {
        lo[1] = GROUND;
    }
    let mut weight = 0.0f32;
    let mut at = [0.0f32; 3];
    let mut broken = 0i32;
    let mut what = AIR;
    let mut y = lo[1];
    while y <= hi[1] && broken < 90 {
        for z in lo[2]..=hi[2] {
            for x in lo[0]..=hi[0] {
                let m = get_voxel(wp, x, y, z);
                if m == AIR || speed < ram_speed(m) {
                    continue;
                }
                let rel = [
                    x as f32 + 0.5 - (*b).vel[0] * ahead - (*b).pos[0],
                    y as f32 + 0.5 - (*b).vel[1] * ahead - (*b).pos[1],
                    z as f32 + 0.5 - (*b).vel[2] * ahead - (*b).pos[2],
                ];
                let mut l = [0.0f32; 3];
                mtv(&(*b).rot, &rel, &mut l);
                for k in 0..3 {
                    l[k] += (*b).com[k];
                }
                if l[0] < -0.4 || l[0] > CAR_W as f32 + 0.4 || l[1] < 1.9 || l[1] > CAR_H as f32 + 0.4 || l[2] < -0.4 || l[2] > CAR_D as f32 + 0.4 {
                    continue;
                }
                break_voxel(wp, idx(x, y, z) as i32);
                broken += 1;
                weight += if m == CONCRETE { 2.4 } else if m == BRICK || m == TILE { 2.0 } else if m == METAL { 3.0 } else if m == GLASS || m == LEAF { 0.3 } else { 0.8 };
                at[0] += x as f32 + 0.5;
                at[1] += y as f32 + 0.5;
                at[2] += z as f32 + 0.5;
                what = m;
            }
        }
        y += 1;
    }
    if broken == 0 {
        return;
    }
    (*wp).dirty = true;
    for k in 0..3 {
        at[k] /= broken as f32;
    }
    let keep = clampf(1.0 - weight * 1.1 / (*b).mass, 0.7, 1.0);
    for k in 0..3 {
        (*b).vel[k] *= keep;
    }
    (*c).hp -= weight * speed * 0.0022;
    if broken > 3 {
        emit(wp, EV_BREAK as i32, at.as_ptr(), clampf(speed / 30.0, 0.3, 1.0), what);
        puff(wp, at.as_ptr(), 3.0, 1.3, false);
    }
    if weight > 6.0 && (*c).hit_wait <= 0.0 && speed > 16.0 {
        // мнётся нос (или корма, если задом)
        let front = [(*b).rot[2], (*b).rot[5], (*b).rot[8]];
        let end = if dot(&front, &(*b).vel) < 0.0 { 0.3 } else { CAR_D as f32 - 0.3 };
        let mut p = [0.0f32; 3];
        // порядок вычисления аргументов как у gcc в C-версии: справа налево
        let ry = 2.5 + rng_f(wp) * 1.5;
        let rx = 0.5 + rng_f(wp) * 6.0;
        world_of(b, rx, ry, end, &mut p);
        (*c).hit_wait = 0.3;
        car_carve(wp, (*c).body, p.as_ptr(), 1.0 + speed / 40.0, core::ptr::null());
    }
}

#[no_mangle]
pub unsafe extern "C" fn car_forces(wp: *mut World, dt: f32) {
    for i in 0..(*wp).ncar {
        let c = &mut (*wp).car[i as usize] as *mut Car;
        let b = body_of(wp, i);
        if b.is_null() {
            continue;
        }
        if (*c).driven || (*c).ai {
            (*b).asleep = false;
            (*b).still = 0.0;
        }
        if (*b).asleep {
            (*c).grounded = 4.0;
            continue;
        }
        let up = [(*b).rot[1], (*b).rot[4], (*b).rot[7]];
        let fwd = [-(*b).rot[2], -(*b).rot[5], -(*b).rot[8]];
        let mut right = [0.0f32; 3];
        cross(&up, &fwd, &mut right);
        let vt = vtype((*c).kind);
        let target = (*c).steer * 0.62 / (1.0 + fabs((*c).speed) / 34.0);
        (*c).angle += clampf(target - (*c).angle, -3.0 * dt, 3.0 * dt);
        let mass = (*b).mass;
        let spring = mass * 32.0 / 1.4;
        let damp = mass * 2.2;
        let engine = ((*c).driven || (*c).ai) && !(*c).dead && (*c).flooded < 0.7;
        let mut on = 0;
        for k in 0..4usize {
            if (*c).wheels & (1 << k) == 0 {
                continue;
            }
            let mut mount = [0.0f32; 3];
            let d = wheel_ray(wp, b, k, &up, &mut mount);
            if d >= SPRING {
                continue;
            }
            on += 1;
            let mut arm = [0.0f32; 3];
            let mut vel = [0.0f32; 3];
            for n in 0..3 {
                arm[n] = mount[n] - (*b).pos[n];
            }
            cross(&(*b).ang, &arm, &mut vel);
            for n in 0..3 {
                vel[n] += (*b).vel[n];
            }
            let force = clampf(spring * (SPRING - d) - damp * dot(&vel, &up), 0.0, mass * 48.0);
            let mut j = [0.0f32; 3];
            for n in 0..3 {
                j[n] = up[n] * force * dt;
            }
            impulse(b, &arm, &j);
            // шина: точка приложения на высоте центра тяжести, чтобы не опрокидывало в поворотах
            let mut cp = [0.0f32; 3];
            let mut r = [0.0f32; 3];
            for n in 0..3 {
                cp[n] = mount[n] - up[n] * d - (*b).pos[n];
            }
            let h = dot(&cp, &up);
            for n in 0..3 {
                r[n] = cp[n] - up[n] * h;
            }
            let a = if k < 2 { (*c).angle } else { 0.0 };
            let mut dir = [0.0f32; 3];
            let mut side = [0.0f32; 3];
            let (sa, ca) = (sinf(a), cosf(a));
            for n in 0..3 {
                dir[n] = fwd[n] * ca + right[n] * sa;
            }
            cross(&up, &dir, &mut side);
            cross(&(*b).ang, &r, &mut vel);
            for n in 0..3 {
                vel[n] += (*b).vel[n];
            }
            let vs = dot(&vel, &side);
            let vf = dot(&vel, &dir);
            let grip = (if (*c).handbrake && k >= 2 { 0.45 } else { 1.7 }) * vt.grip;
            let aero = 1.0 + 0.35 * clampf(vf * vf / (vt.top * vt.top), 0.0, 1.5); // прижимная сила на скорости
            // шина теряет сцепление, когда боковое скольжение велико: заносы, а не рельсы
            let slip = fabs(vs) / (fabs(vf) + 6.0);
            let fall = if slip > 0.35 { clampf(1.0 - (slip - 0.35) * 0.9, 0.62, 1.0) } else { 1.0 };
            let limit = grip * aero * fall * (if force > mass * 6.0 { force } else { mass * 6.0 }) * dt;
            let mut js = -vs * heft(b, &r, &side) * 0.18;
            let mut drive = 0.0f32;
            let mut hold = 0.0f32; // разгон и торможение, клеток в секунду за секунду
            if !(*c).driven && !(*c).ai {
                hold = 30.0;
            } else if (*c).handbrake && k >= 2 {
                hold = 40.0;
            } else if engine && (*c).gas > 0.08 {
                if vf < -2.0 {
                    hold = 48.0 * (*c).gas;
                } else {
                    drive = 26.0 * vt.power * (*c).gas * clampf(1.0 - vf / vt.top, 0.0, 1.0);
                }
            } else if engine && (*c).gas < -0.08 {
                if vf > 2.0 {
                    hold = -48.0 * (*c).gas;
                } else {
                    drive = 18.0 * vt.power * (*c).gas * clampf(1.0 + vf / 18.0, 0.0, 1.0);
                }
            } else {
                hold = 5.0;
            }
            let mut jf = drive * mass * 0.25 * dt;
            if hold > 0.0 {
                jf = clampf(-vf, -hold * dt, hold * dt) * mass * 0.25;
            }
            // круг трения: тяга и боковая сила делят один и тот же запас сцепления
            let jlim = limit * 1.15;
            jf = clampf(jf, -jlim, jlim);
            let rest = limit * limit - jf * jf * 0.5;
            let floor_ = limit * limit * 0.25;
            let side_room = sqrtf(if rest > floor_ { rest } else { floor_ });
            js = clampf(js, -side_room, side_room);
            for n in 0..3 {
                j[n] = side[n] * js + dir[n] * jf;
            }
            impulse(b, &r, &j);
            // дым и пыль из-под скользящего колеса
            if k >= 2 && ((*c).driven || (*c).ai) && (fabs(vs) > 7.0 || ((*c).handbrake && fabs(vf) > 8.0)) && rng_next(wp) % 3 == 0 {
                let mut at = [0.0f32; 3];
                for n in 0..3 {
                    at[n] = mount[n] - up[n] * d;
                }
                puff(wp, at.as_ptr(), 1.2, 1.1, false);
            }
        }
        (*c).grounded = on as f32;
        if on >= 2 {
            // стабилизатор: гасит крен и клевки, машину труднее опрокинуть
            let roll = dot(&(*b).ang, &fwd);
            let pitch = dot(&(*b).ang, &right);
            let k = clampf(dt * 2.4, 0.0, 1.0);
            for n in 0..3 {
                (*b).ang[n] -= fwd[n] * roll * k + right[n] * pitch * k * 0.5;
            }
        }
        if on >= 1 && ((*c).driven || (*c).ai) {
            // сопротивление воздуха: скорость упирается в потолок плавно
            let sp = sqrtf(dot(&(*b).vel, &(*b).vel));
            let drag = clampf(sp * 0.0016 * dt, 0.0, 0.05);
            for n in 0..3 {
                (*b).vel[n] -= (*b).vel[n] * drag;
            }
        }
        if on >= 3 {
            // гасим лишнее вращение, чтобы не крутило волчком
            let spin = dot(&(*b).ang, &up);
            let extra = spin * clampf(dt * (if (*c).handbrake { 0.3 } else { 1.6 }), 0.0, 1.0);
            for n in 0..3 {
                (*b).ang[n] -= up[n] * extra;
            }
        }
        ram(wp, i, b);
        let b = body_of(wp, i);
        if b.is_null() {
            continue;
        }
        // брошенная машина засыпает на колёсах
        if !(*c).driven && !(*c).ai && on >= 3 && dot(&(*b).vel, &(*b).vel) < 0.6 && dot(&(*b).ang, &(*b).ang) < 0.05 {
            (*c).still += dt;
        } else {
            (*c).still = 0.0;
        }
        if (*c).still > 0.8 {
            (*b).asleep = true;
            (*b).vel = [0.0; 3];
            (*b).ang = [0.0; 3];
        }
    }
}

unsafe fn wheel_bits(b: *const Body) -> i32 {
    let b = &*b;
    let mut bits = 0;
    for k in 0..4i32 {
        let a = if b.scooter { 3 } else if k & 1 != 0 { 6 } else { 0 };
        let z0 = if k < 2 { 1 } else { 11 };
        let mut n = 0;
        for z in z0..z0 + 3 {
            for y in 0..2 {
                n += (*b.vox.add((a + y * b.w + z * b.w * b.h) as usize) != AIR) as i32;
            }
        }
        if n >= 3 {
            bits |= 1 << k;
        }
    }
    bits
}

static mut MARK: [u8; CAR_W * CAR_H * CAR_D] = [0; CAR_W * CAR_H * CAR_D];
static mut STACK: [i16; CAR_W * CAR_H * CAR_D] = [0; CAR_W * CAR_H * CAR_D];

/// Удар по машине: вмятина, царапины; отвалившиеся куски разлетаются.
#[no_mangle]
pub unsafe extern "C" fn car_carve(wp: *mut World, index: i32, atp: *const f32, r: f32, push: *const f32) {
    let b = &mut (*wp).body[index as usize] as *mut Body;
    if !(*b).used || (*b).car == 0 {
        return;
    }
    let i = (*b).car - 1;
    let c = &mut (*wp).car[i as usize] as *mut Car;
    if (*c).boom {
        return; // свой же взрыв не должен стереть остов
    }
    let at = [*atp, *atp.add(1), *atp.add(2)];
    let mut rel = [0.0f32; 3];
    let mut l = [0.0f32; 3];
    for k in 0..3 {
        rel[k] = at[k] - (*b).pos[k];
    }
    mtv(&(*b).rot, &rel, &mut l);
    for k in 0..3 {
        l[k] += (*b).com[k];
    }
    let mut removed = 0;
    for z in 0..(*b).d {
        for y in 0..(*b).h {
            for x in 0..(*b).w {
                let v = (*b).vox.add((x + y * (*b).w + z * (*b).w * (*b).h) as usize);
                if *v == AIR {
                    continue;
                }
                let dx = x as f32 + 0.5 - l[0];
                let dy = y as f32 + 0.5 - l[1];
                let dz = z as f32 + 0.5 - l[2];
                let d2 = dx * dx + dy * dy + dz * dz;
                let k = if *v == GLASS { 1.7 } else if *v == METAL { 0.7 } else { 1.0 };
                if d2 > r * r * k * k {
                    if d2 < (r + 1.3) * (r + 1.3) && *v == (*c).paint && rng_next(wp) % 4 == 0 {
                        *v = METAL; // содрана краска
                    }
                    continue;
                }
                let mut p = [0.0f32; 3];
                world_of(b, x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5, &mut p);
                if rng_next(wp) % 3 == 0 {
                    spawn_debris(wp, p.as_ptr(), *v, at.as_ptr(), r * 3.0);
                }
                *v = AIR;
                removed += 1;
            }
        }
    }
    (*b).asleep = false;
    (*b).still = 0.0;
    (*c).still = 0.0;
    if !push.is_null() {
        let mut arm = [0.0f32; 3];
        for k in 0..3 {
            arm[k] = at[k] - (*b).pos[k];
        }
        let pu = [*push, *push.add(1), *push.add(2)];
        impulse(b, &arm, &pu);
    }
    if removed == 0 {
        (*wp).version = (*wp).version.wrapping_add(1);
        (*b).version = (*wp).version;
        return;
    }
    (*c).hp -= removed as f32 * 0.12;
    // оставляем самый большой связный кусок, остальное рассыпается
    const N: usize = CAR_W * CAR_H * CAR_D;
    MARK = [0; N];
    let mut label = 0i32;
    let mut best = 0i32;
    let mut best_size = 0i32;
    for s in 0..N {
        if *(*b).vox.add(s) == 0 || MARK[s] != 0 {
            continue;
        }
        label = if label < 250 { label + 1 } else { 250 };
        let mut sp = 0usize;
        let mut count = 0i32;
        STACK[sp] = s as i16;
        sp += 1;
        MARK[s] = label as u8;
        while sp > 0 {
            sp -= 1;
            let q = STACK[sp] as i32;
            let (cw, ch, cd) = (CAR_W as i32, CAR_H as i32, CAR_D as i32);
            let x = q % cw;
            let y = q / cw % ch;
            let z = q / (cw * ch);
            count += 1;
            let nb = [
                if x > 0 { q - 1 } else { -1 },
                if x < cw - 1 { q + 1 } else { -1 },
                if y > 0 { q - cw } else { -1 },
                if y < ch - 1 { q + cw } else { -1 },
                if z > 0 { q - cw * ch } else { -1 },
                if z < cd - 1 { q + cw * ch } else { -1 },
            ];
            for k in 0..6 {
                if nb[k] >= 0 && *(*b).vox.add(nb[k] as usize) != 0 && MARK[nb[k] as usize] == 0 {
                    MARK[nb[k] as usize] = label as u8;
                    STACK[sp] = nb[k] as i16;
                    sp += 1;
                }
            }
        }
        if count > best_size {
            best_size = count;
            best = label;
        }
    }
    let mut loose = 0;
    for s in 0..N {
        if *(*b).vox.add(s) != 0 && MARK[s] as i32 != best {
            if loose % 2 == 0 {
                let mut p = [0.0f32; 3];
                let (cw, ch) = (CAR_W, CAR_H);
                world_of(b, (s % cw) as f32 + 0.5, (s / cw % ch) as f32 + 0.5, (s / (cw * ch)) as f32 + 0.5, &mut p);
                spawn_debris(wp, p.as_ptr(), *(*b).vox.add(s), at.as_ptr(), 9.0);
            }
            loose += 1;
            *(*b).vox.add(s) = AIR;
        }
    }
    (*c).wheels = wheel_bits(b) as u8;
    if best_size < 60 {
        // разнесло в щепки
        free((*b).vox);
        free((*b).pts as *mut u8);
        (*b).vox = null_mut();
        (*b).pts = null_mut();
        (*b).used = false;
        (*c).state = CAR_NONE;
        return;
    }
    crate::phys::body_reshape(wp, index);
}

/// Взрыв рядом: припаркованные оживают, всем достаётся урон.
#[no_mangle]
pub unsafe extern "C" fn car_blast(wp: *mut World, atp: *const f32, r: f32) {
    let at = [*atp, *atp.add(1), *atp.add(2)];
    for i in 0..(*wp).ncar {
        let c = &mut (*wp).car[i as usize] as *mut Car;
        let mut m = [0.0f32; 3];
        if !car_center(wp, i, m.as_mut_ptr()) {
            continue;
        }
        let (dx, dy, dz) = (m[0] - at[0], m[1] - at[1], m[2] - at[2]);
        let d = sqrtf(dx * dx + dy * dy + dz * dz);
        if d > r * 2.0 + 5.0 {
            continue;
        }
        if (*c).state == CAR_PARKED && !car_wake(wp, i) {
            continue;
        }
        let reach = r * 2.0 + 3.0;
        if d < reach {
            (*c).hp -= (1.0 - d / reach) * r * 9.0;
        }
    }
}

/// Удар о стену или упавшим куском (из расчёта столкновений).
#[no_mangle]
pub unsafe extern "C" fn car_hit(wp: *mut World, i: i32, at: *const f32, speed: f32) {
    let c = &mut (*wp).car[i as usize] as *mut Car;
    if speed < 11.0 || (*c).hit_wait > 0.0 || body_of(wp, i).is_null() {
        return;
    }
    (*c).hit_wait = 0.25;
    (*c).hp -= (speed - 11.0) * 1.1;
    car_carve(wp, (*c).body, at, 0.9 + (speed - 11.0) / 16.0, core::ptr::null());
}

unsafe fn explode(wp: *mut World, i: i32) {
    let c = &mut (*wp).car[i as usize] as *mut Car;
    let b = body_of(wp, i);
    if b.is_null() {
        return;
    }
    (*c).dead = true;
    let n = ((*b).w * (*b).h * (*b).d) as usize;
    for s in 0..n {
        let v = (*b).vox.add(s);
        if *v == (*c).paint {
            *v = if rng_next(wp) % 3 != 0 { BLACK } else { DARKWOOD };
        } else if *v == GLASS || *v == LAMPGLASS {
            *v = AIR;
        }
    }
    crate::phys::body_reshape(wp, (*c).body);
    let at = [((*b).lo[0] + (*b).hi[0]) * 0.5, (*b).lo[1] + 1.5, ((*b).lo[2] + (*b).hi[2]) * 0.5];
    (*b).vel[1] += 14.0;
    (*b).ang[0] += rng_f(wp) * 2.0 - 1.0;
    (*b).ang[2] += rng_f(wp) * 2.0 - 1.0;
    (*c).boom = true;
    blast(wp, at.as_ptr(), 5.5);
    after_damage(wp);
    (*c).boom = false;
}

#[no_mangle]
pub unsafe extern "C" fn car_update(wp: *mut World, dt: f32) {
    for i in 0..(*wp).ncar {
        let c = &mut (*wp).car[i as usize] as *mut Car;
        if (*c).state != CAR_LIVE {
            continue;
        }
        let b = body_of(wp, i);
        if b.is_null() {
            (*c).state = CAR_NONE;
            continue;
        }
        (*c).hit_wait -= dt;
        let fwd = [-(*b).rot[2], -(*b).rot[5], -(*b).rot[8]];
        (*c).speed = dot(&fwd, &(*b).vel);
        if (*b).wet > 0.42 {
            (*c).flooded = clampf((*c).flooded + dt * 0.3, 0.0, 1.0);
        }
        if (*c).hp < 0.0 {
            (*c).hp = 0.0;
        }
        if !(*c).dead && (*c).hp <= 0.0 {
            explode(wp, i);
            continue;
        }
        if (*c).hp < 45.0 && (*b).wet < 0.3 {
            (*c).smoke_wait -= dt;
            if (*c).smoke_wait <= 0.0 {
                (*c).smoke_wait = if (*c).dead { 0.35 } else { 0.05 + (*c).hp * 0.005 };
                let mut p = [0.0f32; 3];
                world_of(b, 3.5, 4.5, 2.0, &mut p);
                let fire = (*c).hp < 20.0 && !(*c).dead && rng_next(wp) % 2 != 0;
                puff(wp, p.as_ptr(), 1.5, 0.6, fire);
            }
        }
        // перевернулись с водителем — ставим обратно на колёса
        if (*c).driven && (*b).rot[4] < 0.35 && dot(&(*b).vel, &(*b).vel) < 25.0 {
            (*c).over += dt;
        } else {
            (*c).over = 0.0;
        }
        if (*c).over > 1.4 {
            let yaw = atan2f((*b).rot[2], (*b).rot[8]);
            (*b).q = yaw_quat(yaw);
            (*b).pos[1] += 3.5;
            (*b).vel = [0.0; 3];
            (*b).ang = [0.0; 3];
            (*c).over = 0.0;
            crate::phys::body_reshape(wp, (*c).body);
        }
    }
}

// ---------- движение на трассе ----------
#[no_mangle]
pub extern "C" fn hwy_lane_z(dir: i32, lane: i32) -> f32 {
    const Z: [[f32; 3]; 2] = [[41.5, 47.5, 53.5], [68.5, 74.5, 80.5]];
    (HWY_CZ * CH) as f32 + Z[(dir & 1) as usize][(lane % 3) as usize]
}

/// Полосы, по которым едут машины: шесть на трассе и по две на городских улицах вдоль x (кроме рядов старого городка).
#[derive(Clone, Copy)]
struct Lane { z: f32, dir: i32, hwy: bool }
fn lanes_near(gz: f32, out: &mut [Lane; 24]) -> usize {
    let mut n = 0usize;
    for d in 0..2 {
        for l in 0..3 {
            if n < 24 {
                out[n] = Lane { z: hwy_lane_z(d, l), dir: d, hwy: true };
                n += 1;
            }
        }
    }
    for gcz in CHUNK_Z0..CHUNK_Z1 {
        if gcz >= 0 && gcz <= 2 {
            continue; // улицы старого городка идут не по сетке кусков
        }
        let base = (gcz * CH) as f32;
        for d in 0..2 {
            if n < 24 && fabs(base + 6.5 + 10.0 * d as f32 - gz) < 260.0 {
                out[n] = Lane { z: base + 6.5 + 10.0 * d as f32, dir: d, hwy: false };
                n += 1;
            }
        }
    }
    n
}

#[no_mangle]
pub unsafe extern "C" fn traffic_count(w: *const World) -> i32 {
    let mut n = 0;
    for i in 0..(*w).ncar as usize {
        n += ((*w).car[i].ai && (*w).car[i].state == CAR_LIVE) as i32;
    }
    n
}

/// Лёгкий автопилот: держится в своей полосе и сбавляет скорость перед машиной впереди.
unsafe fn ai_drive(wp: *mut World, i: i32) {
    let c = &mut (*wp).car[i as usize] as *mut Car;
    let b = body_of(wp, i);
    if b.is_null() {
        return;
    }
    let sgn = if (*c).want_speed >= 0.0 { 1.0f32 } else { -1.0 };
    let want = if (*c).want_speed < 0.0 { -(*c).want_speed } else { (*c).want_speed };
    let lane_z = (*c).lane - (*wp).oz as f32;
    let up = [(*b).rot[1], (*b).rot[4], (*b).rot[7]];
    let fwd = [-(*b).rot[2], -(*b).rot[5], -(*b).rot[8]];
    let mut right = [0.0f32; 3];
    cross(&up, &fwd, &mut right);
    let to_right = (if sgn > 0.0 { -1.0 } else { 1.0 }) * ((*b).pos[2] - lane_z); // >0: машина правее оси полосы
    let fr = fwd[2] * (if sgn > 0.0 { -1.0 } else { 1.0 }); // >0: нос смотрит правее направления полосы
    (*c).steer = clampf(-(0.09 * to_right + 2.6 * fr), -1.0, 1.0);
    // впереди медленнее: тормозим
    let mut ahead = 1e9f32;
    let mut ahead_v = want;
    for k in 0..(*wp).ncar {
        if k == i || (*wp).car[k as usize].state != CAR_LIVE {
            continue;
        }
        let o = body_of(wp, k);
        if o.is_null() {
            continue;
        }
        let dx = ((*o).pos[0] - (*b).pos[0]) * sgn;
        let dz = (*o).pos[2] - (*b).pos[2];
        if dx < 3.0 || dx > 60.0 || fabs(dz) > 4.5 {
            continue;
        }
        if dx < ahead {
            ahead = dx;
            ahead_v = if (*o).vel[0] * sgn > 0.0 { (*o).vel[0] * sgn } else { 0.0 };
        }
    }
    let v = (*b).vel[0] * sgn;
    // на пути обломок, солдат или игрок: тормозим заранее, чтобы остановиться до него
    let reach = 12.0 + (if v > 0.0 { v } else { 0.0 }) * 1.3;
    let mut block = 1e9f32;
    let near = |x: f32, z: f32, y: f32| -> Option<f32> {
        let dx = (x - (*b).pos[0]) * sgn;
        if dx < 3.5 || dx > reach || fabs(z - (*b).pos[2]) > 4.6 || y > GROUND as f32 + 9.0 {
            return None;
        }
        Some(dx)
    };
    for k in 0..MAX_BODIES {
        let o = &(*wp).body[k];
        if !o.used || o.car != 0 || o.bot || (o as *const Body) == (b as *const Body) {
            continue;
        }
        let cx = (o.lo[0] + o.hi[0]) * 0.5;
        let hx = (o.hi[0] - o.lo[0]) * 0.5;
        let cz = (o.lo[2] + o.hi[2]) * 0.5;
        let hz = (o.hi[2] - o.lo[2]) * 0.5;
        if o.hi[1] < GROUND as f32 + 4.5 || o.lo[1] > GROUND as f32 + 8.0 {
            continue;
        }
        let dx = (cx - (*b).pos[0]) * sgn - hx;
        if dx < 1.0 || dx > reach || fabs(cz - (*b).pos[2]) > 4.6 + hz {
            continue;
        }
        if dx < block {
            block = dx;
        }
    }
    let f = FOCUS;
    if let Some(dx) = near(f[0], f[2], f[1]) {
        if dx < block {
            block = dx;
        }
    }
    let mut target = want;
    if block < reach {
        let safe = (block - 9.0) * 0.8;
        target = if safe > 0.0 && safe < target { safe } else if safe > 0.0 { target } else { 0.0 };
    }
    if ahead < 60.0 {
        let safe = ahead_v + (ahead - 14.0) * 0.9;
        if safe < target {
            target = if safe > 0.0 { safe } else { 0.0 };
        }
    }
    (*c).gas = clampf((target - v) * 0.35, -1.0, 1.0);
    (*c).handbrake = false;
}

const TRAFFIC_MAX: i32 = 12;
static mut FOCUS: [f32; 3] = [0.0; 3];
static mut WAIT: f32 = 0.0;

#[no_mangle]
pub unsafe extern "C" fn traffic_update(wp: *mut World, focus_p: *const f32, dt: f32) {
    if !(*wp).stream {
        return;
    }
    let focus = [*focus_p, *focus_p.add(1), *focus_p.add(2)];
    FOCUS = focus;
    let gz = (*wp).oz as f32 + focus[2];
    let xmin = (CHUNK_X0 * CH + 40) as f32;
    let xmax = (CHUNK_X1 * CH - 40) as f32;
    let mut count = 0;
    for i in 0..(*wp).ncar {
        let c = &mut (*wp).car[i as usize] as *mut Car;
        if !(*c).ai {
            continue;
        }
        let b = body_of(wp, i);
        if (*c).state != CAR_LIVE || b.is_null() || (*c).driven {
            (*c).ai = false;
            continue;
        }
        let dx = (*b).pos[0] - focus[0];
        let bx = (*wp).ox as f32 + (*b).pos[0];
        let flipped = (*b).rot[4] < 0.3;
        (*c).stuck = if flipped || (fabs((*c).speed) < 1.5 && (*c).want_speed != 0.0) { (*c).stuck + dt } else { 0.0 };
        let far = fabs((*c).lane - gz) > 260.0 || fabs(dx) > 320.0 || (*b).pos[0] < -20.0 || (*b).pos[0] > SX as f32 + 20.0 || bx < xmin - 30.0 || bx > xmax + 30.0;
        if (*c).dead || (*c).hp < 40.0 || (*c).stuck > 5.0 || far {
            if (*c).dead || (*c).hp < 40.0 || (*c).stuck > 5.0 {
                (*c).ai = false; // остаётся на дороге остовом
                continue;
            }
            (*b).asleep = false;
            (*c).ai = false;
            crate::phys::body_free(wp, (*c).body);
            (*c).state = CAR_NONE;
            continue;
        }
        ai_drive(wp, i);
        count += 1;
    }
    WAIT -= dt;
    if WAIT > 0.0 || count >= TRAFFIC_MAX {
        return;
    }
    WAIT = 0.9;
    let mut lanes = [Lane { z: 0.0, dir: 0, hwy: false }; 24];
    let nl0 = lanes_near(gz, &mut lanes);
    let mut nl = 0usize;
    for k in 0..nl0 {
        // только полосы рядом с игроком и внутри загруженного окна
        let lzk = lanes[k].z - (*wp).oz as f32;
        if fabs(lanes[k].z - gz) <= 200.0 && lzk > 14.0 && lzk < SZ as f32 - 14.0 {
            lanes[nl] = lanes[k];
            nl += 1;
        }
    }
    if nl == 0 {
        return;
    }
    let pick = (rng_next(wp) % nl as u32) as usize;
    let mut ln = lanes[pick];
    let mut sgn = if ln.dir != 0 { -1.0f32 } else { 1.0 };
    let mut x = focus[0] - sgn * (110.0 + (rng_next(wp) % 90) as f32);
    let ox = (*wp).ox as f32;
    if x < 24.0 || x > SX as f32 - 24.0 || ox + x < xmin || ox + x > xmax {
        x = focus[0] + sgn * (130.0 + (rng_next(wp) % 60) as f32);
        sgn = -sgn;
        ln = Lane { z: ln.z, dir: ln.dir ^ 1, hwy: ln.hwy };
        if !ln.hwy {
            ln.z = ln.z + if ln.dir != 0 { 10.0 } else { -10.0 }; // на городской улице другое направление — другая половина проезда
        } else {
            ln.z = hwy_lane_z(ln.dir, (pick % 3) as i32);
        }
    }
    if x < 24.0 || x > SX as f32 - 24.0 || ox + x < xmin || ox + x > xmax {
        return;
    }
    let lane_i = (pick % 3) as i32;
    let lz = ln.z - (*wp).oz as f32;
    let dir = ln.dir;
    let heading = if dir != 0 { 1 } else { 3 }; // нос вдоль направления: 1 — на -x, 3 — на +x
    let x0 = x as i32 - (CAR_D / 2) as i32;
    let z0 = lz as i32 - (CAR_W / 2) as i32;
    for zz in z0..z0 + CAR_W as i32 {
        for xx in x0 - 6..x0 + CAR_D as i32 + 6 {
            for y in GROUND..GROUND + CAR_H as i32 {
                if get_voxel(wp, xx, y, zz) != AIR {
                    return; // занято
                }
            }
        }
    }
    for k in 0..(*wp).ncar {
        // не вплотную к другой машине
        let o = &(*wp).car[k as usize];
        let mut c = [0.0f32; 3];
        if o.state != CAR_NONE && car_center(wp, k, c.as_mut_ptr()) && fabs(c[2] - lz) < 5.0 && fabs(c[0] - x) < 40.0 {
            return;
        }
    }
    const PAINTS: [u8; 5] = [RED, BLUE, GREEN, WHITE, YELLOW];
    const TYPES: [i32; 9] = [VT_SEDAN, VT_SPORT, VT_JEEP, VT_PICKUP, VT_VAN, VT_TAXI, VT_TRUCK, VT_BUS, VT_POLICE];
    let kind = TYPES[(rng_next(wp) % 9) as usize];
    let paint = if kind == VT_TAXI || kind == VT_POLICE { VTYPES.0[kind as usize].paint } else { PAINTS[(rng_next(wp) % 5) as usize] };
    let slot = car_register_type(wp, x0, z0, paint, heading, kind);
    if slot < 0 {
        return;
    }
    car_place(wp, slot);
    if !car_wake(wp, slot) {
        return;
    }
    let c = &mut (*wp).car[slot as usize] as *mut Car;
    let b = &mut (*wp).body[(*c).body as usize] as *mut Body;
    let mut cruise = if ln.hwy { 30.0 + 5.0 * lane_i as f32 + (rng_next(wp) % 8) as f32 } else { 17.0 + (rng_next(wp) % 7) as f32 };
    let top = VTYPES.0[kind as usize].top;
    cruise *= if top > 60.0 { 1.15 } else if top < 45.0 { 0.85 } else { 1.0 };
    (*c).ai = true;
    (*c).lane = ln.z;
    (*c).want_speed = cruise * sgn;
    (*c).stuck = 0.0;
    (*b).vel[0] = cruise * sgn;
    (*b).asleep = false;
}
