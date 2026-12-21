//! Проверка обновлений: спрашиваем у GitHub последний релиз и сравниваем с нашей версией (бывший update.c).
use core::sync::atomic::{AtomicI32, Ordering::SeqCst};

// номер версии: меняется вместе с net.h, make_apk.py и ios/Info.plist (host_test сверяет его с net.h)
macro_rules! ver { () => { "0.23" }; }
const UPDATE_API: &[u8] = b"https://api.github.com/repos/Rodion2012/pod-snos/releases/latest\0";
const UPDATE_PAGE: &[u8] = b"https://github.com/Rodion2012/pod-snos/releases/latest\0";
const UPD_IDLE: i32 = 0;
const UPD_BUSY: i32 = 1;
const UPD_NEW: i32 = 2;
const UPD_CURRENT: i32 = 3;
const UPD_FAIL: i32 = 4;

extern "C" {
    fn net_get(url: *const u8, out: *mut u8, cap: i32) -> bool;
    fn net_open(url: *const u8);
    fn pthread_create(t: *mut usize, attr: *const u8, f: extern "C" fn(*mut u8) -> *mut u8, arg: *mut u8) -> i32;
    fn pthread_detach(t: usize) -> i32;
}

static STATE: AtomicI32 = AtomicI32::new(UPD_IDLE);
static RUNNING: AtomicI32 = AtomicI32::new(0);
static mut LATEST: [u8; 24] = [0; 24];

/// версия строкой для C: проверка, что обе стороны собраны с одним номером
#[no_mangle]
pub extern "C" fn rs_game_version() -> *const u8 {
    const V: &str = concat!(ver!(), "\0");
    V.as_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn update_version_newer(tag: *const u8, mine: *const u8) -> bool {
    let mut a = [0i32; 3];
    let mut b = [0i32; 3];
    let s = [tag, mine];
    for k in 0..2 {
        let v = if k == 0 { &mut a } else { &mut b };
        let mut p = s[k];
        while *p == b'v' || *p == b'V' || *p == b' ' {
            p = p.add(1);
        }
        for i in 0..3 {
            let mut n = 0i32;
            let mut digits = 0;
            while *p >= b'0' && *p <= b'9' {
                if n < 100000 {
                    n = n * 10 + (*p - b'0') as i32;
                }
                p = p.add(1);
                digits += 1;
            }
            v[i] = n;
            if *p == b'.' && digits != 0 {
                p = p.add(1);
            } else {
                break;
            }
        }
    }
    for i in 0..3 {
        if a[i] != b[i] {
            return a[i] > b[i];
        }
    }
    false
}

/// ищем "tag_name":"..." без полноценного разбора JSON: ответ GitHub мы знаем
#[no_mangle]
pub unsafe extern "C" fn update_parse(json: *const u8, tag: *mut u8) -> bool {
    let key = b"\"tag_name\"";
    let kl = 10;
    let mut p = json;
    while *p != 0 {
        let mut i = 0;
        while i < kl && *p.add(i) == key[i] {
            i += 1;
        }
        if i == kl {
            break;
        }
        p = p.add(1);
    }
    if *p == 0 {
        return false;
    }
    p = p.add(kl);
    while *p == b' ' || *p == b':' || *p == b'\t' || *p == b'\n' || *p == b'\r' {
        p = p.add(1);
    }
    if *p != b'"' {
        return false;
    }
    p = p.add(1);
    let mut n = 0usize;
    while *p != 0 && *p != b'"' && n < 23 {
        let c = *p;
        p = p.add(1);
        if !((c >= b'0' && c <= b'9') || c == b'.' || c == b'v' || c == b'V' || c == b'-' || (c >= b'a' && c <= b'z') || (c >= b'A' && c <= b'Z')) {
            return false;
        }
        *tag.add(n) = c;
        n += 1;
    }
    *tag.add(n) = 0;
    while n != 0 && (*tag == b'v' || *tag == b'V') {
        // "v0.17" -> "0.17"
        for i in 0..n {
            *tag.add(i) = *tag.add(i + 1);
        }
        n -= 1;
    }
    n > 0 && *tag >= b'0' && *tag <= b'9'
}

extern "C" fn worker(_arg: *mut u8) -> *mut u8 {
    unsafe {
        static mut BODY: [u8; 24576] = [0; 24576];
        let mut tag = [0u8; 24];
        let mut result = UPD_FAIL;
        let body = core::ptr::addr_of_mut!(BODY) as *mut u8;
        if net_get(UPDATE_API.as_ptr(), body, 24576) && update_parse(body, tag.as_mut_ptr()) {
            let mine = concat!(ver!(), "\0");
            result = if update_version_newer(tag.as_ptr(), mine.as_ptr()) { UPD_NEW } else { UPD_CURRENT };
            let latest = core::ptr::addr_of_mut!(LATEST) as *mut u8;
            for i in 0..24 {
                *latest.add(i) = tag[i];
            }
        }
        STATE.store(result, SeqCst);
        RUNNING.store(0, SeqCst);
        core::ptr::null_mut()
    }
}

#[no_mangle]
pub unsafe extern "C" fn update_check() {
    if RUNNING.compare_exchange(0, 1, SeqCst, SeqCst).is_err() {
        return;
    }
    STATE.store(UPD_BUSY, SeqCst);
    let mut t: usize = 0;
    if pthread_create(&mut t, core::ptr::null(), worker, core::ptr::null_mut()) != 0 {
        STATE.store(UPD_FAIL, SeqCst);
        RUNNING.store(0, SeqCst);
        return;
    }
    pthread_detach(t);
}
#[no_mangle]
pub unsafe extern "C" fn update_state(tag: *mut u8) -> i32 {
    let s = STATE.load(SeqCst);
    if !tag.is_null() {
        let latest = core::ptr::addr_of!(LATEST) as *const u8;
        for i in 0..24 {
            *tag.add(i) = if s == UPD_NEW || s == UPD_CURRENT { *latest.add(i) } else if i == 0 { 0 } else { *tag.add(i) };
        }
    }
    s
}
#[no_mangle]
pub unsafe extern "C" fn update_open() {
    net_open(UPDATE_PAGE.as_ptr());
}
