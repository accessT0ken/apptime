use crate::count::{is_here, Counter, Look, AWAY_AFTER, TICK};
use crate::store::{self, Day, Names, PC};
use crate::win::*;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const SAVE_TICK: u64 = 60_000;
const WM_TRAY: u32 = WM_APP + 1;

const IGNORE: &[&str] = &[
    "lockapp.exe", "logonui.exe", "searchhost.exe", "searchapp.exe", "startmenuexperiencehost.exe",
    "shellexperiencehost.exe", "shellhost.exe", "textinputhost.exe", "applicationframehost.exe",
    "consent.exe", "dwm.exe", "csrss.exe", "screenclippinghost.exe", "apptime.exe",
];

struct Tracker {
    root: PathBuf,
    day: i32,
    data: Day,
    names: Names,
    counter: Counter,
    paused: bool,
    pad: u32,
    pad_time: u64,
    last_save: u64,
    icon: NOTIFYICONDATAW,
    taskbar_created: u32,
}

static mut TRACKER: *mut Tracker = null_mut();

#[allow(static_mut_refs)]
fn tracker() -> Option<&'static mut Tracker> {
    unsafe { TRACKER.as_mut() }
}

unsafe extern "system" fn find_other_pid(h: HWND, l: LPARAM) -> BOOL {
    let (host, found) = &mut *(l as *mut (u32, u32));
    let pid = window_pid(h);
    if pid != 0 && pid != *host {
        *found = pid;
        return 0;
    }
    1
}

fn window_app(h: HWND) -> Option<String> {
    let mut pid = window_pid(h);
    if class_name(h) == "ApplicationFrameWindow" {
        let mut p = (pid, 0u32);
        unsafe { EnumChildWindows(h, Some(find_other_pid), &mut p as *mut _ as LPARAM) };
        if p.1 == 0 {
            return None;
        }
        pid = p.1;
    }
    process_path(pid)
}

