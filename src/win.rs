use std::os::windows::process::CommandExt;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const WM_FLUSH: u32 = WM_APP + 2;
pub const WM_RESUME: u32 = WM_APP + 3;
pub const WM_QUIT_APP: u32 = WM_APP + 4;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn from_wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())])
}

pub fn now() -> (i32, u8, u8) {
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    (crate::store::to_day(t.wYear as i32, t.wMonth as u32, t.wDay as u32), t.wHour as u8, t.wMinute as u8)
}

fn suffix() -> String {
    match std::env::var("APPTIME_DIR") {
        Ok(d) => format!("-{:x}", d.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32)),
        Err(_) => String::new(),
    }
}

pub fn tracker_class() -> Vec<u16> {
    wide(&format!("AppTimeTracker{}", suffix()))
}

pub fn take_lock(what: &str) -> bool {
    let name = wide(&format!("Local\\AppTime-{what}{}", suffix()));
    unsafe {
        let h = CreateMutexW(null(), 0, name.as_ptr());
        let first = GetLastError() != ERROR_ALREADY_EXISTS;
        if !first && !h.is_null() {
            CloseHandle(h);
        }
        first && !h.is_null()
    }
}

pub fn spawn_self(arg: &str) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg(arg).creation_flags(DETACHED_PROCESS).spawn();
    }
}

pub fn flush_tracker() {
    tell_tracker(WM_FLUSH);
}

pub fn resume_tracker() {
    tell_tracker(WM_RESUME);
}

pub fn quit_tracker() {
    tell_tracker(WM_QUIT_APP);
}

fn tell_tracker(msg: u32) {
    unsafe {
        let h = FindWindowW(tracker_class().as_ptr(), null());
        if !h.is_null() {
            let mut r = 0;
            SendMessageTimeoutW(h, msg, 0, 0, SMTO_ABORTIFHUNG, 500, &mut r);
        }
    }
}

pub fn focus_window(title: &str) {
    unsafe {
        let h = FindWindowW(wide("Window Class").as_ptr(), wide(title).as_ptr());
        if !h.is_null() {
            if IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            SetForegroundWindow(h);
        }
    }
}

pub fn window_pid(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, &mut pid) };
    pid
}

pub fn class_name(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, b.as_mut_ptr(), b.len() as i32) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

pub fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n);
        CloseHandle(h);
        (ok != 0).then(|| String::from_utf16_lossy(&b[..n as usize]))
    }
}

pub fn file_description(path: &str) -> Option<String> {
    unsafe {
        let p = wide(path);
        let size = GetFileVersionInfoSizeW(p.as_ptr(), null_mut());
        if size == 0 {
            return None;
        }
        let mut data = vec![0u32; size as usize / 4 + 1];
        if GetFileVersionInfoW(p.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let query = |q: &str| -> Option<(*const u16, usize)> {
            let (mut ptr, mut len) = (null_mut(), 0u32);
            let ok = VerQueryValueW(data.as_ptr().cast(), wide(q).as_ptr(), &mut ptr, &mut len);
            (ok != 0 && len > 0 && !ptr.is_null()).then_some((ptr as *const u16, len as usize))
        };
        let mut langs = vec!["040904b0".to_string(), "040904e4".to_string()];
        if let Some((p, bytes)) = query("\\VarFileInfo\\Translation") {
            if bytes >= 4 {
                langs.insert(0, format!("{:04x}{:04x}", *p, *p.add(1)));
            }
        }
        for l in langs {
            if let Some((p, n)) = query(&format!("\\StringFileInfo\\{l}\\FileDescription")) {
                let s = from_wide(std::slice::from_raw_parts(p, n));
                let s: String = s.chars().filter(|c| !c.is_control()).take(48).collect();
                if !s.trim().is_empty() {
                    return Some(s.trim().to_string());
                }
            }
        }
        None
    }
}

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

fn run_command() -> String {
    let exe = std::env::current_exe().unwrap_or_default();
    format!("\"{}\" --background", exe.display())
}

pub fn autostart_value() -> Option<String> {
    let mut b = [0u16; 2048];
    let mut n = std::mem::size_of_val(&b) as u32;
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("AppTime").as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr().cast(), &mut n)
    };
    (r == 0).then(|| from_wide(&b))
}

