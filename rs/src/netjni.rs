//! Сеть на Android без SDK: зовём Java (HttpURLConnection) через JNI по номерам функций (бывший net_android.c).
#![allow(non_snake_case, static_mut_refs, clippy::missing_safety_doc)]
use core::ffi::c_void;
use core::mem::transmute_copy;
use core::ptr::null_mut;

// номера функций в таблицах JNIEnv и JavaVM (заголовков Android здесь нет)
const JI_FIND_CLASS: usize = 6;
const JI_EXCEPTION_CLEAR: usize = 17;
const JI_NEW_OBJECT: usize = 28;
const JI_GET_OBJECT_CLASS: usize = 31;
const JI_GET_METHOD_ID: usize = 33;
const JI_CALL_OBJECT_METHOD: usize = 34;
const JI_CALL_INT_METHOD: usize = 49;
const JI_CALL_VOID_METHOD: usize = 61;
const JI_GET_STATIC_METHOD_ID: usize = 113;
const JI_CALL_STATIC_OBJECT_METHOD: usize = 114;
const JI_NEW_STRING_UTF: usize = 167;
const JI_NEW_BYTE_ARRAY: usize = 176;
const JI_GET_BYTE_ARRAY_REGION: usize = 200;
const JI_EXCEPTION_CHECK: usize = 228;
const JV_ATTACH_CURRENT_THREAD: usize = 4;
const JV_DETACH_CURRENT_THREAD: usize = 5;
const JV_GET_ENV: usize = 6;

type P = *mut c_void;
type FnFind = unsafe extern "C" fn(P, *const u8) -> P;
type FnMethod = unsafe extern "C" fn(P, P, *const u8, *const u8) -> P;
type FnStr = unsafe extern "C" fn(P, *const u8) -> P;
type FnObj = unsafe extern "C" fn(P, P, P, ...) -> P;
type FnInt = unsafe extern "C" fn(P, P, P, ...) -> i32;
type FnVoid = unsafe extern "C" fn(P, P, P, ...);
type FnClassOf = unsafe extern "C" fn(P, P) -> P;
type FnCheck = unsafe extern "C" fn(P) -> u8;
type FnClear = unsafe extern "C" fn(P);
type FnBytes = unsafe extern "C" fn(P, i32) -> P;
type FnRegion = unsafe extern "C" fn(P, P, i32, i32, *mut u8);
type FnAttach = unsafe extern "C" fn(P, *mut P, P) -> i32;
type FnDetach = unsafe extern "C" fn(P) -> i32;
type FnGetEnv = unsafe extern "C" fn(P, *mut P, i32) -> i32;

macro_rules! cs { ($s:expr) => { concat!($s, "\0").as_ptr() }; }

static mut THE_VM: P = null_mut();
static mut THE_ACTIVITY: P = null_mut();

#[no_mangle]
pub unsafe extern "C" fn net_set_activity(vm: P, activity: P) {
    THE_VM = vm;
    THE_ACTIVITY = activity;
}

/// i-я функция таблицы, на которую указывает первый указатель объекта
unsafe fn f<T>(obj: P, i: usize) -> T {
    let table = *(obj as *const *const P);
    transmute_copy(&*table.add(i))
}

/// привязываем текущий поток к Java; возвращает среду или null
unsafe fn enter(attached: &mut bool) -> P {
    let mut env: P = null_mut();
    *attached = false;
    if THE_VM.is_null() {
        return null_mut();
    }
    let r = f::<FnGetEnv>(THE_VM, JV_GET_ENV)(THE_VM, &mut env, 0x10006);
    if r == 0 {
        return env;
    }
    if r != -2 {
        return null_mut();
    }
    if f::<FnAttach>(THE_VM, JV_ATTACH_CURRENT_THREAD)(THE_VM, &mut env, null_mut()) != 0 {
        return null_mut();
    }
    *attached = true;
    env
}
unsafe fn leave(attached: bool) {
    if attached {
        f::<FnDetach>(THE_VM, JV_DETACH_CURRENT_THREAD)(THE_VM);
    }
}
unsafe fn failed(env: P) -> bool {
    if f::<FnCheck>(env, JI_EXCEPTION_CHECK)(env) != 0 {
        f::<FnClear>(env, JI_EXCEPTION_CLEAR)(env);
        return true;
    }
    false
}
unsafe fn jstr(env: P, s: *const u8) -> P {
    f::<FnStr>(env, JI_NEW_STRING_UTF)(env, s)
}
unsafe fn class(env: P, name: *const u8) -> P {
    f::<FnFind>(env, JI_FIND_CLASS)(env, name)
}
unsafe fn method(env: P, c: P, name: *const u8, sig: *const u8) -> P {
    f::<FnMethod>(env, JI_GET_METHOD_ID)(env, c, name, sig)
}

