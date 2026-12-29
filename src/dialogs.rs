use crate::{ffi::*, model::*, paint::*};
use std::{mem::zeroed, path::PathBuf, ptr};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
pub unsafe fn image_file(w: P) -> Option<PathBuf> {
    let mut info: OPENFILENAMEW = zeroed();
    let mut buf = [0u16; 4096];
    let filter = wide("Images\0*.png;*.jpg;*.jpeg;*.bmp;*.webp\0");
    info.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    info.hwndOwner = w;
    info.lpstrFile = buf.as_mut_ptr();
    info.nMaxFile = 4096;
    info.lpstrFilter = filter.as_ptr();
    info.Flags = OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_FILEMUSTEXIST;
    if GetOpenFileNameW(&mut info) == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(
        &buf[..buf.iter().position(|v| *v == 0)?],
    )))
}
#[test]
fn selection_stays_on_screen() {
    assert_eq!(advance(0, -1, 21), 20);
    assert_eq!(advance(20, 1, 21), 0);
    assert_eq!(advance(0, -1, 0), 0);
}
#[test]
fn recovery_explains_empty_list() {
    for l in 0..8 {
        for key in [
            "Retry",
            "Check camera",
            "Start a game",
            "Open a window",
            "Connect the device",
            "Back",
            "No source found",
        ] {
            assert!(!crate::i18n::tr(l, key).is_empty());
        }
    }
}

fn advance(at: usize, delta: i32, len: usize) -> usize {
    (at as i32 + delta).rem_euclid(len.max(1) as i32) as usize
}

