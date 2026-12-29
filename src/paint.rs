//! Software canvas. Shapes are rasterized straight into a DIB section with
//! analytic edge coverage, text and icons go through GDI. All callers use
//! logical (96 dpi) left-to-right coordinates. Scale and mirroring happen here.
use crate::model::*;
use std::{cell::Cell, collections::HashMap, ptr};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*};
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Home,
    Quick,
    Source(usize),
    Reconnect,
    Method,
    Keyint,
    Minimize,
    Countdown,
    CancelStart,
    Settings,
    Help,
    Theme,
    Lang,
    Folder,
    Add,
    Select(usize),
    More,
    Base,
    Camera,
    Caption,
    Preview,
    Audio(usize),
    Volume(usize),
    Device(usize),
    Record,
    Pause,
    Live,
    Broadcast,
    Server,
    Retry,
    Profile,
    Preset(usize),
    Size,
    Fps,
    Quality,
    Rate,
    Encoder,
    Bitrate,
    FileType,
    Directory,
    Cursor,
    Eco,
    Shared,
    Motion,
    Section(usize),
    FocusMode,
    Fast,
    Filters(usize),
}
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct R(pub i32, pub i32, pub i32, pub i32);
impl R {
    pub fn inside(self, x: i32, y: i32) -> bool {
        x >= self.0 && y >= self.1 && x < self.0 + self.2 && y < self.1 + self.3
    }
    pub fn rect(self) -> RECT {
        RECT {
            left: self.0,
            top: self.1,
            right: self.0 + self.2,
            bottom: self.1 + self.3,
        }
    }
    pub fn inset(self, n: i32) -> R {
        R(
            self.0 + n,
            self.1 + n,
            (self.2 - 2 * n).max(0),
            (self.3 - 2 * n).max(0),
        )
    }
    pub fn meets(self, o: R) -> bool {
        self.0 < o.0 + o.2 && o.0 < self.0 + self.2 && self.1 < o.1 + o.3 && o.1 < self.1 + self.3
    }
}
/// Logical to physical pixels. Edges are rounded, never sizes, so that
/// neighbours always meet. Right-to-left layouts are mirrored here.
pub fn device(r: R, s: f32, width: i32, rtl: bool) -> R {
    let at = |v: i32| (v as f32 * s).round() as i32;
    let (l, t, e, b) = (at(r.0), at(r.1), at(r.0 + r.2), at(r.1 + r.3));
    if rtl {
        R(width - e, t, e - l, b - t)
    } else {
        R(l, t, e - l, b - t)
    }
}
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: u32,
    pub card: u32,
    pub raised: u32,
    pub line: u32,
    pub ink: u32,
    pub dim: u32,
    pub accent: u32,
    pub tint: u32,
    pub warm: u32,
    pub red: u32,
}
/// Midnight, paper and plum. The red action is reserved for recording.
pub fn palette(i: usize) -> Palette {
    let [bg, card, raised, line, ink, dim, accent, tint, warm, red] = match i {
        1 => [
            0xf2f1ed, 0xfdfcfa, 0xeceae4, 0xdfdcd4, 0x1b1c1c, 0x5b5b56, 0x08706a, 0xd9ebe7,
            0x8a5a00, 0xbf2f43,
        ],
        2 => [
            0x141113, 0x1d191c, 0x2b2529, 0x372f34, 0xf5f0f2, 0xb4a9af, 0xeba6b8, 0x3b2830,
            0xe9b872, 0xc4334b,
        ],
        _ => [
            0x090f1a, 0x111c2c, 0x1d2c40, 0x2b4057, 0xf1f6fc, 0xacbdd3, 0x74d9ff, 0x173a51,
            0xe9b872, 0xc4334b,
        ],
    };
    Palette {
        bg,
        card,
        raised,
        line,
        ink,
        dim,
        accent,
        tint,
        warm,
        red,
    }
}
pub fn color(rgb: u32) -> u32 {
    rgb.swap_bytes() >> 8
}
pub fn blend(a: u32, b: u32, t: f32) -> u32 {
    mix(a, b, (t.clamp(0., 1.) * 256.) as u32)
}
/// Blend two packed colours, t in 0..=256.
#[inline]
fn mix(a: u32, b: u32, t: u32) -> u32 {
    let rb = ((a & 0xff00ff) * (256 - t) + (b & 0xff00ff) * t) >> 8;
    let g = ((a & 0x00ff00) * (256 - t) + (b & 0x00ff00) * t) >> 8;
    (rb & 0xff00ff) | (g & 0x00ff00)
}