#[no_mangle]
pub unsafe extern "C" fn net_get(url: *const u8, out: *mut u8, cap: i32) -> bool {
    if cap < 2 {
        return false;
    }
    *out = 0;
    let mut attached = false;
    let env = enter(&mut attached);
    if env.is_null() {
        return false;
    }
    let mut ok = false;
    let mut len: i32 = 0;
    'work: loop {
        let cu = class(env, cs!("java/net/URL"));
        if cu.is_null() || failed(env) { break 'work; }
        let init = method(env, cu, cs!("<init>"), cs!("(Ljava/lang/String;)V"));
        if init.is_null() || failed(env) { break 'work; }
        let js = jstr(env, url);
        let u = f::<FnObj>(env, JI_NEW_OBJECT)(env, cu, init, js);
        if u.is_null() || failed(env) { break 'work; }
        let open = method(env, cu, cs!("openConnection"), cs!("()Ljava/net/URLConnection;"));
        if open.is_null() || failed(env) { break 'work; }
        let conn = f::<FnObj>(env, JI_CALL_OBJECT_METHOD)(env, u, open);
        if conn.is_null() || failed(env) { break 'work; }
        let cc = class(env, cs!("java/net/URLConnection"));
        if cc.is_null() || failed(env) { break 'work; }
        let set_conn = method(env, cc, cs!("setConnectTimeout"), cs!("(I)V"));
        let set_read = method(env, cc, cs!("setReadTimeout"), cs!("(I)V"));
        let set_prop = method(env, cc, cs!("setRequestProperty"), cs!("(Ljava/lang/String;Ljava/lang/String;)V"));
        let get_in = method(env, cc, cs!("getInputStream"), cs!("()Ljava/io/InputStream;"));
        if set_conn.is_null() || set_read.is_null() || set_prop.is_null() || get_in.is_null() || failed(env) { break 'work; }
        f::<FnVoid>(env, JI_CALL_VOID_METHOD)(env, conn, set_conn, 8000i32);
        f::<FnVoid>(env, JI_CALL_VOID_METHOD)(env, conn, set_read, 8000i32);
        f::<FnVoid>(env, JI_CALL_VOID_METHOD)(env, conn, set_prop, jstr(env, cs!("User-Agent")), jstr(env, cs!("pod-snos")));
        f::<FnVoid>(env, JI_CALL_VOID_METHOD)(env, conn, set_prop, jstr(env, cs!("Accept")), jstr(env, cs!("application/vnd.github+json")));
        if failed(env) { break 'work; }
        let input = f::<FnObj>(env, JI_CALL_OBJECT_METHOD)(env, conn, get_in); // для кода не 200 бросает IOException
        if input.is_null() || failed(env) { break 'work; }
        let ci = class(env, cs!("java/io/InputStream"));
        if ci.is_null() || failed(env) { break 'work; }
        let read = method(env, ci, cs!("read"), cs!("([B)I"));
        let close = method(env, ci, cs!("close"), cs!("()V"));
        let arr = f::<FnBytes>(env, JI_NEW_BYTE_ARRAY)(env, 4096);
        if read.is_null() || close.is_null() || arr.is_null() || failed(env) { break 'work; }
        let mut chunk = [0u8; 4096];
        let mut good = true;
        loop {
            let mut n = f::<FnInt>(env, JI_CALL_INT_METHOD)(env, input, read, arr);
            if failed(env) {
                good = false;
                break;
            }
            if n < 0 {
                break;
            }
            if n > 4096 {
                n = 4096;
            }
            f::<FnRegion>(env, JI_GET_BYTE_ARRAY_REGION)(env, arr, 0, n, chunk.as_mut_ptr());
            let mut i = 0;
            while i < n && len < cap - 1 {
                *out.add(len as usize) = chunk[i as usize];
                len += 1;
                i += 1;
            }
            if len >= cap - 1 {
                break;
            }
        }
        f::<FnVoid>(env, JI_CALL_VOID_METHOD)(env, input, close);
        failed(env);
        ok = good && len > 0;
        break 'work;
    }
    *out.add(len as usize) = 0;
    leave(attached);
    ok
}

#[no_mangle]
pub unsafe extern "C" fn net_open(url: *const u8) {
    let mut attached = false;
    let env = enter(&mut attached);
    if env.is_null() || THE_ACTIVITY.is_null() {
        leave(attached);
        return;
    }
    'work: loop {
        let curi = class(env, cs!("android/net/Uri"));
        if curi.is_null() || failed(env) { break 'work; }
        let parse = f::<FnMethod>(env, JI_GET_STATIC_METHOD_ID)(env, curi, cs!("parse"), cs!("(Ljava/lang/String;)Landroid/net/Uri;"));
        if parse.is_null() || failed(env) { break 'work; }
        let uri = f::<FnObj>(env, JI_CALL_STATIC_OBJECT_METHOD)(env, curi, parse, jstr(env, url));
        if uri.is_null() || failed(env) { break 'work; }
        let ci = class(env, cs!("android/content/Intent"));
        if ci.is_null() || failed(env) { break 'work; }
        let init = method(env, ci, cs!("<init>"), cs!("(Ljava/lang/String;Landroid/net/Uri;)V"));
        let flags = method(env, ci, cs!("addFlags"), cs!("(I)Landroid/content/Intent;"));
        if init.is_null() || flags.is_null() || failed(env) { break 'work; }
        let intent = f::<FnObj>(env, JI_NEW_OBJECT)(env, ci, init, jstr(env, cs!("android.intent.action.VIEW")), uri);
        if intent.is_null() || failed(env) { break 'work; }
        f::<FnObj>(env, JI_CALL_OBJECT_METHOD)(env, intent, flags, 0x10000000i32); // NEW_TASK
        let ca = f::<FnClassOf>(env, JI_GET_OBJECT_CLASS)(env, THE_ACTIVITY);
        let start = if !ca.is_null() { method(env, ca, cs!("startActivity"), cs!("(Landroid/content/Intent;)V")) } else { null_mut() };
        if start.is_null() || failed(env) { break 'work; }
        f::<FnVoid>(env, JI_CALL_VOID_METHOD)(env, THE_ACTIVITY, start, intent);
        failed(env);
        break 'work;
    }
    leave(attached);
}