use crate::{
    engine::options,
    i18n::{rtl, tr},
};
use std::{cell::Cell, time::Instant};
use windows_sys::Win32::Graphics::Dwm::*;
#[derive(Clone, Copy, Default)]
struct Style {
    protect: bool,
    lang: usize,
    theme: usize,
    motion: bool,
    scale: f32,
}
thread_local! {static STYLE:Cell<Style>=Cell::default();}
pub unsafe fn motion(c: &Config) -> bool {
    let mut enabled = 1i32;
    SystemParametersInfoW(
        SPI_GETCLIENTAREAANIMATION,
        0,
        (&mut enabled as *mut i32).cast(),
        0,
    );
    c.motion && enabled != 0
}
pub unsafe fn style(c: &Config, scale: f32) {
    STYLE.set(Style {
        lang: c.language,
        theme: c.theme,
        motion: motion(c),
        scale,
        protect: c.current().kind == Input::Display,
    });
}
pub enum Choice {
    Value((String, String)),
    Window,
    Cancel,
}
impl Choice {
    pub fn value(self) -> Option<(String, String)> {
        if let Self::Value(v) = self {
            Some(v)
        } else {
            None
        }
    }
}
pub unsafe fn choose(w: P, r: R, id: &str, key: &str, lang: usize) -> Choice {
    let (title, hint) = match id {
        "game_capture" => ("Game Capture", "Start a game"),
        "window_capture" => ("Window", "Open a window"),
        "dshow_input" => ("Camera", "Check camera"),
        "monitor_capture" => ("Display", "Connect the device"),
        _ => ("Device", "Connect the device"),
    };
    let t = |k: &str| tr(lang, k);
    loop {
        let list = options(id, key);
        if !list.is_empty() {
            let labels: Vec<_> = list.iter().map(|x| x.0.as_str()).collect();
            return match sheet(w, r, t(title), "", &labels, None, false, None) {
                Some((n, _)) => Choice::Value(list[n].clone()),
                _ => Choice::Cancel,
            };
        }
        let mut labels = vec![t("Retry")];
        if id == "game_capture" {
            labels.push(t("Window"))
        }
        labels.push(t("Back"));
        let msg = format!("{} · {}", t(title), t(hint));
        match sheet(w, r, t("No source found"), &msg, &labels, None, false, None) {
            Some((0, _)) => continue,
            Some((1, _)) if id == "game_capture" => return Choice::Window,
            _ => return Choice::Cancel,
        }
    }
}
pub unsafe fn menu(w: P, r: R, items: &[&str], a: Act, now: Option<usize>) -> Option<usize> {
    use Act::*;
    let key = match a {
        Countdown => "Start countdown",
        Directory => "Save folder",
        Method => "Capture method",
        Keyint => "Keyframe interval",
        Base => "Main video",
        More => "Scenes",
        Theme => "Theme",
        Lang => "Language",
        Profile => "Quality",
        Size => "Resolution",
        Fps => "Frame rate",
        Quality => "Quality",
        Encoder => "Encoder",
        Bitrate => "Audio bitrate",
        FileType => "File type",
        Device(_) => "Device",
        Filters(_) => "Filters",
        Camera => "Webcam",
        _ => "Choose",
    };
    let title = tr(STYLE.get().lang, key);
    sheet(w, r, title, "", items, None, a == Base, now).map(|s| s.0)
}
pub unsafe fn ask(w: P, text: &str) -> bool {
    let t = |k: &str| tr(STYLE.get().lang, k);
    matches!(
        sheet(
            w,
            R::default(),
            t("Confirm"),
            text,
            &[t("Confirm"), t("Cancel")],
            None,
            false,
            None
        ),
        Some((0, _))
    )
}
pub unsafe fn warn(w: P, text: &str) {
    let t = |k: &str| tr(STYLE.get().lang, k);
    sheet(
        w,
        R::default(),
        t("Attention"),
        text,
        &[t("OK")],
        None,
        false,
        None,
    );
}
pub unsafe fn prompt(
    w: P,
    lang: usize,
    title: &str,
    initial: &str,
    secret: bool,
    limit: usize,
) -> Option<String> {
    sheet(
        w,
        R::default(),
        title,
        "",
        &[tr(lang, "OK"), tr(lang, "Cancel")],
        Some((initial, limit, secret)),
        false,
        None,
    )
    .filter(|(i, _)| *i == 0)
    .map(|p| p.1)
}
const EXIT: u32 = WM_APP + 37;
unsafe extern "system" fn modal(w: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CLOSE => {
            PostMessageW(w, EXIT, 0, 0);
            0
        }
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            let dc = wp as HDC;
            let p = palette(STYLE.get().theme);
            SetTextColor(dc, color(p.ink));
            SetBkColor(dc, color(p.raised));
            SetDCBrushColor(dc, color(p.raised));
            GetStockObject(DC_BRUSH) as isize
        }
        _ => DefWindowProcW(w, msg, wp, lp),
    }
}
/// Geometry of a sheet in logical units.
#[derive(Clone, Copy)]
struct Form {
    width: i32,
    height: i32,
    start: i32,
    step: i32,
    count: usize,
    visible: usize,
    pair: bool,
}
const PAD: i32 = 20;
impl Form {
    /// `lead` is the height of a message or text field above the choices.
    fn new(width: i32, count: usize, lead: Option<i32>, sources: bool) -> Self {
        let visible = count.min(9);
        let pair = lead.is_some() && count <= 2;
        let start = 56 + lead.map_or(0, |h| h + 20);
        let step = if sources {
            60
        } else if lead.is_some() {
            50
        } else {
            44
        };
        let list = if pair { 44 } else { step * visible as i32 };
        Self {
            width,
            height: start
                + list
                + if lead.is_some() { PAD } else { 10 }
                + if visible < count { 48 } else { 0 },
            start,
            step,
            count,
            visible,
            pair,
        }
    }
    fn paged(&self) -> bool {
        self.visible < self.count
    }
    /// Choices of a list, or the two buttons of a question. The first button
    /// is the main action and sits on the trailing side.
    fn row(&self, i: usize) -> R {
        if self.pair {
            let bw = (self.width - 2 * PAD - 10) / 2;
            R(PAD + (1 - i as i32) * (bw + 10), self.start, bw, 44)
        } else {
            R(
                10,
                self.start + i as i32 * self.step,
                self.width - 20,
                self.step - 4,
            )
        }
    }
    fn close(&self) -> R {
        R(self.width - 48, 10, 36, 36)
    }
    fn nav(&self, i: usize) -> R {
        let bw = (self.width - 2 * PAD - 10) / 2;
        R(PAD + i as i32 * (bw + 10), self.height - 48, bw, 36)
    }
    /// Index of a choice, `count` to close, `count + 1` and `count + 2` to page.
    fn hit(&self, x: i32, y: i32, offset: usize) -> Option<usize> {
        if self.close().inside(x, y) {
            return Some(self.count);
        }
        if self.paged() {
            if let Some(i) = (0..2).find(|i| self.nav(*i).inside(x, y)) {
                return Some(self.count + 1 + i);
            }
        }
        (0..self.visible)
            .find(|j| self.row(*j).inside(x, y))
            .map(|j| offset + j)
    }
}
#[test]
fn sheet_controls_fit_and_never_overlap() {
    for (count, lead, sources) in [
        (1, Some(44), false),
        (2, Some(90), false),
        (3, Some(60), false),
        (6, None, true),
        (7, None, false),
        (31, None, false),
    ] {
        let f = Form::new(420, count, lead, sources);
        let mut all: Vec<R> = (0..f.visible).map(|i| f.row(i)).collect();
        all.push(f.close());
        if f.paged() {
            all.extend([f.nav(0), f.nav(1)]);
        }
        for (i, a) in all.iter().enumerate() {
            assert!(a.0 >= 0 && a.1 >= 0 && a.0 + a.2 <= f.width && a.1 + a.3 <= f.height);
            assert!(all[i + 1..].iter().all(|b| !a.meets(*b)), "{count} {a:?}");
        }
        let r = f.row(0);
        assert_eq!(f.hit(r.0 + 3, r.1 + 3, 4), Some(4));
        assert_eq!(f.hit(f.width - 30, 28, 0), Some(count));
        assert_eq!(f.hit(1, f.height - 1, 0), None);
    }
}
unsafe fn text_height(fonts: &mut Fonts, s: &str, width: i32, rtl: bool, scale: f32) -> i32 {
    let dc = CreateCompatibleDC(NIL);
    let size = ((14 + rtl as i32) as f32 * scale).round() as i32;
    let old = SelectObject(dc, fonts.get(size, false, false));
    let mut rc = R(0, 0, (width as f32 * scale) as i32, 0).rect();
    DrawTextW(
        dc,
        wide(s).as_ptr(),
        -1,
        &mut rc,
        DT_WORDBREAK | DT_NOPREFIX | DT_CALCRECT | DT_EDITCONTROL,
    );
    SelectObject(dc, old);
    DeleteDC(dc);
    (rc.bottom as f32 / scale).ceil() as i32 + 2
}