fn is_desktop(h: HWND) -> bool {
    matches!(class_name(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

unsafe extern "system" fn collect_windows(h: HWND, l: LPARAM) -> BOOL {
    let list = &mut *(l as *mut Vec<HWND>);
    if IsWindowVisible(h) == 0 || GetWindowTextLengthW(h) == 0 {
        return 1;
    }
    let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
    let owned = !GetWindow(h, GW_OWNER).is_null();
    if ex & WS_EX_TOOLWINDOW != 0 || (owned && ex & WS_EX_APPWINDOW == 0) {
        return 1;
    }
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut cloaked as *mut u32 as *mut _, 4);
    if cloaked & DWM_CLOAKED_SHELL == 0 && cloaked & DWM_CLOAKED_APP == 0 && !is_desktop(h) {
        list.push(h);
    }
    1
}

fn full_screen() -> bool {
    let mut s = 0;
    unsafe { SHQueryUserNotificationState(&mut s) == 0 && (s == QUNS_BUSY || s == QUNS_RUNNING_D3D_FULL_SCREEN) }
}

fn nice_name(key: &str, path: &str) -> String {
    match key {
        "cs2.exe" => return "Counter-Strike 2".into(),
        "steamwebhelper.exe" => return "Steam".into(),
        "explorer.exe" => return "File Explorer".into(),
        _ => {}
    }
    file_description(path).unwrap_or_else(|| {
        let stem = key.strip_suffix(".exe").unwrap_or(key);
        let mut c = stem.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    })
}

impl Tracker {
    fn key_for(&mut self, path: &str) -> Option<String> {
        let key = path.rsplit('\\').next()?.to_lowercase().replace('\t', " ");
        if key.is_empty() || key == PC || IGNORE.contains(&key.as_str()) {
            return None;
        }
        if self.names.get(&key).map_or(true, |(_, p)| p != path) {
            self.names.insert(key.clone(), (nice_name(&key, path), path.to_string()));
            let _ = store::save_names(&self.root, &self.names);
        }
        Some(key)
    }

    fn someone_is_here(&mut self, t: u64) -> bool {
        let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        unsafe { GetLastInputInfo(&mut li) };
        let idle = (t as u32).wrapping_sub(li.dwTime) as u64;
        if idle < AWAY_AFTER {
            return true;
        }
        let pad = controller_state();
        if pad != self.pad {
            self.pad = pad;
            self.pad_time = t;
        }
        is_here(idle.min(t - self.pad_time), full_screen() || screen_kept_on())
    }

    fn tick(&mut self) {
        let t = unsafe { GetTickCount64() };
        let (day, hour, _) = now();
        if day != self.day {
            self.save();
            self.day = day;
            self.data = store::load_day(&self.root, day);
        }
        let (mut here, mut front, mut open) = (false, None, BTreeSet::new());
        if !self.paused {
            here = self.someone_is_here(t);
            let h = unsafe { GetForegroundWindow() };
            if here && !h.is_null() && !is_desktop(h) {
                front = window_app(h).and_then(|p| self.key_for(&p));
            }
            if self.counter.open_due(t) {
                let mut list: Vec<HWND> = Vec::new();
                unsafe { EnumWindows(Some(collect_windows), &mut list as *mut _ as LPARAM) };
                let paths: BTreeSet<String> = list.into_iter().filter_map(window_app).collect();
                open = paths.iter().filter_map(|p| self.key_for(p)).collect();
            }
        }
        let open: Vec<String> = open.into_iter().collect();
        self.counter.count(&mut self.data, &Look { time: t, hour, paused: self.paused, here, front: front.as_deref(), open: &open });
        if t - self.last_save >= SAVE_TICK {
            self.save();
        }
    }

    fn set_paused(&mut self, on: bool) {
        self.tick();
        self.paused = on;
        let file = self.root.join("paused");
        let _ = if on { store::write_safe(&file, "") } else { std::fs::remove_file(file) };
        self.save();
    }

    fn save(&mut self) {
        self.last_save = unsafe { GetTickCount64() };
        let _ = store::save_day(&self.root, self.day, &self.data);
        let ms: u64 = self.data.iter().filter(|((k, _), _)| k == PC).map(|(_, u)| u.active).sum();
        let paused = if self.paused { " (paused)" } else { "" };
        let tip = wide(&format!("AppTime: {} today{paused}", crate::fmt::fmt_time(ms)));
        self.icon.szTip.fill(0);
        let n = tip.len().min(127);
        self.icon.szTip[..n].copy_from_slice(&tip[..n]);
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.icon) };
    }

    fn menu(&mut self, h: HWND) {
        unsafe {
            let m = CreatePopupMenu();
            let auto = autostart_value().is_some();
            AppendMenuW(m, MF_STRING, 1, wide("Open AppTime").as_ptr());
            AppendMenuW(m, MF_STRING | if self.paused { MF_CHECKED } else { 0 }, 4, wide("Pause").as_ptr());
            AppendMenuW(m, MF_STRING | if auto { MF_CHECKED } else { 0 }, 2, wide("Start with Windows").as_ptr());
            AppendMenuW(m, MF_SEPARATOR, 0, null());
            AppendMenuW(m, MF_STRING, 3, wide("Quit").as_ptr());
            SetMenuDefaultItem(m, 1, 0);
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            // needed for the menu to close when clicking outside
            SetForegroundWindow(h);
            let pick = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, null());
            DestroyMenu(m);
            match pick {
                1 => spawn_self("--window"),
                2 => set_autostart(!auto),
                4 => self.set_paused(!self.paused),
                3 => {
                    DestroyWindow(h);
                }
                _ => {}
            }
        }
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(t) = tracker() else { return DefWindowProcW(h, msg, w, l) };
    match msg {
        WM_TIMER => t.tick(),
        WM_FLUSH => {
            t.tick();
            t.save();
        }
        WM_QUIT_APP => {
            DestroyWindow(h);
        }
        WM_RESUME => t.set_paused(false),
        WM_TRAY => match l as u32 {
            WM_LBUTTONUP => spawn_self("--window"),
            WM_RBUTTONUP => t.menu(h),
            _ => {}
        },
        WM_ENDSESSION if w != 0 => t.save(),
        WM_DESTROY => {
            t.save();
            Shell_NotifyIconW(NIM_DELETE, &t.icon);
            PostQuitMessage(0);
        }
        m if m == t.taskbar_created && m != 0 => {
            Shell_NotifyIconW(NIM_ADD, &t.icon);
        }
        _ => return DefWindowProcW(h, msg, w, l),
    }
    0
}

pub fn run() {
    if !take_lock("tracker") {
        return;
    }
    repair_autostart();
    unsafe {
        let inst = GetModuleHandleW(null());
        let class = tracker_class();
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        let h = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), inst, null());
        if h.is_null() {
            return;
        }
        let mut icon: NOTIFYICONDATAW = std::mem::zeroed();
        icon.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        icon.hWnd = h;
        icon.uID = 1;
        icon.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        icon.uCallbackMessage = WM_TRAY;
        icon.hIcon = LoadImageW(inst, 1 as _, IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), 0);

        let root = store::dir();
        let (day, ..) = now();
        let t = GetTickCount64();
        TRACKER = Box::into_raw(Box::new(Tracker {
            data: store::load_day(&root, day),
            paused: root.join("paused").exists(),
            names: store::load_names(&root),
            root,
            day,
            counter: Counter::new(t),
            pad: 0,
            pad_time: 0,
            last_save: t,
            icon,
            taskbar_created: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
        }));
        Shell_NotifyIconW(NIM_ADD, &icon);
        if let Some(t) = tracker() {
            t.save();
        }
        SetTimer(h, 1, TICK as u32, None);
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