/// A 32-bit DIB covering one dirty rectangle of the window.
pub struct Surface {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    area: R,
    pending: Cell<bool>,
}
impl Surface {
    pub unsafe fn new(area: R) -> Option<Self> {
        if area.2 <= 0 || area.3 <= 0 {
            return None;
        }
        let dc = CreateCompatibleDC(ptr::null_mut());
        if dc.is_null() {
            return None;
        }
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as _;
        info.bmiHeader.biWidth = area.2;
        info.bmiHeader.biHeight = -area.3;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = ptr::null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        if bmp.is_null() {
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bmp);
        SetViewportOrgEx(dc, -area.0, -area.1, ptr::null_mut());
        SetBkMode(dc, TRANSPARENT as _);
        Some(Self {
            dc,
            bmp,
            old,
            bits: bits.cast(),
            area,
            pending: Cell::new(false),
        })
    }
    /// GDI batches its calls. Finish them before touching the pixels.
    fn sync(&self) {
        if self.pending.replace(false) {
            unsafe {
                GdiFlush();
            }
        }
    }
    pub fn pixels(&self) -> &[u32] {
        self.sync();
        unsafe { std::slice::from_raw_parts(self.bits, (self.area.2 * self.area.3) as usize) }
    }
    #[allow(clippy::mut_from_ref)]
    unsafe fn row(&self, y: i32) -> &mut [u32] {
        std::slice::from_raw_parts_mut(
            self.bits.add(((y - self.area.1) * self.area.2) as usize),
            self.area.2 as usize,
        )
    }
    pub unsafe fn show(&self, dc: HDC) {
        self.sync();
        let R(x, y, w, h) = self.area;
        BitBlt(dc, x, y, w, h, self.dc, x, y, SRCCOPY);
    }
    /// Fill a rounded rectangle. `tone` gives an opacity (0..=256) per line
    /// and `ink` a colour per pixel.
    fn shape(&self, r: R, rad: f32, tone: impl Fn(i32) -> u32, ink: impl Fn(i32, i32) -> u32) {
        if !r.meets(self.area) {
            return;
        }
        self.sync();
        let (x0, y0, x1, y1) = (r.0, r.1, r.0 + r.2, r.1 + r.3);
        let left = self.area.0;
        let (cx0, cx1) = (x0.max(left), x1.min(left + self.area.2));
        let rad = rad.min(r.2.min(r.3) as f32 / 2.).max(0.);
        let edge = rad.ceil() as i32;
        for y in y0.max(self.area.1)..y1.min(self.area.1 + self.area.3) {
            let alpha = tone(y);
            if alpha == 0 {
                continue;
            }
            // SAFETY: y and the clipped x range are inside the DIB section.
            let line = unsafe { self.row(y) };
            let dy = corner(y, y0, y1, rad);
            let (a, b) = if dy > 0. {
                (
                    (x0 + edge).clamp(cx0, cx1),
                    (x1 - edge).clamp((x0 + edge).clamp(cx0, cx1), cx1),
                )
            } else {
                (cx0, cx1)
            };
            for x in (cx0..a).chain(b..cx1) {
                let cover = coverage(corner(x, x0, x1, rad), dy, rad);
                let p = &mut line[(x - left) as usize];
                *p = mix(*p, ink(x, y), (cover * alpha as f32) as u32);
            }
            let span = &mut line[(a - left) as usize..(b - left) as usize];
            if alpha >= 256 {
                for (i, p) in span.iter_mut().enumerate() {
                    *p = ink(a + i as i32, y);
                }
            } else {
                for (i, p) in span.iter_mut().enumerate() {
                    *p = mix(*p, ink(a + i as i32, y), alpha);
                }
            }
        }
    }
    fn outline(&self, r: R, rad: f32, thick: f32, rgb: u32, alpha: u32) {
        if !r.meets(self.area) {
            return;
        }
        self.sync();
        let (x0, y0, x1, y1) = (r.0, r.1, r.0 + r.2, r.1 + r.3);
        let left = self.area.0;
        let (cx0, cx1) = (x0.max(left), x1.min(left + self.area.2));
        let rad = rad.min(r.2.min(r.3) as f32 / 2.);
        let edge = rad.max(thick).ceil() as i32;
        for y in y0.max(self.area.1)..y1.min(self.area.1 + self.area.3) {
            let line = unsafe { self.row(y) };
            let dy = corner(y, y0, y1, rad);
            let rim = (y - y0).min(y1 - 1 - y) < edge;
            let mut x = cx0;
            while x < cx1 {
                if !rim && x >= x0 + edge && x < x1 - edge {
                    x = x1 - edge;
                    continue;
                }
                let dx = corner(x, x0, x1, rad);
                let near = ((x - x0).min(x1 - 1 - x)).min((y - y0).min(y1 - 1 - y)) as f32;
                let inner = if dx > 0. && dy > 0. {
                    (rad - thick - dx.hypot(dy) + 0.5).clamp(0., 1.)
                } else {
                    (near + 1. - thick).clamp(0., 1.)
                };
                let cover = coverage(dx, dy, rad) - inner;
                if cover > 0. {
                    let p = &mut line[(x - left) as usize];
                    *p = mix(*p, rgb, (cover * alpha as f32) as u32);
                }
                x += 1;
            }
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
/// Distance of a pixel centre into the rounded part of an axis.
#[inline]
fn corner(v: i32, a: i32, b: i32, rad: f32) -> f32 {
    let c = v as f32 + 0.5;
    (a as f32 + rad - c).max(c - (b as f32 - rad)).max(0.)
}
#[inline]
fn coverage(dx: f32, dy: f32, rad: f32) -> f32 {
    if dx > 0. && dy > 0. {
        (rad - dx.hypot(dy) + 0.5).clamp(0., 1.)
    } else {
        1.
    }
}

struct Art {
    aurora: bool,
    w: i32,
    h: i32,
    bits: Vec<u32>,
}
/// Fonts and scaled artwork, kept between paints.
#[derive(Default)]
pub struct Fonts {
    art: Vec<Art>,
    cache: HashMap<(i32, bool, bool, u8), HFONT>,
    /// Text widths in pixels by font. Labels repeat on every repaint.
    widths: HashMap<(i32, bool, u8), HashMap<String, i32>>,
    pub arabic: bool,
    pub han: bool,
}
impl Fonts {
    pub unsafe fn get(&mut self, sz: i32, bold: bool, icon: bool) -> HFONT {
        *self
            .cache
            .entry((sz, bold, icon, self.arabic as u8 + 2 * self.han as u8))
            .or_insert_with(|| {
                CreateFontW(
                    -sz,
                    0,
                    0,
                    0,
                    if bold { 700 } else { 400 },
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    // Coloured fringes are visible on thin glyphs, so icons use greyscale.
                    if icon { 4 } else { 5 },
                    0,
                    wide(if icon {
                        icon_family()
                    } else if self.arabic {
                        "Nava Farsi"
                    } else if self.han {
                        "Nava Han"
                    } else {
                        "Nava Sans"
                    })
                    .as_ptr(),
                )
            })
    }
    fn art(&mut self, aurora: bool, w: i32, h: i32) -> Option<&Art> {
        if let Some(i) = self
            .art
            .iter()
            .position(|a| (a.aurora, a.w, a.h) == (aurora, w, h))
        {
            return self.art.get(i);
        }
        let bits = unsafe { scale_art(aurora, w, h) }?;
        // One stage-sized picture plus a handful of thumbnails is all that is ever visible.
        let big = |w: i32| w > 480;
        if big(w) {
            self.art.retain(|a| !big(a.w));
        } else if self.art.len() > 8 {
            self.art.retain(|a| big(a.w));
        }
        self.art.push(Art { aurora, w, h, bits });
        self.art.last()
    }
    /// Forget pictures that can be read again, for example when minimized.
    pub fn trim(&mut self) {
        self.art = Vec::new();
        self.widths = HashMap::new();
    }
}
impl Drop for Fonts {
    fn drop(&mut self) {
        for f in self.cache.values() {
            unsafe {
                DeleteObject(*f);
            }
        }
    }
}
fn icon_family() -> &'static str {
    static FLUENT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *FLUENT.get_or_init(|| {
        std::path::PathBuf::from(
            std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()),
        )
        .join(r"Fonts\SegoeIcons.ttf")
        .is_file()
    }) {
        "Segoe Fluent Icons"
    } else {
        "Segoe MDL2 Assets"
    }
}
/// The part of a picture that fills w × h, a little below the middle.
fn cover(iw: i32, ih: i32, w: i32, h: i32) -> R {
    let sw = (ih as i64 * w as i64 / h as i64).min(iw as i64) as i32;
    let sh = (iw as i64 * h as i64 / w as i64).min(ih as i64) as i32;
    R((iw - sw) / 2, (ih - sh) * 3 / 5, sw.max(1), sh.max(1))
}
unsafe fn scale_art(aurora: bool, w: i32, h: i32) -> Option<Vec<u32>> {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let file = if aurora {
        artwork().with_file_name("Aurora.bmp")
    } else {
        artwork()
    };
    let img = LoadImageW(
        ptr::null_mut(),
        wide(&file.to_string_lossy()).as_ptr(),
        IMAGE_BITMAP,
        0,
        0,
        LR_LOADFROMFILE | LR_CREATEDIBSECTION,
    );
    if img.is_null() {
        return None;
    }
    let mut info: BITMAP = std::mem::zeroed();
    GetObjectW(
        img,
        std::mem::size_of::<BITMAP>() as i32,
        (&mut info as *mut BITMAP).cast(),
    );
    let mut result = None;
    if let Some(to) = Surface::new(R(0, 0, w, h)) {
        let from = CreateCompatibleDC(to.dc);
        let old = SelectObject(from, img);
        let R(x, y, sw, sh) = cover(info.bmWidth, info.bmHeight, w, h);
        SetStretchBltMode(to.dc, HALFTONE);
        SetBrushOrgEx(to.dc, 0, 0, ptr::null_mut());
        StretchBlt(to.dc, 0, 0, w, h, from, x, y, sw, sh, SRCCOPY);
        to.pending.set(true);
        result = Some(to.pixels().to_vec());
        SelectObject(from, old);
        DeleteDC(from);
    }
    DeleteObject(img);
    result
}

/// A live level strip. It repaints alone, without the page around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meter {
    pub r: R,
    pub channel: usize,
    pub bg: u32,
    pub on: bool,
}
pub struct Canvas<'a> {
    pub to: &'a Surface,
    /// Physical window width and pixels per logical unit.
    pub pw: i32,
    pub s: f32,
    pub w: i32,
    pub h: i32,
    pub rtl: bool,
    pub p: Palette,
    pub hits: Vec<(R, Act)>,
    pub meters: Vec<Meter>,
    pub hover: Option<Act>,
    pub press: Option<Act>,
    pub fonts: &'a mut Fonts,
    pub view: R,
    pub progress: f32,
    pub glide: Option<(Act, f32)>,
    /// Labels that did not fit, collected by the layout check only.
    pub clipped: Option<Vec<String>>,
}
#[derive(Clone, Copy, PartialEq)]
enum TextMode {
    Start,
    Center,
    End,
    Icon,
}
impl<'a> Canvas<'a> {
    pub fn new(
        to: &'a Surface,
        fonts: &'a mut Fonts,
        p: Palette,
        s: f32,
        (pw, ph): (i32, i32),
        rtl: bool,
    ) -> Self {
        Self {
            to,
            pw,
            s,
            w: (pw as f32 / s).round() as i32,
            h: (ph as f32 / s).round() as i32,
            rtl,
            p,
            hits: vec![],
            meters: vec![],
            hover: None,
            press: None,
            fonts,
            view: R::default(),
            progress: 1.,
            glide: None,
            clipped: None,
        }
    }
    pub fn px(&self, r: R) -> R {
        device(r, self.s, self.pw, self.rtl)
    }
    pub fn clear(&self, rgb: u32) {
        self.to.shape(self.to.area, 0., |_| 256, |_, _| rgb)
    }
    pub fn fill(&self, r: R, bg: u32, rad: i32) {
        self.wash(r, bg, 1., rad)
    }
    /// A translucent fill.
    pub fn wash(&self, r: R, bg: u32, alpha: f32, rad: i32) {
        let a = (alpha * 256.) as u32;
        self.to
            .shape(self.px(r), rad as f32 * self.s, |_| a, |_, _| bg)
    }
    /// Darken a picture towards its lower edge so that text stays readable.
    pub fn scrim(&self, r: R, from: f32, to: f32, rad: i32) {
        let p = self.px(r);
        let k = |y: i32| {
            let t = (y - p.1) as f32 / p.3.max(1) as f32;
            let t = t * t * (3. - 2. * t);
            ((from + (to - from) * t) * 256.) as u32
        };
        self.to.shape(p, rad as f32 * self.s, k, |_, _| 0x0b0c0d)
    }
    pub fn stroke(&self, r: R, bg: u32, edge: u32, rad: i32) {
        self.fill(r, bg, rad);
        if edge != bg {
            self.edge(r, edge, 1., rad, 1.);
        }
    }
    pub fn edge(&self, r: R, rgb: u32, alpha: f32, rad: i32, thick: f32) {
        let t = (thick * self.s).round().max(1.);
        self.to.outline(
            self.px(r),
            rad as f32 * self.s,
            t,
            rgb,
            (alpha * 256.) as u32,
        )
    }
    pub fn card(&self, r: R) {
        self.stroke(r, self.p.card, blend(self.p.card, self.p.line, 0.8), 16)
    }
    pub fn rule(&self, x: i32, y: i32, w: i32) {
        let p = self.px(R(x, y, w, 1));
        let p = R(p.0, p.1, p.2, (self.s.round() as i32).max(1));
        let c = self.p.line;
        self.to.shape(p, 0., |_| 256, |_, _| c)
    }
    pub fn picture(&mut self, r: R, aurora: bool, rad: i32) {
        let p = self.px(r);
        if p.2 <= 0 || p.3 <= 0 || !p.meets(self.to.area) {
            return;
        }
        let to = self.to;
        let rad = rad as f32 * self.s;
        if let Some(a) = self.fonts.art(aurora, p.2, p.3) {
            to.shape(
                p,
                rad,
                |_| 256,
                |x, y| a.bits[((y - p.1) * p.2 + x - p.0) as usize],
            )
        }
    }
    fn write(&mut self, r: R, s: &str, sz: i32, bold: bool, col: u32, mode: TextMode) {
        let icon = mode == TextMode::Icon;
        let p = self.px(r);
        if s.is_empty() || p.2 <= 0 {
            return;
        }
        if let Some(list) = self.clipped.as_ref() {
            if !icon && !list.iter().any(|v| v == s) && self.measure(s, sz, bold) > r.2 + 1 {
                self.clipped.as_mut().unwrap().push(s.to_owned());
            }
        }
        if !p.meets(self.to.area) {
            return;
        }
        unsafe {
            let dc = self.to.dc;
            let mut rect = p.rect();
            let old = SelectObject(dc, self.font(sz, bold, icon));
            if self.fonts.arabic && !icon {
                // Vazirmatn reserves more room below the baseline than above it.
                let dy = (sz as f32 * self.s * 0.07).round() as i32;
                rect.top += dy;
                rect.bottom += dy;
            }
            SetTextColor(dc, color(col));
            let align = match mode {
                TextMode::Center | TextMode::Icon => DT_CENTER,
                TextMode::Start if self.rtl => DT_RIGHT,
                TextMode::End if !self.rtl => DT_RIGHT,
                _ => DT_LEFT,
            };
            let rtl = if !icon && has_arabic(s) {
                DT_RTLREADING
            } else {
                0
            };
            DrawTextW(
                dc,
                wide(s).as_ptr(),
                -1,
                &mut rect,
                align | rtl | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            SelectObject(dc, old);
            self.to.pending.set(true);
        }
    }
    unsafe fn font(&mut self, sz: i32, bold: bool, icon: bool) -> HFONT {
        let sz = sz + (self.rtl && !icon) as i32;
        self.fonts
            .get((sz as f32 * self.s).round() as i32, bold, icon)
    }
    /// Width of one line in logical units.
    pub fn measure(&mut self, s: &str, sz: i32, bold: bool) -> i32 {
        let px = ((sz + self.rtl as i32) as f32 * self.s).round() as i32;
        let script = self.fonts.arabic as u8 + 2 * self.fonts.han as u8;
        let known = self.fonts.widths.entry((px, bold, script)).or_default();
        if let Some(w) = known.get(s) {
            return (*w as f32 / self.s).ceil() as i32;
        }
        unsafe {
            let dc = self.to.dc;
            let old = SelectObject(dc, self.font(sz, bold, false));
            let text = wide(s);
            let mut size = SIZE { cx: 0, cy: 0 };
            GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32 - 1, &mut size);
            SelectObject(dc, old);
            let known = self.fonts.widths.entry((px, bold, script)).or_default();
            if known.len() > 200 {
                known.clear();
            }
            known.insert(s.to_owned(), size.cx);
            (size.cx as f32 / self.s).ceil() as i32
        }
    }
    /// Wrapped text. Returns nothing, the box clips with an ellipsis.
    pub fn para(&mut self, r: R, s: &str, sz: i32, col: u32) {
        let p = self.px(r);
        if !p.meets(self.to.area) {
            return;
        }
        unsafe {
            let dc = self.to.dc;
            let mut rect = p.rect();
            let old = SelectObject(dc, self.font(sz, false, false));
            SetTextColor(dc, color(col));
            DrawTextW(
                dc,
                wide(s).as_ptr(),
                -1,
                &mut rect,
                DT_WORDBREAK
                    | DT_NOPREFIX
                    | DT_EDITCONTROL
                    | DT_END_ELLIPSIS
                    | if self.rtl {
                        DT_RIGHT | DT_RTLREADING
                    } else {
                        0
                    },
            );
            SelectObject(dc, old);
            self.to.pending.set(true);
        }
    }
    pub fn text(&mut self, r: R, s: &str, sz: i32, bold: bool, col: u32) {
        self.write(r, s, sz, bold, col, TextMode::Start)
    }
    pub fn mid(&mut self, r: R, s: &str, sz: i32, bold: bool, col: u32) {
        self.write(r, s, sz, bold, col, TextMode::Center)
    }
    pub fn end(&mut self, r: R, s: &str, sz: i32, bold: bool, col: u32) {
        self.write(r, s, sz, bold, col, TextMode::End)
    }
    pub fn icon(&mut self, r: R, glyph: u32, sz: i32, col: u32) {
        let mut buf = [0u8; 4];
        let s = char::from_u32(glyph)
            .unwrap_or(' ')
            .encode_utf8(&mut buf)
            .to_owned();
        self.write(r, &s, sz, false, col, TextMode::Icon)
    }
    /// An icon and its label, centred together with a fixed gap.
    pub fn tag(&mut self, r: R, glyph: u32, s: &str, sz: i32, tone: u32, ink: u32) {
        let gap = 26;
        let room = r.2 - 16 - gap;
        let w = self.measure(s, sz, true).min(room) + 1;
        let x = r.0 + (r.2 - w - gap) / 2;
        self.icon(R(x, r.1, 18, r.3), glyph, 16, tone);
        self.text(R(x + gap, r.1, w, r.3), s, sz, true, ink)
    }
    /// Recording dot or stop square with a label.
    pub fn signal(&mut self, r: R, stop: bool, s: &str, sz: i32, ink: u32) {
        let gap = 22;
        let w = self.measure(s, sz, true).min(r.2 - 16 - gap) + 1;
        let x = r.0 + (r.2 - w - gap) / 2;
        self.fill(
            R(x, r.1 + r.3 / 2 - 6, 12, 12),
            ink,
            if stop { 3 } else { 6 },
        );
        self.text(R(x + gap, r.1, w, r.3), s, sz, true, ink)
    }
    /// Expandable value: text on the leading edge, chevron on the trailing one.
    pub fn chevron(&mut self, r: R, down: bool, col: u32) {
        let g = if down {
            0xe70d
        } else if self.rtl {
            0xe76b
        } else {
            0xe76c
        };
        self.icon(r, g, 11, col)
    }
    pub fn heat(&self, a: Act) -> f32 {
        if self.press == Some(a) {
            1.4
        } else if self.hover == Some(a) {
            self.progress
        } else {
            0.
        }
    }
    /// Register a control and paint its surface, returning whether it is hot.
    pub fn button(&mut self, r: R, a: Act, base: u32, hot: u32, rad: i32) -> bool {
        let on = self.hit(r, a);
        let heat = self.heat(a);
        let mut c = blend(base, hot, heat);
        if heat > 1. {
            c = blend(c, self.p.bg, 0.16);
        }
        self.fill(r, c, rad);
        on
    }
    pub fn switch(&self, act: Act, r: R, on: bool) {
        let R(x, y, w, h) = r;
        let mut pos = if on { 1. } else { 0. };
        if let Some((a, t)) = self.glide {
            if a == act {
                pos = if on { t } else { 1. - t };
            }
        }
        let p = self.p;
        self.fill(r, blend(p.line, p.accent, pos), h / 2);
        self.fill(
            R(
                x + 3 + ((w - h) as f32 * pos).round() as i32,
                y + 3,
                h - 6,
                h - 6,
            ),
            blend(p.dim, p.card, pos),
            h / 2 - 3,
        );
    }
    pub fn hit(&mut self, r: R, a: Act) -> bool {
        self.hits.push((r, a));
        self.hover == Some(a)
    }
    pub fn tool(&mut self, r: R, a: Act, g: u32) {
        let p = self.p;
        let hot = self.hit(r, a);
        let heat = self.heat(a);
        if heat > 0. {
            self.wash(r, p.raised, heat.min(1.), 10)
        }
        self.icon(r, g, 16, if hot { p.ink } else { p.dim })
    }
    /// Keyboard focus.
    pub fn ring(&self, r: R) {
        self.edge(
            R(r.0 - 3, r.1 - 3, r.2 + 6, r.3 + 6),
            self.p.accent,
            1.,
            13,
            2.,
        )
    }
    /// The bars of the Nava mark, used as the level meter everywhere.
    pub fn level(&self, m: Meter, value: u32) {
        let p = self.p;
        let r = self.px(m.r);
        self.to.shape(r, 0., |_| 256, |_, _| m.bg);
        let bar = (3. * self.s).round() as i32;
        let step = bar * 2;
        let n = (r.2 + bar) / step;
        let level = if m.on { value.min(100) as i32 } else { 0 };
        for j in 0..n {
            let at = j * 100 / n;
            let c = if at >= level {
                p.line
            } else if at >= 92 {
                p.red
            } else if at >= 72 {
                p.warm
            } else {
                p.accent
            };
            let x = if self.rtl {
                r.0 + r.2 - bar - j * step
            } else {
                r.0 + j * step
            };
            self.to
                .shape(R(x, r.1, bar, r.3), bar as f32 / 2., |_| 256, |_, _| c);
        }
    }
}
fn has_arabic(s: &str) -> bool {
    s.chars().any(|c| ('\u{0600}'..='\u{06ff}').contains(&c))
}
pub fn input_icon(i: &Input) -> u32 {
    match i {
        Input::Game => 0xe7fc,
        Input::Display => 0xe7f4,
        Input::Window => 0xe737,
        Input::Camera => 0xe714,
        _ => 0xeb9f,
    }
}

