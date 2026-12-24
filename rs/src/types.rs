//! Зеркало структур core.h: раскладка в памяти обязана совпадать с C байт в байт
//! (это проверяет rs_layout() и тест в host_test).
#![allow(dead_code)]

pub const SX: usize = 512;
pub const SY: usize = 64;
pub const SZ: usize = 512;
pub const VOL: usize = SX * SZ * SY;
pub const LAYER: usize = SX * SZ;
pub const GROUND: i32 = 2;
pub const LINE: i32 = GROUND + 6;
pub const MAX_DEBRIS: usize = 700;
pub const MAX_SMOKE: usize = 110;
pub const MAX_BODIES: usize = 64;
pub const MAX_BURN: usize = 500;
pub const MAX_EVENTS: usize = 48;
pub const MAX_LAMPS: usize = 128;
pub const MAX_REGIONS: usize = 400;
pub const MAX_CARS: usize = 28;
pub const MAX_WET: usize = 260000;
pub const MAX_SOURCES: usize = 40;
pub const MAX_UAV: usize = 3;
pub const MAX_BOTS: usize = 12;
pub const WATER_FULL: i32 = 8;
pub const CH: i32 = 128;
pub const CHUNK_X0: i32 = -8;
pub const CHUNK_X1: i32 = 14;
pub const CHUNK_Z0: i32 = -6;
pub const CHUNK_Z1: i32 = 9;

// материалы (enum в core.h)
pub const AIR: u8 = 0;
pub const EARTH: u8 = 1;
pub const BRICK: u8 = 2;
pub const CONCRETE: u8 = 3;
pub const WOOD: u8 = 4;
pub const METAL: u8 = 5;
pub const GLASS: u8 = 6;
pub const ROOF: u8 = 7;
pub const CARPET: u8 = 15;
pub const PARQUET: u8 = 13;
pub const DARKWOOD: u8 = 22;
pub const LEAF: u8 = 29;
pub const TRUNK: u8 = 30;
pub const BOOKS: u8 = 31;
pub const GOODS: u8 = 32;
pub const WATER: u8 = 33;
pub const LAMP: u8 = 34;
pub const LAMPGLASS: u8 = 35;
pub const BURNING: u8 = 37;
pub const BARREL: u8 = 38;

pub const EV_BREAK: u8 = 0;
pub const EV_BLAST: u8 = 1;
pub const EV_IMPACT: u8 = 2;
pub const EV_IGNITE: u8 = 3;
pub const EV_SPLASH: u8 = 4;
pub const EV_SHOT: u8 = 5;
pub const EV_FOOT: u8 = 6;

pub const GRASS: u8 = 9;
pub const ASPHALT: u8 = 10;
pub const MARK: u8 = 11;
pub const SIDEWALK: u8 = 12;
pub const TILE: u8 = 14;
pub const SAND: u8 = 16;
pub const DIRT: u8 = 17;
pub const PLASTER: u8 = 18;
pub const PLASTER_Y: u8 = 19;
pub const PLASTER_B: u8 = 20;
pub const PLASTER_G: u8 = 21;
pub const ROOFRED: u8 = 36;
pub const WHITE: u8 = 23;
pub const BLACK: u8 = 24;
pub const RED: u8 = 25;
pub const BLUE: u8 = 26;
pub const GREEN: u8 = 27;
pub const YELLOW: u8 = 28;

pub const CAR_NONE: u8 = 0;
pub const CAR_PARKED: u8 = 1;
pub const CAR_LIVE: u8 = 2;

