//! Notification area lifetime belongs to the main window. Defer shell callbacks
//! to the application's message loop to avoid re-entering the engine.
use crate::{
    engine::{can_pause, Engine},
    model::{wide, Config},
    paint::Act,
};
use std::{
    mem::{size_of, zeroed},
    sync::OnceLock,
};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};
pub const CALLBACK: u32 = WM_APP + 10;
pub const DISPATCH: u32 = WM_APP + 11;
pub const READD: u32 = WM_APP + 12;
const ID: u32 = 6;
pub fn taskbar_created() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) })
}
#[derive(PartialEq, Debug)]
enum Event {
    Restore,
    Menu,
}
fn event(lp: isize) -> Option<Event> {
    let id = (lp as u32) >> 16;
    match lp as u32 & 0xffff {
        NIN_SELECT | 1025 if id == ID => Some(Event::Restore),
        WM_CONTEXTMENU if id == ID => Some(Event::Menu),
        WM_LBUTTONUP if id == 0 => Some(Event::Restore),
        WM_RBUTTONUP if id == 0 => Some(Event::Menu),
        _ => None,
    }
}
#[derive(Default)]
pub struct Tray {
    installed: bool,
    failures: u8,
    last: Option<(usize, &'static str, &'static str)>,
}
unsafe fn data(w: HWND) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = zeroed();
    d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = w;
    d.uID = ID;
    d
}
impl Tray {
    pub unsafe fn reset(&mut self, w: HWND) {
        if self.installed {
            Shell_NotifyIconW(NIM_DELETE, &data(w));
        }
        KillTimer(w, 4);
        *self = Self::default();
    }
    pub unsafe fn sync(&mut self, w: HWND, c: &Config, e: &Engine) {
        let rec = e.output.as_ref().map_or("", |o| {
            if o.stopping.is_some() {
                "Stopping"
            } else if o.paused.is_some() {
                "Pause"
            } else {
                "Recording"
            }
        });
        let live = e.stream.as_ref().map_or("", |o| o.state());
        let state = Some((c.language, rec, live));
        if self.last == state || self.failures >= 6 {
            return;
        }
        let mut tip = String::from("Nava Studio");
        for key in [rec, live] {
            if !key.is_empty() {
                tip.push_str(" · ");
                tip.push_str(c.l(key));
            }
        }
        let mut d = data(w);
        for (dst, src) in d.szTip.iter_mut().take(127).zip(tip.encode_utf16()) {
            *dst = src;
        }
        d.uFlags = NIF_TIP | NIF_SHOWTIP | NIF_MESSAGE | NIF_ICON;
        d.hIcon = SendMessageW(w, WM_GETICON, ICON_SMALL as usize, 0) as HICON;
        d.uCallbackMessage = CALLBACK;
        let added = !self.installed;
        if Shell_NotifyIconW(if added { NIM_ADD } else { NIM_MODIFY }, &d) == 0 {
            self.failures += 1;
            self.installed = false;
            self.last = None;
            Shell_NotifyIconW(NIM_DELETE, &d);
            if self.failures < 6 {
                SetTimer(w, 4, 1500, None);
            }
            return;
        }
        if added {
            d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            Shell_NotifyIconW(NIM_SETVERSION, &d);
        }
        KillTimer(w, 4);
        self.installed = true;
        self.failures = 0;
        self.last = state;
    }
}
unsafe fn restore(w: HWND) {
    ShowWindow(
        w,
        if IsIconic(w) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        },
    );
    SetForegroundWindow(w);
}
pub unsafe fn handle(w: HWND, c: &Config, e: &Engine, wp: usize, lp: isize) -> Option<Act> {
    match event(lp)? {
        Event::Restore => {
            restore(w);
            return None;
        }
        Event::Menu => {}
    }
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return None;
    }
    let item = |id, key| {
        AppendMenuW(menu, MF_STRING, id, wide(c.l(key)).as_ptr());
    };
    item(1, "Show Nava");
    if IsIconic(w) == 0 {
        item(2, "Minimize");
    }
    item(3, "Clips");
    if let Some(o) = &e.output {
        if o.stopping.is_none() {
            if can_pause(c.shared, e.stream.is_some()) {
                item(
                    4,
                    if o.paused.is_some() {
                        "Resume"
                    } else {
                        "Pause"
                    },
                );
            }
            item(5, "Stop recording");
        }
    }
    if e.stream.as_ref().is_some_and(|o| o.stopping.is_none()) {
        item(6, "End live");
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
    item(7, "Exit");
    let mut pos = POINT {
        x: wp as i16 as i32,
        y: (wp >> 16) as i16 as i32,
    };
    if lp as u32 >> 16 == 0 || (pos.x == -1 && pos.y == -1) {
        GetCursorPos(&mut pos);
    }
    SetForegroundWindow(w);
    let flags =
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY | if c.rtl() { TPM_LAYOUTRTL } else { 0 };
    let action = TrackPopupMenu(menu, flags, pos.x, pos.y, 0, w, std::ptr::null());
    DestroyMenu(menu);
    PostMessageW(w, WM_NULL, 0, 0);
    match action {
        1 => restore(w),
        2 => {
            ShowWindow(w, SW_MINIMIZE);
        }
        3 => return Some(Act::Folder),
        4 => return Some(Act::Pause),
        5 if e.output.is_some() => return Some(Act::Record),
        6 if e.stream.is_some() => return Some(Act::Live),
        7 => {
            restore(w);
            PostMessageW(w, WM_CLOSE, 0, 0);
        }
        _ => {}
    }
    None
}

#[test]
fn tray_recognizes_keyboard_and_legacy_callbacks() {
    assert_eq!(event(6 << 16 | 1025), Some(Event::Restore));
    assert_eq!(event(6 << 16 | 123), Some(Event::Menu));
    assert_eq!(event(0x205), Some(Event::Menu));
    assert_eq!(event(6 << 16 | 512), None);
    assert_eq!(event(7 << 16 | 1024), None);
}