#[allow(clippy::too_many_arguments)]
unsafe fn sheet(
    parent: P,
    anchor: R,
    title: &str,
    body: &str,
    items: &[&str],
    input: Option<(&str, usize, bool)>,
    sources: bool,
    current: Option<usize>,
) -> Option<(usize, String)> {
    if items.is_empty() {
        return None;
    }
    let Style {
        lang,
        theme,
        motion,
        protect,
        scale,
    } = STYLE.get();
    let s = if scale > 0. {
        scale
    } else {
        windows_sys::Win32::UI::HiDpi::GetDpiForSystem() as f32 / 96.
    };
    let p = palette(theme);
    let rtl = rtl(lang);
    let inst = GetModuleHandleW(ptr::null());
    let class = wide("NavaSheet03");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(modal),
        hInstance: inst,
        hCursor: LoadCursorW(NIL, IDC_ARROW),
        lpszClassName: class.as_ptr(),
        style: CS_DROPSHADOW,
        ..zeroed()
    };
    RegisterClassW(&wc);
    // The parent client area in logical units, with its origin in pixels.
    let mut area: RECT = zeroed();
    let mut origin = POINT { x: 0, y: 0 };
    if parent.is_null() {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
        origin = POINT {
            x: area.left,
            y: area.top,
        };
    } else {
        GetClientRect(parent, &mut area);
        ClientToScreen(parent, &mut origin);
    }
    let logical = |v: i32| (v as f32 / s) as i32;
    let (aw, ah) = (
        logical(area.right - area.left),
        logical(area.bottom - area.top),
    );
    let edit_mode = input.is_some();
    let message = !body.is_empty();
    let action_mode = message || edit_mode;
    let width = if action_mode { 440 } else { 372 };
    let width = width.min(aw - 16).max(260);
    let mut fonts = Fonts::default();
    fonts.arabic = rtl;
    fonts.han = lang == 7;
    let lead = if edit_mode {
        Some(44)
    } else if message {
        Some(text_height(&mut fonts, body, width - 2 * PAD, rtl, s).min(260))
    } else {
        None
    };
    let f = Form::new(width, items.len(), lead, sources);
    let (count, visible, height) = (f.count, f.visible, f.height);
    let (x, y) = if anchor.2 == 0 {
        ((aw - width) / 2, (ah - height) / 2)
    } else {
        let mut x = if rtl {
            anchor.0 - width - 10
        } else {
            anchor.0 + anchor.2 + 10
        };
        if x < 12 || x + width > aw - 12 {
            x = if rtl {
                anchor.0 + anchor.2 - width
            } else {
                anchor.0
            }
        }
        (
            x.clamp(8, (aw - width - 8).max(8)),
            (anchor.1 - 10).clamp(12, (ah - height - 12).max(12)),
        )
    };
    let px = |v: i32| (v as f32 * s).round() as i32;
    let (pw, ph) = (px(width), px(height));
    let w = CreateWindowExW(
        WS_EX_TOOLWINDOW | if motion { WS_EX_LAYERED } else { 0 },
        class.as_ptr(),
        wide(title).as_ptr(),
        WS_POPUP | WS_CLIPCHILDREN,
        origin.x + px(x),
        origin.y + px(y),
        pw,
        ph,
        parent,
        NIL,
        inst,
        NIL,
    );
    if w.is_null() {
        return None;
    }
    if protect {
        SetWindowDisplayAffinity(w, 0x11);
    }
    // Windows 11 rounds the window itself. A region is the fallback for Windows 10.
    let corner = 2u32;
    if DwmSetWindowAttribute(w, 33, (&corner as *const u32).cast(), 4) >= 0 {
        let edge = color(blend(p.line, p.dim, 0.25));
        DwmSetWindowAttribute(w, 34, (&edge as *const u32).cast(), 4);
    } else {
        let region = CreateRoundRectRgn(0, 0, pw + 1, ph + 1, px(20), px(20));
        if SetWindowRgn(w, region, 0) == 0 {
            DeleteObject(region);
        }
    }
    let field = R(PAD, 56, width - 2 * PAD, 44);
    let edit = if let Some((initial, max, secret)) = input {
        if secret {
            SetWindowDisplayAffinity(w, 0x11);
        }
        let right = rtl && !secret && !initial.contains("://") && !initial.contains(":\\");
        let r = device(R(field.0 + 12, field.1 + 10, field.2 - 24, 25), s, pw, rtl);
        let ed = CreateWindowExW(
            if right {
                WS_EX_RIGHT | WS_EX_RTLREADING
            } else {
                0
            },
            wide("EDIT").as_ptr(),
            wide(initial).as_ptr(),
            WS_CHILD
                | WS_VISIBLE
                | WS_TABSTOP
                | ES_AUTOHSCROLL as u32
                | if secret { ES_PASSWORD as u32 } else { 0 },
            r.0,
            r.1,
            r.2,
            r.3,
            w,
            3 as _,
            inst,
            NIL,
        );
        SendMessageW(ed, WM_SETFONT, fonts.get(px(16), false, false) as usize, 1);
        SendMessageW(ed, 0xc5, max, 0);
        SendMessageW(ed, 0xb1, 0, -1);
        ed
    } else {
        NIL
    };
    let started = Instant::now();
    if motion {
        SetLayeredWindowAttributes(w, 0, 140, LWA_ALPHA);
        SetTimer(w, 11, 16, None);
    }
    ShowWindow(w, SW_SHOW);
    SetFocus(if edit_mode { edit } else { w });
    let mut at: usize = if message && count == 2 && title == tr(lang, "Confirm") {
        1
    } else {
        current.unwrap_or(0).min(count - 1)
    };
    let mut offset = (at + 1).saturating_sub(visible);
    let mut focus_edit = edit_mode;
    let mut hover = None;
    let mut pressed = None;
    let mut msg: MSG = zeroed();
    let mut accepted = None;
    while GetMessageW(&mut msg, NIL, 0, 0) > 0 {
        if msg.hwnd == parent && !parent.is_null() {
            if matches!(
                msg.message,
                WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_NCLBUTTONDOWN
            ) {
                break;
            }
            if msg.message == WM_APP + 1 {
                PostMessageW(parent, WM_APP + 1, 0, 0);
                break;
            }
        }
        let mut click = None;
        if msg.hwnd == w || msg.hwnd == edit {
            match msg.message {
                EXIT => break,
                WM_TIMER if msg.wParam == 11 => {
                    let t = (started.elapsed().as_secs_f32() / 0.14).min(1.0);
                    SetLayeredWindowAttributes(
                        w,
                        0,
                        (255. - 115. * (1. - t).powi(3)) as u8,
                        LWA_ALPHA,
                    );
                    if t >= 1. {
                        KillTimer(w, 11);
                    }
                    continue;
                }
                WM_KEYDOWN => {
                    let k = msg.wParam;
                    if ignore_repeat(k, msg.lParam, focus_edit) {
                        continue;
                    }
                    if k == 27 {
                        break;
                    }
                    let side = f.pair && !focus_edit && matches!(k, 37 | 39);
                    if k == 13 {
                        click = Some(if focus_edit { 0 } else { at })
                    } else if k == 9
                        || side
                        || (!focus_edit && matches!(k, 38 | 40 | 33 | 34 | 36 | 35))
                    {
                        let prev = matches!(k, 37 | 38) || (k == 9 && GetKeyState(16) < 0);
                        if edit_mode && k == 9 {
                            let pos = if focus_edit { 0 } else { at + 1 };
                            let n = advance(pos, if prev { -1 } else { 1 }, count + 1);
                            focus_edit = n == 0;
                            at = n.saturating_sub(1);
                            SetFocus(if focus_edit { edit } else { w });
                        } else {
                            at = match k {
                                36 => 0,
                                35 => count - 1,
                                33 => at.saturating_sub(visible),
                                34 => (at + visible).min(count - 1),
                                _ => advance(at, if prev { -1 } else { 1 }, count),
                            }
                        }
                        hover = None;
                        offset = offset.min(at).max((at + 1).saturating_sub(visible));
                        InvalidateRect(w, NIL.cast(), 0);
                        continue;
                    } else if k == 32 && !focus_edit {
                        click = Some(at)
                    }
                }
                WM_MOUSEWHEEL if f.paged() => {
                    offset = if (msg.wParam >> 16) as i16 > 0 {
                        offset.saturating_sub(1)
                    } else {
                        (offset + 1).min(count - visible)
                    };
                    at = at.clamp(offset, offset + visible - 1);
                    hover = None;
                    InvalidateRect(w, NIL.cast(), 0);
                    continue;
                }
                WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP if msg.hwnd == w => {
                    let mx = msg.lParam as i16 as i32;
                    let mx = if rtl { pw - 1 - mx } else { mx };
                    let my = (msg.lParam >> 16) as i16 as i32;
                    let h = f.hit(logical(mx), logical(my), offset);
                    if msg.message == WM_LBUTTONDOWN {
                        pressed = h;
                        SetCapture(w);
                    }
                    if msg.message == WM_LBUTTONUP {
                        ReleaseCapture();
                        if pressed.take() == h {
                            click = h
                        }
                    }
                    if h != hover || msg.message != WM_MOUSEMOVE {
                        hover = h;
                        InvalidateRect(w, NIL.cast(), 0);
                    }
                    SetCursor(LoadCursorW(
                        NIL,
                        if h.is_some() { IDC_HAND } else { IDC_ARROW },
                    ));
                    if click.is_none() {
                        continue;
                    }
                }
                WM_LBUTTONDOWN if msg.hwnd == edit => {
                    focus_edit = true;
                }

                WM_PAINT if msg.hwnd == w => {
                    let mut ps = zeroed();
                    let dc = BeginPaint(w, &mut ps);
                    if let Some(to) = Surface::new(R(0, 0, pw, ph)) {
                        let mut d = Canvas::new(&to, &mut fonts, p, s, (pw, ph), rtl);
                        d.clear(p.card);
                        d.text(
                            R(PAD, 8, width - PAD - 60, 42),
                            title,
                            16,
                            true,
                            if message { p.ink } else { p.dim },
                        );
                        if hover == Some(count) {
                            d.fill(f.close(), p.raised, 9)
                        }
                        d.icon(f.close(), 0xe711, 12, p.dim);
                        if message {
                            let h = lead.unwrap_or(0);
                            d.para(R(PAD, 54, width - 2 * PAD, h + 6), body, 14, p.dim)
                        }
                        if edit_mode {
                            d.fill(field, p.raised, 10);
                            let (c, n) = if focus_edit {
                                (p.accent, 2.)
                            } else {
                                (p.line, 1.)
                            };
                            d.edge(field, c, 1., 10, n);
                        }
                        for j in 0..visible {
                            let i = offset + j;
                            let r = f.row(j);
                            let hot = hover == Some(i);
                            let focused = at == i && !focus_edit && hover.is_none();
                            let held = pressed == Some(i) && hot;
                            if action_mode {
                                let (bg, fg) = if i == 0 {
                                    (p.ink, p.bg)
                                } else {
                                    (p.raised, p.ink)
                                };
                                let t = if held {
                                    0.22
                                } else if hot {
                                    0.10
                                } else {
                                    0.
                                };
                                let to = if i == 0 { p.bg } else { p.ink };
                                d.fill(r, blend(bg, to, t), 11);
                                if focused {
                                    d.ring(r)
                                }
                                d.mid(r, items[i], 15, true, fg);
                                continue;
                            }
                            let marked = current == Some(i);
                            if hot || focused {
                                d.fill(r, if held { p.line } else { p.raised }, 9);
                            }
                            if focused && current.is_some() && !marked {
                                d.edge(r, p.accent, 0.6, 9, 1.);
                            }
                            let trail = R(r.0 + r.2 - 38, r.1, 26, r.3);
                            if sources {
                                let (g, desc) = [
                                    (0xe7f4, "Use display"),
                                    (0xe737, "Use window"),
                                    (0xe7fc, "Use game"),
                                    (0xe714, "Use camera"),
                                    (0xeb9f, "Use picture"),
                                    (0xe91b, "Studio scene"),
                                ][i];
                                d.icon(R(r.0 + 12, r.1, 28, r.3), g, 20, p.accent);
                                d.text(
                                    R(r.0 + 54, r.1 + 6, r.2 - 100, 24),
                                    items[i],
                                    15,
                                    true,
                                    p.ink,
                                );
                                d.text(
                                    R(r.0 + 54, r.1 + 28, r.2 - 100, 22),
                                    tr(lang, desc),
                                    13,
                                    false,
                                    p.dim,
                                );
                                d.chevron(trail, false, p.dim);
                                continue;
                            }
                            d.text(R(r.0 + 12, r.1, r.2 - 54, r.3), items[i], 15, marked, p.ink);
                            if marked {
                                d.icon(trail, 0xe73e, 14, p.accent);
                            }
                        }
                        if f.paged() {
                            for i in 0..2 {
                                let r = f.nav(i);
                                let hot = hover == Some(count + 1 + i);
                                d.fill(r, if hot { p.line } else { p.raised }, 9);
                                let key = if i == 0 { "Previous" } else { "Next" };
                                d.mid(r, tr(lang, key), 14, true, p.ink);
                            }
                        }
                        to.show(dc);
                    }
                    EndPaint(w, &ps);
                    continue;
                }
                _ => {}
            }
        }
        if let Some(i) = click {
            if i == count {
                break;
            }
            if i > count {
                offset = if i == count + 1 {
                    offset.saturating_sub(visible)
                } else {
                    (offset + visible).min(count - visible)
                };
                at = offset;
                hover = None;
                InvalidateRect(w, NIL.cast(), 0);
                continue;
            }
            accepted = Some(i);
            break;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    let value = if let Some((_, limit, _)) = input {
        let mut buf = vec![0u16; limit + 1];
        let n = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32);
        let v = String::from_utf16_lossy(&buf[..n as usize])
            .trim()
            .to_owned();
        buf.fill(0);
        v
    } else {
        String::new()
    };
    DestroyWindow(w);
    if !parent.is_null() {
        SetActiveWindow(parent);
        SetFocus(parent);
    }
    accepted.map(|i| (i, value))
}