#[repr(C)] #[derive(Clone, Copy)]
pub struct Region { pub x0: i32, pub z0: i32, pub x1: i32, pub z1: i32, pub limit: f32 }
#[repr(C)] #[derive(Clone, Copy)]
pub struct Debris { pub pos: [f32; 3], pub vel: [f32; 3], pub life: f32, pub mat: u8 }
#[repr(C)] #[derive(Clone, Copy)]
pub struct Puff { pub pos: [f32; 3], pub vel: [f32; 3], pub radius: f32, pub life: f32, pub max: f32, pub fire: bool }
#[repr(C)] #[derive(Clone, Copy)]
pub struct Flash { pub pos: [f32; 3], pub life: f32 }
#[repr(C)] #[derive(Clone, Copy)]
pub struct Body {
    pub used: bool, pub asleep: bool,
    pub w: i32, pub h: i32, pub d: i32, pub count: i32,
    pub vox: *mut u8,
    pub com: [f32; 3],
    pub pos: [f32; 3], pub q: [f32; 4],
    pub vel: [f32; 3], pub ang: [f32; 3],
    pub mass: f32, pub inv_mass: f32, pub inv_local: [f32; 9], pub inv_world: [f32; 9], pub rot: [f32; 9],
    pub lo: [f32; 3], pub hi: [f32; 3],
    pub pts: *mut f32,
    pub npts: i32, pub contacts: i32,
    pub still: f32, pub age: f32, pub check: f32,
    pub version: u32,
    pub gen: i32,
    pub push: [f32; 3], pub turn: [f32; 3],
    pub car: i32,
    pub scooter: bool, pub drone: bool, pub bot: bool, pub uav: bool,
    pub wet: f32,
}
#[repr(C)] #[derive(Clone, Copy)]
pub struct Source { pub x: i32, pub y: i32, pub z: i32, pub left: i32, pub on: bool, pub spray: f32 }
#[repr(C)] #[derive(Clone, Copy)]
pub struct Car {
    pub state: u8, pub paint: u8, pub heading: u8, pub kind: u8,
    pub driven: bool, pub dead: bool, pub handbrake: bool, pub boom: bool, pub ai: bool,
    pub x: i32, pub z: i32, pub body: i32,
    pub hp: f32, pub gas: f32, pub steer: f32, pub angle: f32,
    pub flooded: f32, pub hit_wait: f32, pub smoke_wait: f32, pub over: f32, pub still: f32, pub speed: f32,
    pub grounded: f32, pub want_speed: f32, pub stuck: f32,
    pub lane: f32,
    pub wheels: u8,
}
#[repr(C)] #[derive(Clone, Copy)]
pub struct Drone {
    pub on: bool, pub armed: bool, pub controlled: bool, pub rth: bool, pub forced: bool, pub landed: bool, pub broke: bool,
    pub mode: u8, pub tilt: u8,
    pub body: i32, pub reason: i32,
    pub hp: f32, pub battery: f32, pub signal: f32,
    pub roll: f32, pub pitch: f32, pub yaw: f32, pub thr: f32,
    pub pilot: [f32; 3], pub home: [f32; 3],
    pub hold: [f32; 3],
    pub holding: bool, pub holding_y: bool,
    pub idle: f32, pub age: f32, pub thrust: f32, pub rth_alt: f32, pub still: f32, pub dust: f32, pub low_signal: f32, pub check: f32, pub heading: f32,
    pub unstick: f32, pub esc: [f32; 2],
    pub esc_n: i32, pub esc_i: i32,
    pub flip: f32, pub flip_dir: f32,
    pub rates: i32,
    pub jam: bool,
    pub failsafe: i32,
    pub phase: i32,
}
#[repr(C)] #[derive(Clone, Copy)]
pub struct Uav { pub on: bool, pub body: i32, pub pos: [f32; 3], pub dir: [f32; 3], pub target: [f32; 3], pub age: f32, pub hp: f32 }
#[repr(C)] #[derive(Clone, Copy)]
pub struct Bot {
    pub on: bool, pub body: i32, pub pos: [f32; 3], pub yaw: f32, pub hp: f32, pub fire_wait: f32, pub burst: f32, pub walk: f32,
    pub dir: [f32; 2], pub home: [f32; 3], pub seen: f32, pub target: i32,
    pub state: u8, pub crouched: bool,
    pub skill: f32, pub track: f32, pub reload: f32, pub rest: f32, pub scare: f32, pub phase: f32, pub speed: f32, pub recoil: f32,
    pub point: f32, pub lost: f32, pub go: [f32; 2], pub leash: f32, pub look: f32,
    pub ammo: i32, pub pose: u32,
}
#[repr(C)] #[derive(Clone, Copy)]
pub struct Burn { pub i: i32, pub time: f32, pub life: f32, pub was: u8 }
#[repr(C)] #[derive(Clone, Copy)]
pub struct Event { pub kind: u8, pub mat: u8, pub pos: [f32; 3], pub power: f32 }
#[repr(C)] #[derive(Clone, Copy)]
pub struct Pending { pub pos: [f32; 3], pub delay: f32 }

