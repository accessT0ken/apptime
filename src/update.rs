use crate::fmt::{newer, parse_version};
use crate::win;
use ed25519_compact::{PublicKey, Signature};
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::mpsc::channel;
use std::time::Duration;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES: &str = "https://github.com/accessT0ken/apptime/releases";
const PUBLIC_KEY: &str = include_str!("update.pub");
const MAX_SIZE: usize = 60 << 20;

pub struct Update {
    pub version: String,
    signature: Vec<u8>,
}

#[link(name = "winhttp", kind = "raw-dylib")]
extern "system" {
    fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> *mut c_void;
    fn WinHttpSetTimeouts(h: *mut c_void, resolve: i32, connect: i32, send: i32, receive: i32) -> i32;
    fn WinHttpConnect(h: *mut c_void, host: *const u16, port: u16, reserved: u32) -> *mut c_void;
    fn WinHttpOpenRequest(h: *mut c_void, verb: *const u16, path: *const u16, version: *const u16, referrer: *const u16, accept: *const *const u16, flags: u32) -> *mut c_void;
    fn WinHttpSendRequest(h: *mut c_void, headers: *const u16, len: u32, body: *const c_void, body_len: u32, total: u32, ctx: usize) -> i32;
    fn WinHttpReceiveResponse(h: *mut c_void, reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(h: *mut c_void, info: u32, name: *const u16, buf: *mut c_void, len: *mut u32, index: *mut u32) -> i32;
    fn WinHttpReadData(h: *mut c_void, buf: *mut c_void, len: u32, read: *mut u32) -> i32;
    fn WinHttpCloseHandle(h: *mut c_void) -> i32;
}

struct Handle(*mut c_void);
impl Handle {
    fn new(h: *mut c_void) -> Option<Self> {
        (!h.is_null()).then_some(Handle(h))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn get(url: &str, max: usize, progress: impl Fn(f32)) -> Option<Vec<u8>> {
    const AUTOMATIC_PROXY: u32 = 4;
    const SECURE: u32 = 0x0080_0000;
    const STATUS: u32 = 19 | 0x2000_0000;
    const LENGTH: u32 = 5 | 0x2000_0000;

    let (scheme, rest) = url.split_once("://")?;
    let (host, path) = rest.split_once('/')?;
    let https = scheme == "https";
    let (host, port) = match host.split_once(':') {
        Some((h, p)) => (h, p.parse().ok()?),
        None => (host, if https { 443 } else { 80 }),
    };
    unsafe {
        let session = Handle::new(WinHttpOpen(win::wide("AppTime").as_ptr(), AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 10000);
        let conn = Handle::new(WinHttpConnect(session.0, win::wide(host).as_ptr(), port, 0))?;
        let path = win::wide(&format!("/{path}"));
        let flags = if https { SECURE } else { 0 };
        let req = Handle::new(WinHttpOpenRequest(conn.0, win::wide("GET").as_ptr(), path.as_ptr(), null(), null(), null(), flags))?;
        if WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(req.0, null_mut()) == 0 {
            return None;
        }
        let number = |info: u32| {
            let (mut v, mut n) = (0u32, 4u32);
            (WinHttpQueryHeaders(req.0, info, null(), &mut v as *mut u32 as _, &mut n, null_mut()) != 0).then_some(v)
        };
        if number(STATUS)? != 200 {
            return None;
        }
        let total = number(LENGTH).unwrap_or(0) as usize;
        let mut out = Vec::new();
        let mut buf = vec![0u8; 64 << 10];
        loop {
            let mut n = 0;
            if WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0 {
                return None;
            }
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n as usize]);
            if out.len() > max {
                return None;
            }
            progress(if total > 0 { out.len() as f32 / total as f32 } else { 0.0 });
        }
        (total == 0 || out.len() == total).then_some(out)
    }
}

fn releases() -> String {
    std::env::var("APPTIME_DIR").and(std::env::var("APPTIME_UPDATE_URL")).unwrap_or(RELEASES.into())
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()).collect()
}

pub fn check(wait: Duration) -> Option<Update> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(latest());
    });
    rx.recv_timeout(wait).ok().flatten()
}

fn latest() -> Option<Update> {
    let text = String::from_utf8(get(&format!("{}/latest/download/latest.txt", releases()), 1024, |_| ())?).ok()?;
    let mut lines = text.lines();
    let version = lines.next()?.trim().to_string();
    parse_version(&version)?;
    let signature = unhex(lines.next()?)?;
    newer(&version, VERSION).then_some(Update { version, signature })
}

/// Downloads the new version, checks the signature and swaps the .exe.
pub fn install(u: &Update, progress: impl Fn(f32)) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let data = get(&format!("{}/download/v{}/AppTime.exe", releases(), u.version), MAX_SIZE, progress)?;

    let mut msg = format!("AppTime {}\n", u.version).into_bytes();
    msg.extend_from_slice(&data);
    let key = PublicKey::from_slice(&unhex(PUBLIC_KEY)?).ok()?;
    key.verify(&msg, &Signature::from_slice(&u.signature).ok()?).ok()?;

    let (new, old) = (exe.with_extension("new"), exe.with_extension("old"));
    let _ = std::fs::remove_file(&old);
    std::fs::write(&new, &data).ok()?;
    std::fs::rename(&exe, &old).ok()?;
    if std::fs::rename(&new, &exe).is_err() {
        let _ = std::fs::rename(&old, &exe);
        return None;
    }
    Some(exe)
}

pub fn clean_up() {
    if let Ok(exe) = std::env::current_exe() {
        for _ in 0..20 {
            let old = exe.with_extension("old");
            if !old.exists() || std::fs::remove_file(&old).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