#[test]
fn held_key_cannot_confirm_next_dialog() {
    assert!(ignore_repeat(13, 1 << 30, false));
    assert!(ignore_repeat(32, 1 << 30, false));
    assert!(ignore_repeat(13, 1 << 30, true));
    assert!(!ignore_repeat(32, 1 << 30, true));
    assert!(!ignore_repeat(40, 1 << 30, false));
    assert!(!ignore_repeat(13, 0, false));
}

fn ignore_repeat(k: usize, flags: isize, editing: bool) -> bool {
    flags & (1 << 30) != 0 && (k == 13 || k == 32 && !editing)
}

pub unsafe fn pick_directory(owner: P, label: &str) -> Option<PathBuf> {
    use windows_sys::Win32::UI::Shell::*;
    let title = wide(label);
    let mut display = [0u16; 260];
    let mut info: BROWSEINFOW = zeroed();
    info.hwndOwner = owner;
    info.pszDisplayName = display.as_mut_ptr();
    info.lpszTitle = title.as_ptr();
    info.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | BIF_EDITBOX;
    let item = SHBrowseForFolderW(&info);
    if item.is_null() {
        return None;
    }
    let mut path = [0u16; 260];
    let ok = SHGetPathFromIDListW(item, path.as_mut_ptr());
    windows_sys::Win32::System::Com::CoTaskMemFree(item.cast());
    if ok == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(
        &path[..path.iter().position(|v| *v == 0)?],
    )))
}