#[repr(C)]
pub struct World {
    pub v: [u8; VOL],
    pub body: [Body; MAX_BODIES],
    pub version: u32,
    pub burn: [Burn; MAX_BURN],
    pub nburn: i32,
    pub burn_tick: f32, pub settle_wait: f32,
    pub burnt: bool,
    pub event: [Event; MAX_EVENTS],
    pub nevent: i32,
    pub pending: [Pending; 16],
    pub npending: i32,
    pub debris: [Debris; MAX_DEBRIS],
    pub smoke: [Puff; MAX_SMOKE],
    pub flash: [Flash; 3],
    pub ndebris: i32, pub nsmoke: i32, pub nflash: i32, pub top: i32, pub initial_high: i32,
    pub rng: u32,
    pub dirty: bool,
    pub region: [Region; MAX_REGIONS],
    pub nregions: i32, pub lamp: [[i32; 3]; MAX_LAMPS], pub nlamps: i32,
    pub sun: [f32; 3],
    pub ground: u8,
    pub water: [u8; VOL],
    pub listed: [u8; VOL / 8],
    pub wet: [i32; MAX_WET], pub nwet: i32,
    pub water_wait: f32,
    pub water_tick: u32,
    pub source: [Source; MAX_SOURCES],
    pub nsource: i32,
    pub car: [Car; MAX_CARS],
    pub ncar: i32,
    pub drone: Drone,
    pub uav: [Uav; MAX_UAV],
    pub bot: [Bot; MAX_BOTS],
    pub uav_shot: i32, pub bots_lost: i32, pub bots_shots: i32,
    pub alarm: f32, pub threat: [f32; 3],
    pub fog_on: bool,
    pub fog: [f32; 4],
    pub stream: bool,
    pub ox: i32, pub oz: i32,
    pub uav_boom: i32,
}

#[inline(always)]
pub fn inside(x: i32, y: i32, z: i32) -> bool {
    x >= 0 && y >= 0 && z >= 0 && (x as usize) < SX && (y as usize) < SY && (z as usize) < SZ
}
#[inline(always)]
pub fn idx(x: i32, y: i32, z: i32) -> usize {
    (x as usize) + (z as usize) * SX + (y as usize) * LAYER
}
#[inline(always)]
pub fn clampf(v: f32, a: f32, b: f32) -> f32 {
    if v < a { a } else if v > b { b } else { v }
}
#[inline(always)]
pub fn coords(i: usize) -> (i32, i32, i32) {
    ((i % SX) as i32, (i / LAYER) as i32, (i / SX % SZ) as i32)
}

#[repr(C)] #[derive(Clone, Copy)]
pub struct Camera { pub pos: [f32; 3], pub yaw: f32, pub pitch: f32, pub roll: f32, pub full: bool, pub f: [f32; 3], pub r: [f32; 3], pub u: [f32; 3], pub fov: f32 }
#[repr(C)] #[derive(Clone, Copy)]
pub struct Hit { pub ok: bool, pub t: f32, pub cell: [i32; 3], pub axis: i32, pub mat: u8, pub body: bool, pub n: [f32; 3], pub local: [f32; 3] }