#[cfg(test)]
fn contrast(a: u32, b: u32) -> f64 {
    let lum = |rgb: u32| {
        let linear = |x: u32| {
            let v = (x & 255) as f64 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(rgb >> 16) + 0.7152 * linear(rgb >> 8) + 0.0722 * linear(rgb)
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
#[test]
fn record_label_has_readable_white_text_in_all_themes() {
    for theme in 0..3 {
        let c = contrast(palette(theme).red, 0xffffff);
        assert!(c >= 4.5, "Theme {theme}: {c}");
    }
}
#[test]
fn text_roles_are_readable_on_every_surface() {
    for theme in 0..3 {
        let p = palette(theme);
        for (name, fg, surfaces) in [
            ("ink", p.ink, vec![p.bg, p.card, p.raised, p.tint]),
            ("dim", p.dim, vec![p.bg, p.card, p.raised, p.tint]),
            ("accent", p.accent, vec![p.bg, p.card, p.raised, p.tint]),
        ] {
            for bg in surfaces {
                let c = contrast(fg, bg);
                assert!(c >= 4.5, "Theme {theme} {name} on {bg:06x}: {c:.2}");
            }
        }
    }
}
#[test]
fn scaled_neighbours_meet_and_mirror_exactly() {
    for s in [1., 1.25, 1.5, 1.75, 2.] {
        let width = (1304. * s) as i32;
        for x in 0..200 {
            let a = device(R(x, 0, 7, 9), s, width, false);
            let b = device(R(x + 7, 0, 5, 9), s, width, false);
            assert_eq!(a.0 + a.2, b.0);
            let m = device(R(x, 0, 7, 9), s, width, true);
            assert_eq!(m.0 + m.2, width - a.0);
            assert_eq!(m.2, a.2);
        }
    }
}
#[test]
fn shapes_stay_inside_their_surface_and_round_corners() {
    unsafe {
        let s = Surface::new(R(10, 10, 40, 40)).unwrap();
        s.shape(R(0, 0, 100, 100), 0., |_| 256, |_, _| 0x202020);
        s.shape(R(12, 12, 20, 20), 8., |_| 256, |_, _| 0xffffff);
        s.outline(R(-5, -5, 90, 90), 9., 2., 0xff0000, 256);
        let at = |x: i32, y: i32| s.pixels()[((y - 10) * 40 + x - 10) as usize];
        assert_eq!(at(12, 12), 0x202020);
        assert_eq!(at(22, 12), 0xffffff);
        assert_eq!(at(22, 22), 0xffffff);
        assert_eq!(at(32, 22), 0x202020);
        let soft = at(14, 14) & 255;
        assert!(soft > 0x20 && soft <= 0xff);
        assert!(Surface::new(R(0, 0, 0, 5)).is_none());
    }
}
#[test]
fn artwork_crop_keeps_the_target_shape() {
    for (w, h) in [(900, 500), (300, 90), (90, 300), (48, 40)] {
        let R(x, y, cw, ch) = cover(1672, 941, w, h);
        assert!(x >= 0 && y >= 0 && x + cw <= 1672 && y + ch <= 941);
        let ratio = (cw as f32 / ch as f32) / (w as f32 / h as f32);
        assert!((ratio - 1.).abs() < 0.03, "{ratio}");
    }
}
#[test]
fn blending_reaches_both_ends() {
    assert_eq!(blend(0x102030, 0xffeedd, 0.), 0x102030);
    assert_eq!(blend(0x102030, 0xffeedd, 1.), 0xffeedd);
    assert_eq!(blend(0x102030, 0xffeedd, 7.), 0xffeedd);
}
