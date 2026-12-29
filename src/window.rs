use crate::{actions::action, dialogs::*, engine::*, ffi::*, model::*, paint::*, view::*};
use std::{
    mem::zeroed,
    ptr,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
fn lost_press(msg: u32, wp: usize, captured: bool) -> bool {
    msg == WM_MOUSEMOVE && wp & 1 == 0 && !captured
}
/// Milliseconds between checks. Zero switches the timer off altogether.
fn poll_period(hidden: bool, meters: bool, busy: bool, stopping: bool, watch: bool) -> u32 {
    if !(stopping || busy || watch) {
        0
    } else if stopping {
        125
    } else if !hidden && meters {
        if busy {
            100
        } else {
            125
        }
    } else {
        1000
    }
}
#[derive(Debug, PartialEq)]
enum Probe {
    Ready,
    Wait,
    Fallback,
    Failed,
}
fn probe_state(ready: bool, ms: u128, auto: bool, retried: bool) -> Probe {
    if ms >= 5000 {
        Probe::Failed
    } else if ready {
        Probe::Ready
    } else if ms >= 2200 && auto && !retried {
        Probe::Fallback
    } else {
        Probe::Wait
    }
}
const CANCEL: u32 = WM_APP + 3;
const CLOSE: u32 = WM_APP + 1;
const RESIZED: u32 = WM_APP + 2;

/// Smallest usable window in logical units.
const MIN: (i32, i32) = (1040, 736);
/// Follow the display scale, but never so far that the page stops fitting.
fn fit(dpi: u32, work: (i32, i32)) -> f32 {
    let room = (work.0 as f32 / MIN.0 as f32).min(work.1 as f32 / MIN.1 as f32);
    (dpi as f32 / 96.).min(room).max(1.)
}
unsafe fn scale_of(w: P) -> f32 {
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut info);
    let r = info.rcWork;
    fit(GetDpiForWindow(w), (r.right - r.left, r.bottom - r.top))
}
unsafe extern "system" fn proc(w: P, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        crate::tray::CALLBACK => {
            PostMessageW(w, crate::tray::DISPATCH, wp, lp);
            0
        }
        m if m != 0 && m == crate::tray::taskbar_created() => {
            PostMessageW(w, crate::tray::READD, 0, 0);
            0
        }
        WM_GETMINMAXINFO => {
            let m = &mut *(lp as *mut MINMAXINFO);
            let s = scale_of(w);
            m.ptMinTrackSize = POINT {
                x: (MIN.0 as f32 * s) as i32,
                y: (MIN.1 as f32 * s) as i32,
            };
            0
        }
        WM_DPICHANGED => {
            let r = &*(lp as *const RECT);
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(
                w,
                NIL,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                flags,
            );
            PostMessageW(w, RESIZED, 0, 0);
            0
        }
        WM_CLOSE => {
            PostMessageW(w, CLOSE, 0, 0);
            0
        }
        WM_SIZE => {
            PostMessageW(w, RESIZED, 0, 0);
            0
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            PostMessageW(w, CANCEL, 0, 0);
            DefWindowProcW(w, msg, wp, lp)
        }
        WM_ERASEBKGND => 1,
        _ => DefWindowProcW(w, msg, wp, lp),
    }
}
fn ease(ms: u128) -> f32 {
    1. - (1. - (ms as f32 / 170.).min(1.)).powi(3)
}
/// The separate rectangles of the update region, or None when the bounding
/// box is just as good.
unsafe fn dirty_parts(w: P) -> Option<Vec<R>> {
    let region = CreateRectRgn(0, 0, 0, 0);
    GetUpdateRgn(w, region, 0);
    // Header plus up to 24 rectangles. A larger region returns zero.
    let mut data = [0u32; 8 + 24 * 4];
    let size = std::mem::size_of_val(&data) as u32;
    let n = GetRegionData(region, size, data.as_mut_ptr().cast());
    DeleteObject(region);
    if n == 0 {
        return None;
    }
    let rects = data[8..8 + data[2] as usize * 4]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|v| {
            let v = [v[0] as i32, v[1] as i32, v[2] as i32, v[3] as i32];
            R(v[0], v[1], v[2] - v[0], v[3] - v[1])
        })
        .collect();
    Some(join_parts(rects))
}
/// Regions are stored as horizontal bands, which can cut a control in slices.
/// Merge pieces while that adds little area.
fn join_parts(mut list: Vec<R>) -> Vec<R> {
    let area = |r: R| r.2 as i64 * r.3 as i64;
    let mut i = 0;
    while i < list.len() {
        let found = (i + 1..list.len()).find_map(|j| {
            let (a, b) = (list[i], list[j]);
            let (x, y) = (a.0.min(b.0), a.1.min(b.1));
            let u = R(
                x,
                y,
                (a.0 + a.2).max(b.0 + b.2) - x,
                (a.1 + a.3).max(b.1 + b.3) - y,
            );
            (area(u) <= (area(a) + area(b)) * 5 / 4 + 4000).then_some((j, u))
        });
        if let Some((j, u)) = found {
            list.swap_remove(j);
            list[i] = u;
            i = 0;
        } else {
            i += 1;
        }
    }
    list
}
#[test]
fn distant_controls_are_painted_separately() {
    let (tab, button) = (R(400, 20, 140, 32), R(1090, 810, 188, 48));
    assert_eq!(join_parts(vec![tab, button]).len(), 2);
    // Three bands of the same control become one rectangle again.
    let bands = vec![R(10, 10, 100, 5), R(10, 15, 100, 30), R(10, 45, 100, 5)];
    assert_eq!(join_parts(bands), vec![R(10, 10, 100, 40)]);
    assert!(join_parts(vec![]).is_empty());
}
fn preview_needed(page: Act, enabled: bool, minimized: bool, probing: bool) -> bool {
    probing || (!minimized && enabled && matches!(page, Act::Home | Act::Quick))
}
fn keep_warm(hidden: bool, minimized: bool, elapsed: Duration) -> bool {
    hidden && !minimized && elapsed < Duration::from_secs(4)
}
struct App {
    unused_since: Option<Instant>,
    tray: crate::tray::Tray,
    glide: Option<(Act, Instant)>,
    w: P,
    child: P,
    c: Config,
    e: Engine,
    page: Act,
    hover: Option<Act>,
    hits: Vec<(R, Act)>,
    meters: Vec<Meter>,
    /// Client size in pixels and pixels per logical unit.
    size: (i32, i32),
    s: f32,
    drag: Option<(R, usize)>,
    fonts: Fonts,
    view: R,
    notice: String,
    time: Instant,
    levels: [u32; 2],
    tick: u64,
    closing: bool,
    ready: bool,
    transition: Instant,
    period: u32,
    probe: Option<Instant>,
    counting: Option<Instant>,
    focus: Option<Act>,
    pressed: Option<Act>,
    animate: bool,
}
impl App {
    fn px(&self, r: R) -> R {
        device(r, self.s, self.size.0, self.c.rtl())
    }
    fn logical(&self) -> (i32, i32) {
        let f = |v: i32| (v as f32 / self.s).round() as i32;
        (f(self.size.0), f(self.size.1))
    }
    unsafe fn paint(&mut self) {
        // Two controls far apart share one large bounding box. Paint them one by one.
        let parts = dirty_parts(self.w);
        let mut ps = zeroed();
        let dc = BeginPaint(self.w, &mut ps);
        let mut rect = zeroed();
        GetClientRect(self.w, &mut rect);
        let (w, h) = (rect.right, rect.bottom);
        // Only the dirty part gets a bitmap. Everything outside it is skipped
        // by the canvas, so small updates stay small on every page.
        if w > 0 && h > 0 && IsIconic(self.w) == 0 {
            self.size = (w, h);
            let rc = ps.rcPaint;
            let whole = R(rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top);
            for part in parts.unwrap_or_else(|| vec![whole]) {
                self.paint_part(dc, part);
            }
        }
        EndPaint(self.w, &ps);
    }
    unsafe fn paint_part(&mut self, dc: HDC, dirty: R) {
        let Some(to) = Surface::new(dirty) else {
            return;
        };
        let (w, h) = self.size;
        self.fonts.arabic = self.c.rtl();
        self.fonts.han = self.c.language == 7;
        let theme = palette(self.c.theme);
        let mut d = Canvas::new(&to, &mut self.fonts, theme, self.s, (w, h), self.c.rtl());
        d.glide = self.glide.map(|(a, t)| (a, ease(t.elapsed().as_millis())));
        if self.animate {
            d.progress = ease(self.transition.elapsed().as_millis() * 170 / 140);
        }
        d.hover = self.hover;
        d.press = self.pressed;
        let bottom = d.px(bar(d.w, d.h));
        let bar_only = dirty.1 >= bottom.1 && !self.hits.is_empty();
        if bar_only {
            d.clear(theme.bg);
            footer(&mut d, &self.c, &self.e, self.page, &self.notice);
        } else {
            draw(&mut d, &self.c, &self.e, self.page, &self.notice);
        }
        if let Some(a) = self.focus {
            if let Some((r, _)) = d.hits.iter().find(|(_, act)| *act == a) {
                d.ring(*r)
            }
        }
        if bar_only {
            to.show(dc);
            return;
        }
        self.hits = std::mem::take(&mut d.hits);
        self.meters = std::mem::take(&mut d.meters);
        let view = d.view;
        if self.view != view || (view.2 > 0 && !self.e.has_preview()) {
            self.view = view;
            let R(x, y, width, height) = view;
            if width == 0 {
                self.e.preview(NIL, 0, 0, false);
                ShowWindow(self.child, SW_HIDE);
            } else {
                SetWindowPos(
                    self.child,
                    NIL,
                    x,
                    y,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                self.e
                    .preview(self.child, width as u32, height as u32, true)
            }
        }
        to.show(dc);
    }
    /// Draw changed level strips directly, without a paint cycle.
    unsafe fn paint_levels(&mut self, changed: [bool; 2]) {
        let dc = GetDC(self.w);
        for m in self.meters.iter().filter(|m| m.on && changed[m.channel]) {
            if let Some(to) = Surface::new(self.px(m.r)) {
                let theme = palette(self.c.theme);
                let rtl = self.c.rtl();
                let d = Canvas::new(&to, &mut self.fonts, theme, self.s, self.size, rtl);
                d.level(*m, self.levels[m.channel]);
                to.show(dc);
            }
        }
        ReleaseDC(self.w, dc);
    }
    unsafe fn hover_frame(&self) {
        if let Some(hot) = self.hover {
            for (r, _) in self.hits.iter().filter(|(_, a)| *a == hot) {
                self.touch(*r);
            }
        }
    }
    /// Repaint one control, including its focus ring.
    unsafe fn touch(&self, r: R) {
        let pad = (4. * self.s).ceil() as i32;
        let area = hover_region(self.px(r), pad, self.size.0, self.size.1);
        InvalidateRect(self.w, &area.rect(), 0);
    }
    unsafe fn refresh(&self) {
        InvalidateRect(self.w, ptr::null(), 0);
    }
    unsafe fn do_action(&mut self, a: Act, r: R) {
        style(&self.c, self.s);
        // Menus open next to their control in window coordinates.
        let r = if self.c.rtl() && r.2 > 0 {
            R(self.logical().0 - r.0 - r.2, r.1, r.2, r.3)
        } else {
            r
        };
        self.notice.clear();
        if self.closing {
            return;
        }
        if self.c.pending {
            self.c.pending = false;
            self.c.remaining = 0;
            self.counting = None;
            if a == Act::Record || a == Act::CancelStart {
                self.refresh();
                return;
            }
        }
        if a == Act::Record && self.e.output.is_none() && self.e.ready() && self.c.countdown > 0 {
            self.c.remaining = self.c.countdown;
            self.c.pending = true;
            self.counting = Some(Instant::now());
            self.refresh();
            self.schedule();
            return;
        }
        let was_recording = self.e.output.is_some();
        let was_idle = !self.e.busy();
        let base = self.e.base;
        let before = self.page;
        let section = self.c.section;
        let result = action(self.w, a, r, &mut self.page, &mut self.c, &mut self.e);
        KillTimer(self.w, 3);
        self.glide = None;
        if let Err(err) = result {
            warn(self.w, &err)
        } else if self.animate && self.c.motion {
            let from = if before != self.page {
                Some(before)
            } else if section != self.c.section {
                Some(Act::Section(section))
            } else if matches!(
                a,
                Act::Audio(_) | Act::Retry | Act::Eco | Act::Cursor | Act::Fast | Act::Minimize
            ) {
                Some(a)
            } else {
                None
            };
            if let Some(act) = from {
                self.glide = Some((act, Instant::now()));
                SetTimer(self.w, 3, 16, None);
            }
        }
        if base != self.e.base || self.c.pending || a == Act::Reconnect {
            self.ready = self.e.ready();
            self.probe = if !self.e.base.is_null() && (!self.ready || self.c.pending) {
                Some(Instant::now())
            } else {
                None
            };
        }
        if was_idle && self.e.busy() {
            self.fonts.trim();
        }
        if !was_recording && self.e.output.is_some() && self.c.minimize {
            ShowWindow(self.w, SW_MINIMIZE);
        }
        if a == Act::Motion {
            self.animate = motion(&self.c);
        }
        if a == Act::Theme {
            self.title()
        }
        style(&self.c, self.s);
        self.settle();
        self.schedule();
        SetWindowDisplayAffinity(
            self.w,
            if self.c.current().kind == Input::Display {
                0x11
            } else {
                0
            },
        );
        self.hover = None;
        self.refresh()
    }
    /// Let the compositor rest when the window does not need it.
    unsafe fn settle(&mut self) {
        let hidden = !preview_needed(
            self.page,
            self.c.show_preview(self.e.busy()),
            IsIconic(self.w) != 0,
            self.probe.is_some(),
        );
        // Avoid allocating two sets of video textures when the user briefly
        // opens a settings tab or selects a source immediately before recording.
        if hidden
            && self.e.full_size()
            && !self.e.busy()
            && !self.c.pending
            && !self.e.base.is_null()
        {
            let elapsed = self.unused_since.get_or_insert_with(Instant::now).elapsed();
            if keep_warm(hidden, IsIconic(self.w) != 0, elapsed) {
                return;
            }
        }
        self.unused_since = None;
        if let Err(err) = self.e.settle(&self.c, hidden) {
            warn(self.w, &err)
        }
    }
    unsafe fn title(&self) {
        let dark = (self.c.theme != 1) as i32;
        DwmSetWindowAttribute(self.w, 20, (&dark as *const i32).cast(), 4);
        let col = color(palette(self.c.theme).bg);
        DwmSetWindowAttribute(self.w, 35, (&col as *const u32).cast(), 4);
    }
    unsafe fn pointer(&mut self, msg: &MSG) {
        let x = msg.lParam as i16 as i32;
        let x = if self.c.rtl() { self.size.0 - 1 - x } else { x };
        let x = (x as f32 / self.s) as i32;
        let y = ((msg.lParam >> 16) as i16 as f32 / self.s) as i32;
        let hit = self.hits.iter().find(|(r, _)| r.inside(x, y)).copied();
        if msg.message == WM_LBUTTONUP {
            if let Some(a) = self.pressed.take() {
                ReleaseCapture();
                self.refresh();
                if let Some((r, current)) = hit {
                    if a == current {
                        self.do_action(a, r);
                    }
                }
                return;
            }
        }
        if msg.message == WM_LBUTTONUP && self.drag.take().is_some() {
            ReleaseCapture();
            let _ = self.c.save();
        }
        if msg.message == WM_LBUTTONDOWN {
            self.focus = None;
            if let Some((r, a)) = hit {
                if let Act::Volume(i) = a {
                    SetCapture(self.w);
                    self.drag = Some((r, i))
                } else {
                    SetCapture(self.w);
                    self.pressed = Some(a);
                    self.refresh();
                    return;
                }
            }
        }
        if let Some((r, i)) = self.drag {
            if lost_press(msg.message, msg.wParam, GetCapture() == self.w) {
                self.drag = None;
                ReleaseCapture();
                return;
            }
            let n = ((x - r.0 - 6) * 100 / (r.2 - 12)).clamp(0, 100);
            if n as u32 != self.c.vol[i] {
                self.c.vol[i] = n as u32;
                self.e.volume(&self.c, i);
                self.touch(R(r.0, r.1, r.2 + 64, r.3));
            }
        }
        let hover = hit.map(|(_, a)| a);
        if self.hover != hover {
            if self.pressed.is_some() && lost_press(msg.message, msg.wParam, GetCapture() == self.w)
            {
                self.pressed = None;
            }
            let old_hint = hint_key(self.hover);
            self.hover_frame();
            self.hover = hover;
            KillTimer(self.w, 2);
            let animate = match self.page {
                Act::Settings => !matches!(hover, Some(Act::Preset(_))),
                _ => matches!(
                    hover,
                    Some(
                        Act::Home
                            | Act::Quick
                            | Act::Source(_)
                            | Act::Audio(_)
                            | Act::Settings
                            | Act::Help
                            | Act::Record
                            | Act::Live
                            | Act::Broadcast
                            | Act::Server
                            | Act::Retry
                            | Act::Base
                            | Act::Camera
                            | Act::Caption
                            | Act::Select(_)
                    )
                ),
            };
            if self.animate && animate && hover.is_some() && self.drag.is_none() {
                self.transition = Instant::now();
                SetTimer(self.w, 2, 16, None);
            }
            self.hover_frame();
            if !self.e.busy() && old_hint != hint_key(hover) {
                let (w, h) = self.logical();
                if IsIconic(self.w) == 0 {
                    self.touch(bar(w, h));
                    if self.page == Act::Broadcast && self.e.stream.is_some() {
                        self.touch(live_stats(w, h));
                    }
                }
            }
        }
        SetCursor(LoadCursorW(
            NIL,
            if hover.is_some() { IDC_HAND } else { IDC_ARROW },
        ));
    }
    unsafe fn schedule(&mut self) {
        self.tray.sync(self.w, &self.c, &self.e);
        let stopping = self.closing
            || [&self.e.stream, &self.e.output]
                .iter()
                .any(|o| o.as_ref().is_some_and(|o| o.stopping.is_some()));
        let ms = poll_period(
            IsIconic(self.w) != 0,
            matches!(self.page, Act::Home | Act::Quick) && !self.c.focus_mode && self.e.has_meter(),
            self.e.busy(),
            stopping || self.probe.is_some() || self.counting.is_some(),
            !self.e.base.is_null() || !self.notice.is_empty() || self.e.has_meter(),
        );
        let ms = if self.e.busy() && self.c.current().kind == Input::Game {
            ms.min(250)
        } else {
            ms
        };
        if self.period != ms {
            if ms == 0 {
                KillTimer(self.w, 1);
            } else {
                SetTimer(self.w, 1, ms, None);
            }
            self.period = ms;
        }
    }
    unsafe fn timer(&mut self) -> bool {
        if !self.closing && self.e.guard_game(&self.c) {
            self.notice = self.c.l("Game recovered").to_owned();
            self.time = Instant::now();
            self.refresh();
        }
        if self.unused_since.is_some() {
            self.settle();
        }
        if let Some(start) = self.counting {
            let next = remaining(self.c.countdown, start.elapsed().as_millis());
            if !self.e.ready() || next.is_none() || next == Some(0) {
                self.counting = None;
                self.c.remaining = 0;
                self.c.pending = false;
                if next == Some(0) && self.e.ready() && !self.closing && self.pressed.is_none() {
                    match self.e.start(&self.c, None) {
                        Ok(()) => {
                            if self.c.minimize {
                                ShowWindow(self.w, SW_MINIMIZE);
                            }
                        }
                        Err(err) => warn(self.w, &err),
                    }
                }
                self.refresh();
            } else if self.c.remaining != next.unwrap_or(0) {
                self.c.remaining = next.unwrap_or(0);
                self.refresh();
            }
        }
        if let Some(since) = self.probe {
            let auto = self.c.current().kind == Input::Display && self.c.method == 0;
            match probe_state(
                self.e.ready(),
                since.elapsed().as_millis(),
                auto,
                self.c.fallback,
            ) {
                Probe::Ready => {
                    self.probe = None;
                    self.c.failed = false;
                    if std::mem::take(&mut self.c.pending)
                        && self.pressed.is_none()
                        && !self.closing
                    {
                        self.do_action(Act::Record, R::default());
                    }
                    self.refresh();
                }
                Probe::Fallback => {
                    self.c.fallback = true;
                    if self.e.apply(&self.c).is_err() {
                        self.c.pending = false;
                        self.c.failed = true;
                        self.probe = None;
                    }
                    self.refresh();
                }
                Probe::Failed => {
                    self.probe = None;
                    self.c.pending = false;
                    self.c.failed = true;
                    self.refresh();
                }
                Probe::Wait => {}
            }
            if self.probe.is_none() {
                self.settle();
            }
        }
        if self.ready != self.e.ready() {
            self.ready = self.e.ready();
            if self.ready {
                self.c.failed = false;
            } else if !self.e.base.is_null() && !self.c.failed {
                self.probe = Some(Instant::now());
            }
            self.refresh()
        }
        if !self.notice.is_empty() && self.time.elapsed().as_secs() > 7 {
            self.notice.clear();
            self.refresh()
        }
        if !self.meters.is_empty() && IsIconic(self.w) == 0 && self.e.has_meter() {
            let levels = std::array::from_fn(|i| LEVEL[i].load(Ordering::Relaxed));
            let changed = std::array::from_fn(|i| levels[i] != self.levels[i]);
            if changed != [false; 2] {
                self.levels = levels;
                self.paint_levels(changed);
            }
        }
        let mut seconds = 0;
        if let Some(o) = &mut self.e.stream {
            o.sample();
        }
        for live in [false, true] {
            let slot = if live {
                &mut self.e.stream
            } else {
                &mut self.e.output
            };
            if let Some(o) = slot.as_mut() {
                if !o.forced
                    && !o.cancelling()
                    && o.stopping
                        .is_some_and(|t| t.elapsed() > Duration::from_secs(12))
                {
                    o.forced = true;
                    obs_output_force_stop(o.raw)
                }
                if o.finished()
                    && (live || o.stopping.is_some() || o.since.elapsed() > Duration::from_secs(3))
                {
                    let ok = o.succeeded();
                    let msg = if !ok {
                        if live {
                            self.c.l(o.failure_key()).to_string()
                        } else {
                            format!("{} · {}", self.c.l("Output failed"), o.error())
                        }
                    } else if live {
                        self.c.l("Stream ended").to_string()
                    } else {
                        format!(
                            "{}  {}",
                            self.c.l("Saved"),
                            o.path.file_name().unwrap().to_string_lossy()
                        )
                    };
                    slot.take();
                    self.e.release_desktop(&self.c);
                    if !self.e.busy() {
                        self.c.finish_preview();
                        self.c.refresh_space();
                        self.settle();
                    }
                    if !ok {
                        warn(self.w, &msg)
                    }
                    self.notice = msg;
                    self.time = Instant::now();
                    self.refresh();
                } else {
                    seconds = seconds.max(o.elapsed().as_secs());
                }
            }
        }
        if self.tick != seconds {
            self.tick = seconds;
            let (w, h) = self.logical();
            if IsIconic(self.w) == 0 {
                self.touch(bar(w, h));
                if self.page == Act::Broadcast && self.e.stream.is_some() {
                    self.touch(live_stats(w, h));
                }
            }
        }
        self.schedule();
        self.closing && !self.e.busy()
    }
    unsafe fn run(&mut self) {
        let mut msg: MSG = zeroed();
        self.animate = motion(&self.c);
        self.title();
        if self.c.current().kind == Input::Display {
            SetWindowDisplayAffinity(self.w, 0x11);
        }
        ShowWindow(self.w, SW_SHOW);
        self.schedule();
        while GetMessageW(&mut msg, NIL, 0, 0) > 0 {
            if msg.hwnd == self.w {
                match msg.message {
                    crate::tray::DISPATCH => {
                        if !self.closing {
                            if let Some(a) = crate::tray::handle(
                                self.w, &self.c, &self.e, msg.wParam, msg.lParam,
                            ) {
                                self.do_action(a, R::default());
                            }
                        }
                        continue;
                    }
                    crate::tray::READD => {
                        self.tray.reset(self.w);
                        self.schedule();
                        continue;
                    }
                    WM_TIMER if msg.wParam == 4 => {
                        KillTimer(self.w, 4);
                        self.schedule();
                        continue;
                    }
                    WM_PAINT => {
                        self.paint();
                        continue;
                    }
                    CANCEL => {
                        if GetCapture() != self.w && (self.pressed.is_some() || self.drag.is_some())
                        {
                            self.pressed = None;
                            self.drag = None;
                            self.refresh();
                        }
                        continue;
                    }
                    RESIZED => {
                        self.s = scale_of(self.w);
                        style(&self.c, self.s);
                        self.settle();
                        self.schedule();
                        if IsIconic(self.w) != 0 {
                            self.fonts.trim();
                            self.e.preview(NIL, 0, 0, false);
                            ShowWindow(self.child, SW_HIDE);
                            self.view = R::default();
                        }
                        self.refresh();
                        continue;
                    }
                    WM_TIMER if msg.wParam == 3 => {
                        if let Some((a, t)) = self.glide {
                            let (w, h) = self.logical();
                            let area = glide_area(a, w, h)
                                .or_else(|| self.hits.iter().find(|(_, id)| *id == a).map(|v| v.0));
                            if t.elapsed().as_millis() >= 170 {
                                self.glide = None;
                                KillTimer(self.w, 3);
                            }
                            if let Some(r) = area {
                                self.touch(r);
                            }
                        }
                        continue;
                    }
                    WM_TIMER if msg.wParam == 2 => {
                        if self.transition.elapsed().as_millis() >= 140 {
                            KillTimer(self.w, 2);
                        }
                        self.hover_frame();
                        continue;
                    }
                    WM_TIMER => {
                        if self.timer() {
                            break;
                        }
                        continue;
                    }
                    CLOSE => {
                        self.c.pending = false;
                        self.c.remaining = 0;
                        self.counting = None;
                        if !self.e.busy() {
                            break;
                        }
                        if !self.closing && ask(self.w, self.c.l("Stop all outputs and exit?")) {
                            self.closing = true;
                            if let Some(o) = self.e.output.as_mut() {
                                o.stop()
                            }
                            if let Some(o) = self.e.stream.as_mut() {
                                o.stop()
                            }
                            self.schedule();
                            self.refresh();
                        }
                        continue;
                    }
                    WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
                        self.pointer(&msg);
                        continue;
                    }
                    WM_KEYDOWN if msg.lParam & (1 << 30) == 0 => {
                        if msg.wParam == 9 && !self.hits.is_empty() {
                            self.focus = tab(&self.hits, self.focus, GetKeyState(16) < 0);
                            self.hover = None;
                            self.refresh();
                            continue;
                        }
                        if let Some(act) = self.focus {
                            if let Some((r, _)) = self.hits.iter().copied().find(|v| v.1 == act) {
                                if matches!(msg.wParam, 13 | 32) {
                                    self.do_action(act, r);
                                    continue;
                                }
                                if let Act::Volume(i) = act {
                                    if matches!(msg.wParam, 37 | 39) {
                                        let delta = if (msg.wParam == 39) ^ self.c.rtl() {
                                            5
                                        } else {
                                            -5
                                        };
                                        self.c.vol[i] =
                                            (self.c.vol[i] as i32 + delta).clamp(0, 100) as u32;
                                        self.e.volume(&self.c, i);
                                        let _ = self.c.save();
                                        self.refresh();
                                        continue;
                                    }
                                }
                            }
                        }
                        let ctrl = GetKeyState(17) < 0;
                        let a = match msg.wParam {
                            82 if ctrl
                                && (matches!(self.page, Act::Quick | Act::Home)
                                    || self.e.busy()) =>
                            {
                                Some(Act::Record)
                            }
                            80 if ctrl => Some(Act::Pause),
                            112..=119 if self.c.quick.is_none() => {
                                Some(Act::Select(msg.wParam - 112))
                            }
                            122 => Some(Act::FocusMode),
                            27 if self.c.pending => Some(Act::Record),
                            27 if self.c.focus_mode => Some(Act::FocusMode),
                            27 => Some(if self.c.quick.is_some() {
                                Act::Quick
                            } else {
                                Act::Home
                            }),
                            _ => None,
                        };
                        if let Some(a) = a {
                            self.do_action(a, R::default());
                            continue;
                        }
                    }
                    _ => {}
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        KillTimer(self.w, 1);
        self.e.preview(NIL, 0, 0, false);
        self.tray.reset(self.w);
        DestroyWindow(self.w);
    }
}
pub unsafe fn run() -> Result<(), String> {
    crate::helpers()?;
    let dir = data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut c = Config::read();
    style(&c, 0.);
    // A user action is required before connecting to any device or display.
    if let Some(i) = c
        .scenes
        .iter()
        .position(|s| s.kind.built_in() && s.camera.is_empty())
    {
        c.active = i;
    }
    c.quick = Some(Scene::blank(""));
    let e = Engine::standby(&c);
    c.arm_desktop();
    c.refresh_space();
    let inst = GetModuleHandleW(ptr::null());
    let class = wide("NavaStudio");
    let icon = |metric| {
        // The multi-size icon that is linked into the executable.
        let n = GetSystemMetrics(metric);
        LoadImageW(inst, 1 as _, IMAGE_ICON, n, n, LR_SHARED)
    };
    let wc = WNDCLASSW {
        hIcon: icon(SM_CXICON),
        lpfnWndProc: Some(proc),
        hInstance: inst,
        hCursor: LoadCursorW(NIL, IDC_ARROW),
        lpszClassName: class.as_ptr(),
        ..zeroed()
    };
    RegisterClassW(&wc);
    let mut a: RECT = zeroed();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut a as *mut RECT).cast(), 0);
    let (aw, ah) = (a.right - a.left, a.bottom - a.top);
    let s = fit(GetDpiForSystem(), (aw, ah));
    let width = ((1320. * s) as i32).min(aw);
    let height = ((920. * s) as i32).min(ah);
    let w = CreateWindowExW(
        0,
        class.as_ptr(),
        wide(concat!(
            "Nava Studio  ",
            env!("CARGO_PKG_VERSION"),
            "  •  Nava Engine 3"
        ))
        .as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        (a.right + a.left - width) / 2,
        (a.bottom + a.top - height) / 2,
        width,
        height,
        NIL,
        NIL,
        inst,
        ptr::null(),
    );
    if w.is_null() {
        return Err(std::io::Error::last_os_error().to_string());
    }
    SendMessageW(
        w,
        WM_SETICON,
        ICON_SMALL as usize,
        icon(SM_CXSMICON) as isize,
    );
    let s = scale_of(w);
    style(&c, s);
    let child = CreateWindowExW(
        0,
        wide("STATIC").as_ptr(),
        ptr::null(),
        WS_CHILD | WS_CLIPSIBLINGS | WS_DISABLED,
        0,
        0,
        1,
        1,
        w,
        NIL,
        inst,
        ptr::null(),
    );
    let mut app = App {
        tray: Default::default(),
        unused_since: None,
        glide: None,
        w,
        child,
        c,
        e,
        page: Act::Quick,
        hover: None,
        hits: vec![],
        meters: vec![],
        size: (1, 1),
        s,
        drag: None,
        fonts: Fonts::default(),
        view: R::default(),
        notice: String::new(),
        time: Instant::now(),
        levels: [0; 2],
        tick: 0,
        closing: false,
        ready: false,
        transition: Instant::now(),
        period: 0,
        probe: None,
        counting: None,
        focus: None,
        pressed: None,
        animate: true,
    };
    app.run();
    Ok(())
}
#[test]
fn tab_can_leave_a_repeated_control() {
    use Act::*;
    let hits = [Home, Lang, Preview, Preview, Lang, Shared, Motion].map(|a| (R::default(), a));
    assert_eq!(tab(&hits, Some(Preview), false), Some(Shared));
    assert_eq!(tab(&hits, Some(Shared), true), Some(Preview));
    assert_eq!(tab(&hits, None, true), Some(Motion));
    assert_eq!(tab(&hits, Some(Motion), false), Some(Home));
}

fn tab(hits: &[(R, Act)], current: Option<Act>, back: bool) -> Option<Act> {
    let mut stops = Vec::with_capacity(hits.len());
    for &(_, a) in hits {
        if !stops.contains(&a) {
            stops.push(a)
        }
    }
    let n = stops.len();
    if n == 0 {
        return None;
    }
    let idx = stops.iter().position(|a| Some(*a) == current);
    let pos = if back {
        (idx.unwrap_or(0) + n - 1) % n
    } else {
        idx.map(|j| (j + 1) % n).unwrap_or(0)
    };
    Some(stops[pos])
}

#[test]
fn hover_repaints_only_the_control_area() {
    assert_eq!(
        hover_region(R(20, 40, 120, 40), 3, 1200, 800),
        R(17, 37, 126, 46)
    );
    assert_eq!(hover_region(R(0, 0, 50, 40), 3, 1200, 800), R(0, 0, 53, 43));
}

fn hover_region(r: R, pad: i32, w: i32, h: i32) -> R {
    let x = (r.0 - pad).max(0);
    let y = (r.1 - pad).max(0);
    R(
        x,
        y,
        (r.0 + r.2 + pad).min(w) - x,
        (r.1 + r.3 + pad).min(h) - y,
    )
}

/// Render the same client area as WM_PAINT, with a built-in scene only.
/// Returns the labels that had to be shortened.
pub unsafe fn render_layout(
    c: &Config,
    e: &Engine,
    page: Act,
    w: i32,
    h: i32,
    s: f32,
    path: std::path::PathBuf,
) -> Result<Vec<String>, String> {
    let (pw, ph) = ((w as f32 * s) as i32, (h as f32 * s) as i32);
    let to = Surface::new(R(0, 0, pw, ph)).ok_or("Bitmap")?;
    let mut fonts = Fonts::default();
    fonts.arabic = c.rtl();
    fonts.han = c.language == 7;
    let mut d = Canvas::new(&to, &mut fonts, palette(c.theme), s, (pw, ph), c.rtl());
    d.clipped = Some(Vec::new());
    draw(&mut d, c, e, page, "");
    let bytes: Vec<u8> = to.pixels().iter().flat_map(|v| v.to_le_bytes()).collect();
    std::fs::write(path, bytes).map_err(|err| err.to_string())?;
    for (r, act) in &d.hits {
        if !contained(*r, R(0, 0, w, h)) {
            return Err(format!("Offscreen {page:?} {act:?} {r:?}"));
        }
    }
    Ok(d.clipped.take().unwrap_or_default())
}
/// Average time of a whole page, the transport bar and one level strip.
pub unsafe fn paint_cost(c: &Config, e: &Engine) -> Result<String, String> {
    let (w, h) = (1304, 881);
    let mut fonts = Fonts::default();
    let mut c = c.clone();
    c.language = 1;
    c.quick = Some(Scene::blank(""));
    let mut run = |area: R| -> Result<f64, String> {
        let mut total = Duration::ZERO;
        for i in 0..21 {
            let t = Instant::now();
            let to = Surface::new(area).ok_or("Bitmap")?;
            let mut d = Canvas::new(&to, &mut fonts, palette(0), 1., (w, h), false);
            if area == bar(w, h) {
                d.clear(d.p.bg);
                footer(&mut d, &c, e, Act::Quick, "");
            } else {
                draw(&mut d, &c, e, Act::Quick, "");
            }
            to.pixels();
            // The first pass also scales the artwork.
            if i > 0 {
                total += t.elapsed();
            }
        }
        Ok(total.as_secs_f64() * 50.)
    };
    let page = run(R(0, 0, w, h))?;
    let foot = run(bar(w, h))?;
    let m = Meter {
        r: R(0, 0, 240, 6),
        channel: 0,
        bg: 0,
        on: true,
    };
    let t = Instant::now();
    for i in 0..100 {
        let to = Surface::new(m.r).ok_or("Bitmap")?;
        Canvas::new(&to, &mut fonts, palette(0), 1., (w, h), false).level(m, i);
    }
    let level = t.elapsed().as_secs_f64() * 10.;
    Ok(format!(
        "page {page:.2} ms, transport bar {foot:.2} ms, level strip {level:.3} ms"
    ))
}

#[test]
fn captured_press_survives_an_unrelated_pointer_move() {
    assert!(!lost_press(WM_MOUSEMOVE, 0, true));
    assert!(lost_press(WM_MOUSEMOVE, 0, false));
    assert!(!lost_press(WM_MOUSEMOVE, 1, false));
}
#[test]
fn meters_sleep_in_the_background() {
    assert_eq!(poll_period(true, false, true, false, true), 1000);
    assert_eq!(poll_period(true, true, true, true, true), 125);
    assert_eq!(poll_period(false, false, true, false, false), 1000);
    assert_eq!(poll_period(false, true, true, false, true), 100);
}

#[test]
fn late_video_cannot_start_a_timed_out_recording() {
    assert_eq!(probe_state(false, 700, true, false), Probe::Wait);
    assert_eq!(probe_state(false, 2500, true, false), Probe::Fallback);
    assert_eq!(probe_state(true, 100, true, false), Probe::Ready);
    assert_eq!(probe_state(false, 2900, true, true), Probe::Wait);
    assert_eq!(probe_state(false, 5100, true, true), Probe::Failed);
    assert_eq!(probe_state(true, 5200, true, true), Probe::Failed);
}

#[test]
fn countdown_rounds_up_and_refuses_late_start() {
    assert_eq!(remaining(3, 0), Some(3));
    assert_eq!(remaining(3, 2999), Some(1));
    assert_eq!(remaining(3, 3000), Some(0));
    assert_eq!(remaining(3, 7000), None);
}

fn remaining(seconds: u32, elapsed: u128) -> Option<u32> {
    let target = seconds as u128 * 1000;
    (elapsed < target + 1000).then(|| target.saturating_sub(elapsed).div_ceil(1000) as u32)
}

#[test]
fn easing_is_bounded_and_stops() {
    assert_eq!(ease(0), 0.);
    assert!(ease(60) > 0.6 && ease(60) < 1.);
    assert_eq!(ease(180), 1.);
    assert_eq!(ease(500), 1.);
}
#[test]
fn an_idle_window_has_no_timer() {
    assert_eq!(poll_period(false, false, false, false, false), 0);
    assert_eq!(poll_period(true, true, false, false, false), 0);
    assert_eq!(poll_period(true, false, false, false, true), 1000);
    assert_eq!(poll_period(false, true, false, false, true), 125);
}
#[test]
fn page_always_fits_the_display() {
    assert_eq!(fit(96, (1920, 1032)), 1.);
    assert_eq!(fit(120, (1920, 1020)), 1.25);
    // 1080p at 150% leaves too little height, so the page is drawn slightly smaller.
    let s = fit(144, (1920, 1008));
    assert!(s < 1.5 && MIN.1 as f32 * s <= 1008.);
    assert_eq!(fit(96, (1024, 700)), 1.);
    assert_eq!(fit(192, (3840, 2064)), 2.);
}

#[test]
fn unused_preview_does_not_run_at_production_rate() {
    assert!(!preview_needed(Act::Settings, true, false, false));
    assert!(!preview_needed(Act::Help, true, false, false));
    assert!(!preview_needed(Act::Home, false, false, false));
    assert!(!preview_needed(Act::Home, true, true, false));
    assert!(preview_needed(Act::Quick, true, false, false));
    assert!(preview_needed(Act::Broadcast, false, false, true));
}

#[test]
fn short_tab_changes_do_not_recreate_video_textures() {
    assert!(keep_warm(true, false, Duration::from_secs(2)));
    assert!(!keep_warm(true, false, Duration::from_secs(4)));
    assert!(!keep_warm(true, true, Duration::ZERO));
    assert!(!keep_warm(false, false, Duration::ZERO));
}