// ---------- игра (game_internal.h) ----------
pub const RINGS: usize = 8;
pub const LEVELS: usize = 4;
#[repr(C)] #[derive(Clone, Copy)]
pub struct Grenade { pub pos: [f32; 3], pub vel: [f32; 3], pub fuse: f32, pub rocket: bool, pub trail: f32, pub small: bool }
#[repr(C)] #[derive(Clone, Copy)]
pub struct Settings { pub sound: i32, pub music: i32, pub quality: i32, pub rays: i32, pub sense: i32, pub level: i32, pub best: [i32; LEVELS] }
#[repr(C)] #[derive(Clone, Copy)]
pub struct Held { pub id: i32, pub b: i32 }
#[repr(C)] #[derive(Clone, Copy)]
pub struct Pad { pub connected: bool, pub lx: f32, pub ly: f32, pub rx: f32, pub ry: f32, pub lt: f32, pub rt: f32, pub buttons: u32 }
#[repr(C)] #[derive(Clone, Copy)]
pub struct Touch { pub id: i32, pub phase: i32, pub x: f32, pub y: f32 }
#[repr(C)] #[derive(Clone, Copy)]
pub struct Btn { pub b: i32, pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
#[repr(C)]
pub struct Game {
    pub world: World,
    pub set: Settings,
    pub save_path: [u8; 256],
    pub screen: i32, pub back_to: i32,
    pub level: i32,
    pub cam: Camera,
    pub vy: f32, pub cooldown: f32, pub shake: f32, pub time: f32, pub clock: f32, pub screen_time: f32, pub orbit: f32,
    pub step_walk: f32, pub win_time: f32,
    pub on_ground: bool, pub won: bool, pub slow: bool,
    pub tool: i32, pub grenades: i32, pub dynamite: i32,
    pub placed: [[i32; 3]; 8], pub nplaced: i32,
    pub flying: [Grenade; 8],
    pub nflying: i32,
    pub move_id: i32, pub look_id: i32,
    pub moving: bool, pub looking: bool,
    pub move_start: [f32; 2], pub move_now: [f32; 2], pub look_at: [f32; 2],
    pub held: [Held; 16],
    pub pad: Pad,
    pub pad_used: bool,
    pub focus: i32,
    pub pad_nav: f32,
    pub nheld: i32, pub w: i32, pub h: i32,
    pub frame: *mut u8,
    pub hit_mark: f32, pub time_in: f32, pub percent_wait: f32,
    pub percent: i32,
    pub destroyed: i64,
    pub last_high: i32,
    pub rebase: bool,
    pub rockets: i32, pub salvos: i32, pub shaheds: i32,
    pub salvo_left: i32,
    pub salvo_wait: f32, pub salvo_aim: [f32; 3], pub salvo_from: [f32; 3], pub salvo_right: [f32; 3],
    pub recoil: f32, pub raise: f32,
    pub driving: i32, pub near_car: i32,
    pub cam_dist: f32, pub look_idle: f32, pub seen_yaw: f32, pub seen_pitch: f32,
    pub swimming: bool,
    pub hp: f32, pub hurt: f32, pub invuln: f32, pub calm: f32, pub dead_time: f32, pub safe: [f32; 3], pub safe_wait: f32, pub coyote: f32,
    pub walk_phase: f32, pub walk_amp: f32, pub tp_dist: f32,
    pub tps: bool, pub safe_ok: bool,
    pub veh_open: bool,
    pub boom_arm: f32,
    pub spawned: i32,
    pub piloting: bool,
    pub charges: i32,
    pub pilot_cam: Camera,
    pub look_start: [f32; 2], pub look_now: [f32; 2],
    pub msg: *const u8,
    pub msg_buf: [u8; 64],
    pub msg_time: f32, pub drop_wait: f32, pub sight: [f32; 3],
    pub sight_ok: bool,
    pub fov_now: f32, pub noise_now: f32, pub burst: f32, pub last_hp: f32, pub flight_time: f32, pub top_speed: f32,
    pub shot_down: i32, pub soldiers_lost: i32,
    pub uav_view: bool,
    pub uav_view_hold: f32, pub uav_range: f32, pub uav_alt: f32,
    pub uav_cam: Camera,
    pub uav_eta: f32, pub uav_dist: f32,
    pub uav_alert: f32,
    pub race_on: bool, pub race_done: bool,
    pub race_next: i32,
    pub race_time: f32, pub race_best: f32, pub race_flash: f32, pub race_side: f32, pub race_start: f32,
    pub ring: [[f32; 3]; RINGS], pub ring_n: [[f32; 3]; RINGS],
}

#[repr(C)] #[derive(Clone, Copy)]
pub struct View {
    pub world: *const World, pub cam: Camera, pub rays: bool, pub ngrenades: i32, pub grenade: [[f32; 3]; 8], pub quality: i32, pub blur: bool,
    pub rocket: [bool; 8], pub under: bool, pub analog: f32, pub noise: f32,
    pub figure: bool, pub fig_pos: [f32; 3], pub fig_side: [f32; 3], pub fig_ahead: [f32; 3], pub fig_swing: f32,
}