pub fn set_autostart(on: bool) {
    unsafe {
        if on {
            let v = wide(&run_command());
            RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("AppTime").as_ptr(), REG_SZ, v.as_ptr().cast(), v.len() as u32 * 2);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("AppTime").as_ptr());
        }
    }
}

pub fn repair_autostart() {
    if autostart_value().is_some_and(|v| v != run_command()) {
        set_autostart(true);
    }
}

pub fn gray_icon(path: &str, size: i32) -> Option<Vec<u8>> {
    unsafe {
        let mut p = [0u16; 260];
        let w = wide(path);
        if w.len() > p.len() {
            return None;
        }
        p[..w.len()].copy_from_slice(&w);
        let mut icon: HICON = null_mut();
        let got = PrivateExtractIconsW(p.as_ptr(), 0, size, size, &mut icon, null_mut(), 1, 0);
        if got == 0 || got == u32::MAX || icon.is_null() {
            return None;
        }
        let mut info: ICONINFO = std::mem::zeroed();
        let ok = GetIconInfo(icon, &mut info) != 0;
        let mut px = vec![0u8; (size * size * 4) as usize];
        let mut lines = 0;
        if ok {
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = size;
            bi.bmiHeader.biHeight = -size;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            let dc = GetDC(null_mut());
            if !info.hbmColor.is_null() {
                lines = GetDIBits(dc, info.hbmColor, 0, size as u32, px.as_mut_ptr().cast(), &mut bi, DIB_RGB_COLORS);
            }
            ReleaseDC(null_mut(), dc);
            DeleteObject(info.hbmColor);
            DeleteObject(info.hbmMask);
        }
        DestroyIcon(icon);
        if lines != size || px.chunks(4).all(|c| c[3] == 0) {
            return None;
        }
        for c in px.chunks_mut(4) {
            let l = (c[2] as u32 * 54 + c[1] as u32 * 183 + c[0] as u32 * 19) / 256;
            c[..3].fill(l.min(255) as u8);
        }
        Some(px)
    }
}

pub fn tracker_running() -> bool {
    !unsafe { FindWindowW(tracker_class().as_ptr(), null()) }.is_null()
}

pub fn round_corners(title: &str) -> bool {
    use windows_sys::Win32::Graphics::Dwm::*;
    unsafe {
        let h = FindWindowW(wide("Window Class").as_ptr(), wide(title).as_ptr());
        if h.is_null() {
            return false;
        }
        let round = DWMWCP_ROUND;
        DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &round as *const _ as *const _, 4);
        true
    }
}

#[repr(C)]
#[derive(Default)]
struct Pad {
    packet: u32,
    rest: [u32; 3],
}
#[link(name = "xinput1_4", kind = "raw-dylib")]
extern "system" {
    fn XInputGetState(user: u32, state: *mut Pad) -> u32;
}
#[link(name = "powrprof", kind = "raw-dylib")]
extern "system" {
    fn CallNtPowerInformation(level: i32, i: *const u8, il: u32, o: *mut u32, ol: u32) -> i32;
}

pub fn controller_state() -> u32 {
    (0..4).fold(0u32, |sum, i| {
        let mut p = Pad::default();
        if unsafe { XInputGetState(i, &mut p) } == 0 { sum.wrapping_mul(31).wrapping_add(p.packet + 1) } else { sum }
    })
}

pub fn screen_kept_on() -> bool {
    const SYSTEM_EXECUTION_STATE: i32 = 16;
    const ES_DISPLAY_REQUIRED: u32 = 2;
    let mut state = 0u32;
    unsafe { CallNtPowerInformation(SYSTEM_EXECUTION_STATE, null(), 0, &mut state, 4) == 0 && state & ES_DISPLAY_REQUIRED != 0 }
}
