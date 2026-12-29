use crate::{ffi::*, model::*};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    ptr,
    sync::atomic::{AtomicI32, AtomicU32, Ordering},
    time::{Duration, Instant},
};
use windows_sys::Win32::System::{
    LibraryLoader::SetDllDirectoryW, SystemInformation::GetLocalTime,
};
const START_MODULES: [&str; 2] = ["obs-ffmpeg", "obs-nvenc"];
fn needs_title_warmup(cfg: &Config) -> bool {
    cfg.quick.is_none()
        && cfg
            .scenes
            .iter()
            .any(|scene| scene.caption == DEFAULT_CAPTION)
}
pub const NV: &str = "obs_nvenc_h264_tex";
pub const X264: &str = "obs_x264";
pub const SOUND: [&str; 2] = ["wasapi_output_capture", "wasapi_input_capture"];
pub static LEVEL: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
unsafe extern "C" fn meter(ctx: P, _: *const f32, peak: *const f32, _: *const f32) {
    let level = (*peak).max(*peak.add(1));
    LEVEL[ctx as usize].store(
        ((level + 60.) * 100. / 60.).clamp(0., 100.) as u32,
        Ordering::Relaxed,
    );
}
unsafe extern "C" fn render(ctx: P, w: u32, h: u32) {
    let (cw, ch) = canvas_size(ctx as usize as u32);
    gs_ortho(0., cw as f32, 0., ch as f32, -100., 100.);
    gs_set_viewport(0, 0, w as i32, h as i32);
    obs_render_main_texture()
}
struct Data(P);
impl Data {
    unsafe fn new(v: Value) -> Self {
        Self(obs_data_create_from_json(c(&v.to_string()).as_ptr()))
    }
}
impl Drop for Data {
    fn drop(&mut self) {
        unsafe { obs_data_release(self.0) }
    }
}
unsafe fn latest(id: &str) -> String {
    need(provider(id));
    let val = string(obs_get_latest_input_type_id(c(id).as_ptr()));
    if val.is_empty() {
        id.to_owned()
    } else {
        val
    }
}
pub unsafe fn options(id: &str, key: &str) -> Vec<(String, String)> {
    let mut list = Vec::new();
    let props = obs_get_source_properties(c(&latest(id)).as_ptr());
    if !props.is_null() {
        let prop = obs_properties_get(props, c(key).as_ptr());
        if !prop.is_null() {
            for i in 0..obs_property_list_item_count(prop) {
                let value = string(obs_property_list_item_string(prop, i));
                if !value.is_empty() && value != "DUMMY" {
                    list.push((string(obs_property_list_item_name(prop, i)), value))
                }
            }
        }
        obs_properties_destroy(props)
    }
    list
}
unsafe fn source(id: &str, v: Value) -> Result<P, String> {
    let id = latest(id);
    let s = obs_source_create_private(c(&id).as_ptr(), ptr::null(), Data::new(v).0);
    if s.is_null() {
        Err(format!("Source unavailable • {id}"))
    } else {
        Ok(s)
    }
}
unsafe fn layer(scene: P, id: &str, v: Value, x: f32, y: f32, w: f32, h: f32) -> Result<P, String> {
    let s = source(id, v)?;
    // DirectShow devices may supply embedded audio. Only the two mixer
    // inputs are allowed to send audio to the output.
    obs_source_set_muted(s, true);
    obs_source_set_audio_mixers(s, 0);
    let item = obs_scene_add(scene, s);
    obs_source_release(s);
    if item.is_null() {
        return Err(id.into());
    }
    obs_sceneitem_set_bounds_type(item, 2);
    obs_sceneitem_set_bounds(item, [w, h].as_ptr());
    obs_sceneitem_set_pos(item, [x, y].as_ptr());
    Ok(s)
}
use crate::recovery::{unique, Action, Gate};

fn can_sample_canvas(sc: &Scene) -> bool {
    sc.kind == Input::Game && sc.caption.is_empty() && sc.camera.is_empty()
}
struct GameWatch {
    primary: P,
    candidate: P,
    window: P,
    gate: Gate,
    start: Instant,
}
impl GameWatch {
    unsafe fn open(source: P, canvas: bool) -> Self {
        Self {
            primary: nava_probe_open(source, canvas),
            candidate: NIL,
            window: NIL,
            gate: Gate::default(),
            start: Instant::now(),
        }
    }
    unsafe fn stop_check(&mut self) {
        if !self.window.is_null() {
            nava_probe_close(self.candidate);
            self.candidate = NIL;
            obs_source_dec_showing(self.window);
            obs_source_release(self.window);
            self.window = NIL;
        }
    }
    unsafe fn exact_window(id: &str) -> bool {
        use crate::recovery::{fits, names};
        use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
        // Some GPUs pad off-screen portions of OpenGL windows with black.
        // Never hand the stream to an incomplete or minimized client area.
        let Some((title, class)) = names(id) else {
            return false;
        };
        let hwnd = FindWindowW(wide(&class).as_ptr(), wide(&title).as_ptr());
        let mut r: RECT = std::mem::zeroed();
        let mut pt: POINT = std::mem::zeroed();
        let mut mon: MONITORINFO = std::mem::zeroed();
        mon.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if hwnd.is_null()
            || IsIconic(hwnd) != 0
            || IsWindowVisible(hwnd) == 0
            || GetClientRect(hwnd, &mut r) == 0
            || ClientToScreen(hwnd, &mut pt) == 0
            || GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL), &mut mon) == 0
        {
            return false;
        }
        let m = mon.rcMonitor;
        if !fits(
            [
                pt.x,
                pt.y,
                pt.x.saturating_add(r.right),
                pt.y.saturating_add(r.bottom),
            ],
            [m.left, m.top, m.right, m.bottom],
        ) {
            return false;
        }
        let windows = options("window_capture", "window");
        unique(
            id,
            &windows
                .iter()
                .map(|(_, value)| value.as_str())
                .collect::<Vec<_>>(),
        )
    }
    unsafe fn start_check(&mut self, cfg: &Config) -> bool {
        let id = &cfg.current().id;
        if !Self::exact_window(id) {
            return false;
        }
        let Ok(w) = source(
            "window_capture",
            json!({"window":id,"priority":0,"method":2,"cursor":cfg.cursor,"client_area":true,"capture_audio":false}),
        ) else {
            return false;
        };
        obs_source_set_muted(w, true);
        obs_source_set_audio_mixers(w, 0);
        obs_source_inc_showing(w);
        self.window = w;
        self.candidate = nava_probe_open(w, false);
        !self.candidate.is_null()
    }
    unsafe fn poll(&mut self, cfg: &Config, scene: P, base: P) -> Option<P> {
        let now = self.start.elapsed().as_millis() as u64;
        let main = nava_probe_read(self.primary);
        let alt = nava_probe_read(self.candidate);
        match self.gate.step(main, alt, now) {
            Action::Wait => return None,
            Action::Check => {
                eprintln!("Nava game: checking stationary frames");
                if self.start_check(cfg) {
                    return None;
                }
            }
            Action::Cancel => {}
            Action::Switch => {
                let (w, h) = canvas_size(cfg.height);
                if Self::exact_window(&cfg.current().id)
                    && nava_probe_read(self.primary) as u16 == main as u16
                    && nava_switch_game(scene, base, self.window, w, h)
                {
                    eprintln!("Nava game: recovered through matching moving window");
                    return Some(self.window);
                }
            }
        }
        self.stop_check();
        self.gate.reset_check(now);
        None
    }
}
impl Drop for GameWatch {
    fn drop(&mut self) {
        unsafe {
            self.stop_check();
            nava_probe_close(self.primary);
        }
    }
}
impl Engine {
    pub unsafe fn guard_game(&mut self, cfg: &Config) -> bool {
        if !self.busy()
            || self.base.is_null()
            || cfg.current().kind != Input::Game
            || self.recovered
        {
            self.watch = None;
            return false;
        }
        let guard = self
            .watch
            .get_or_insert_with(|| GameWatch::open(self.base, can_sample_canvas(cfg.current())));
        if let Some(window) = guard.poll(cfg, self.scene, self.base) {
            // The scene owns the promoted window before the extra showing ref is released.
            self.base = window;
            self.recovered = true;
            self.watch = None;
            return true;
        }
        false
    }
}

pub struct Engine {
    watch: Option<GameWatch>,
    recovered: bool,
    pub nv: bool,
    initialized: bool,
    wall: P,
    aurora: P,
    caption: P,
    caption_lang: usize,
    scene: P,
    canvas_height: u32,
    pub base: P,
    display: P,
    dims: (u32, u32),
    mode: Mode,
    loaded: bool,
    sounds: [P; 2],
    meters: [P; 2],
    pub output: Option<Output>,
    pub stream: Option<Output>,
    pub art: PathBuf,
}
fn compatible_engine(version: u32, id: &str) -> bool {
    version == 0x21000003 && id == "Nava Engine 3.1 / libobs 33.0.3"
}
pub fn obs_root() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("runtime")
}
pub fn canvas_size(height: u32) -> (u32, u32) {
    (height * 16 / 9, height)
}
/// Canvas width, height and frame rate.
type Mode = (u32, u32, u32);
/// libobs composites every frame even without a source. While nothing is
/// captured, shown or encoded it runs on this small, slow canvas instead.
/// Its frame timer spins for about a millisecond per frame, so the rate is
/// what costs. Waking takes at most one of these frames.
const REST: Mode = (256, 144, 5);
fn full(cfg: &Config) -> Mode {
    let (w, h) = canvas_size(cfg.height);
    (w, h, cfg.fps)
}
/// Whether the compositor has to run at the configured format.
fn needs_video(still: bool, hidden: bool, pending: bool, busy: bool) -> bool {
    busy || (!still && (!hidden || pending))
}
unsafe fn video((width, height, fps): Mode) -> Result<(), String> {
    let mut info = Video {
        module: c"libobs-d3d11".as_ptr(),
        fps,
        den: 1,
        width,
        height,
        out_w: width,
        out_h: height,
        format: 2,
        adapter: 0,
        gpu: true,
        space: 2,
        range: 1,
        scale: 2,
    };
    let r = obs_reset_video(&mut info);
    if r == 0 {
        Ok(())
    } else {
        Err(format!("Direct3D 11 • {r}"))
    }
}
impl Engine {
    /// The recorder shell has no compositor, device graph or audio thread.
    /// No library functions may run until a capture action initializes it.
    pub fn standby(cfg: &Config) -> Self {
        Self {
            initialized: false,
            watch: None,
            recovered: false,
            nv: false,
            wall: NIL,
            aurora: NIL,
            caption: NIL,
            caption_lang: cfg.language,
            scene: NIL,
            canvas_height: cfg.height,
            base: NIL,
            display: NIL,
            dims: (0, 0),
            mode: REST,
            loaded: false,
            sounds: [NIL; 2],
            meters: [NIL; 2],
            output: None,
            stream: None,
            art: artwork(),
        }
    }
    pub unsafe fn wake(&mut self, cfg: &Config) -> Result<(), String> {
        if !self.initialized {
            let mut quiet = cfg.clone();
            quiet.muted = [true, true];
            *self = Self::new(&quiet, data_dir())?;
        }
        self.load();
        Ok(())
    }
    pub unsafe fn new(cfg: &Config, dir: PathBuf) -> Result<Self, String> {
        let root = obs_root();
        let bin = root.join("bin/64bit");
        std::env::set_current_dir(&bin).map_err(|e| e.to_string())?;
        SetDllDirectoryW(wide(&bin.to_string_lossy()).as_ptr());
        std::env::set_var(
            "PATH",
            format!(
                "{};{}",
                bin.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        );
        load(&wide(&bin.join("obs.dll").to_string_lossy()))?;
        if !compatible_engine(obs_get_version(), &string(nava_engine_id())) {
            return Err("Nava Engine 3.1 requires its matching 33.0.3 runtime".into());
        }
        let art = if std::env::args().nth(1).as_deref() == Some("--check")
            && std::env::args().any(|a| a == "--fixture")
        {
            dir.join("dusk.bmp")
        } else {
            artwork()
        };
        if !art.is_file() {
            return Err("Nava • assets/Coast.bmp".into());
        }
        if !obs_startup(c"en-US".as_ptr(), c(&dir.to_string_lossy()).as_ptr(), NIL) {
            return Err("obs_startup".into());
        }
        let mut e = Self::standby(cfg);
        e.initialized = true;
        e.art = art;
        video(REST)?;
        if !obs_reset_audio([48000u32, 2].as_ptr()) {
            return Err("Audio • 48 kHz".into());
        }
        if cfg.quick.is_none() {
            e.apply(cfg)?;
        }
        for i in 0..2 {
            e.sound(cfg, i)?
        }
        Ok(e)
    }
    pub fn full_size(&self) -> bool {
        self.mode != REST
    }
    pub fn loaded(&self) -> bool {
        self.loaded
    }
    /// Probe encoders on first use. Capture plugins load only on source requests.
    pub unsafe fn load(&mut self) {
        if std::mem::replace(&mut self.loaded, true) {
            return;
        }
        for id in START_MODULES {
            need(id);
        }
        obs_post_load_modules();
        let mut i = 0;
        let mut enc = ptr::null();
        while obs_enum_encoder_types(i, &mut enc) {
            self.nv |= string(enc) == NV;
            i += 1;
        }
    }
    unsafe fn tempo(&mut self, mode: Mode) -> Result<(), String> {
        if self.mode == mode {
            return Ok(());
        }
        self.preview(NIL, 0, 0, false);
        if let Err(err) = video(mode) {
            let _ = video(self.mode);
            return Err(err);
        }
        self.mode = mode;
        Ok(())
    }
    /// Follow a changed resolution or frame rate, unless the canvas is resting.
    pub unsafe fn retune(&mut self, cfg: &Config) -> Result<(), String> {
        if self.mode == REST {
            Ok(())
        } else {
            self.tempo(full(cfg))
        }
    }
    /// Rest or wake the compositor for what the window currently needs.
    pub unsafe fn settle(&mut self, cfg: &Config, hidden: bool) -> Result<(), String> {
        if !self.initialized || self.busy() {
            return Ok(());
        }
        let on = needs_video(poster(cfg), hidden, cfg.pending, false);
        self.tempo(if on { full(cfg) } else { REST })
    }
}
/// The module that registers a source or filter type.
fn provider(id: &str) -> &'static str {
    match id {
        "monitor_capture" | "window_capture" | "game_capture" => "win-capture",
        "dshow_input" => "win-dshow",
        "text_gdiplus" => "obs-text",
        "ffmpeg_source" => "obs-ffmpeg",
        "image_source" => "image-source",
        _ if id.starts_with("wasapi_") => "win-wasapi",
        _ => "obs-filters",
    }
}
/// Load a module on first use. Everything here runs on the window thread.
unsafe fn need(id: &'static str) -> bool {
    static READY: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut ready = READY.lock().unwrap();
    if !ready.contains(&id) {
        if !module(id) {
            return false;
        }
        ready.push(id);
    }
    true
}
unsafe fn module(id: &str) -> bool {
    let root = obs_root();
    let mut m = NIL;
    let path = c(&root
        .join(format!("core/{id}/{id}.dll"))
        .to_string_lossy()
        .replace('\\', "/"));
    let data = c(&root
        .join(format!("core/{id}/data"))
        .to_string_lossy()
        .replace('\\', "/"));
    let ok = obs_open_module(&mut m, path.as_ptr(), data.as_ptr()) == 0 && obs_init_module(m);
    eprintln!("{id} {ok}");
    ok
}
impl Engine {
    pub unsafe fn clear_capture(&mut self) {
        self.watch = None;
        self.recovered = false;
        nava_set_still(false);
        obs_set_output_source(0, NIL);
        if !self.scene.is_null() {
            obs_scene_release(self.scene);
        }
        self.scene = NIL;
        self.base = NIL;
    }
    pub fn ready(&self) -> bool {
        !self.base.is_null()
            && unsafe {
                obs_source_get_width(self.base) > 0 && obs_source_get_height(self.base) > 0
            }
    }
    pub fn has_preview(&self) -> bool {
        !self.display.is_null()
    }
    pub unsafe fn preview(&mut self, hwnd: P, w: u32, h: u32, on: bool) {
        if !on {
            if !self.display.is_null() {
                nava_set_preview(false);
                obs_display_destroy(self.display);
                self.display = NIL
            }
            return;
        }
        if self.display.is_null() {
            self.display = obs_display_create(
                &Display {
                    hwnd,
                    w,
                    h,
                    buffers: 2,
                    format: 5,
                    zs: 0,
                    adapter: 0,
                },
                0xff181212,
            );
            if !self.display.is_null() {
                obs_display_add_draw_callback(
                    self.display,
                    render,
                    self.canvas_height as usize as P,
                );
                nava_set_preview(true);
            }
        } else if self.dims != (w, h) {
            obs_display_resize(self.display, w, h)
        }
        self.dims = (w, h)
    }
    pub unsafe fn sound(&mut self, cfg: &Config, i: usize) -> Result<(), String> {
        let new = if cfg.muted[i] {
            NIL
        } else {
            let devices = options(SOUND[i], "device_id");
            if !devices.iter().any(|(_, id)| id == &cfg.devices[i]) {
                return Err(format!(
                    "{} · {}",
                    cfg.l("Audio mixer"),
                    cfg.l("No source found")
                ));
            }
            let v = source(SOUND[i], json!({"device_id":cfg.devices[i]}))?;
            if let Err(err) = chain(v, cfg.fx[i], cfg.gain[i]) {
                obs_source_release(v);
                return Err(err);
            }
            v
        };
        self.attach_audio(cfg, i, new);
        Ok(())
    }
    unsafe fn attach_audio(&mut self, cfg: &Config, i: usize, new: P) {
        obs_set_output_source(1 + i as u32, NIL);
        if !self.meters[i].is_null() {
            obs_volmeter_destroy(self.meters[i]);
            self.meters[i] = NIL;
        }
        if !self.sounds[i].is_null() {
            obs_source_release(self.sounds[i])
        }
        self.sounds[i] = new;
        LEVEL[i].store(0, Ordering::Relaxed);
        if !new.is_null() {
            obs_source_set_audio_mixers(new, 1);
            self.volume(cfg, i);
            obs_source_set_muted(new, false);
            let m = obs_volmeter_create(0);
            self.meters[i] = m;
            obs_volmeter_add_callback(m, meter, i as P);
            obs_volmeter_attach_source(m, new);
            obs_set_output_source(1 + i as u32, new);
        }
    }
    pub unsafe fn volume(&self, cfg: &Config, i: usize) {
        if !self.sounds[i].is_null() {
            obs_source_set_volume(self.sounds[i], cfg.vol[i] as f32 / 100.)
        }
    }
    pub unsafe fn apply(&mut self, cfg: &Config) -> Result<(), String> {
        let s = cfg.current();
        if !self.initialized {
            return if cfg.quick.is_some() && s.kind.built_in() {
                Ok(())
            } else {
                Err("Capture engine not initialized".into())
            };
        }
        if cfg.quick.is_some() && s.kind.built_in() {
            self.clear_capture();
            return self.settle(cfg, false);
        }
        if !poster(cfg) && !self.busy() {
            self.tempo(full(cfg))?;
        }
        let (cw, ch) = scene_extent(self.mode);
        let scale = ch / 1080.;
        let scene = obs_scene_create_private(ptr::null());
        if scene.is_null() {
            return Err("Scene".into());
        }
        let result = (|| -> Result<P, String> {
            let (id, key) = s.kind.plugin();
            let val = match s.kind {
                Input::Landscape => self.art.to_string_lossy().to_string(),
                Input::Display if s.id.is_empty() => options(id, key)
                    .first()
                    .ok_or("Display unavailable")?
                    .1
                    .clone(),
                Input::Picture if !std::path::Path::new(&s.id).is_file() => {
                    return Err("Image file missing".into())
                }
                _ => s.id.clone(),
            };
            let base = if s.kind.built_in() {
                let wall = if s.kind == Input::Aurora && self.art == artwork() {
                    if self.aurora.is_null() {
                        self.aurora = load_aurora()?;
                    }
                    self.aurora
                } else {
                    if self.wall.is_null() {
                        self.wall =
                            source("image_source", json!({"file":self.art,"unload":false}))?;
                    }
                    self.wall
                };
                let item = obs_scene_add(scene, wall);
                if item.is_null() {
                    return Err("Image".into());
                }
                obs_sceneitem_set_bounds_type(item, 2);
                obs_sceneitem_set_bounds(item, [cw, ch].as_ptr());
                wall
            } else {
                layer(
                    scene,
                    id,
                    json!({(key):val,"capture_mode":"window","limit_framerate":true,"capture_cursor":cfg.cursor,"cursor":cfg.cursor,"priority":0,"method":match s.kind{Input::Window=>2,Input::Display=>screen_method(cfg.method,cfg.fallback),_=>0}}),
                    0.,
                    0.,
                    cw,
                    ch,
                )?
            };
            if !s.camera.is_empty() && s.kind != Input::Camera {
                let w = cw * s.size as f32 / 100.;
                let h = w * 9. / 16.;
                let x = if s.corner.is_multiple_of(2) {
                    1880. * scale - w
                } else {
                    40. * scale
                };
                let y = if s.corner < 2 {
                    1040. * scale - h
                } else {
                    40. * scale
                };
                layer(
                    scene,
                    "dshow_input",
                    json!({"video_device_id":s.camera}),
                    x,
                    y,
                    w,
                    h,
                )?;
            }
            if !s.caption.is_empty() {
                let cached = s.caption == DEFAULT_CAPTION;
                let text = if cached {
                    if self.caption.is_null() || cfg.language != self.caption_lang {
                        let next = make_text(cfg.l("Back shortly"))?;
                        if !self.caption.is_null() {
                            obs_source_release(self.caption)
                        }
                        self.caption = next;
                        self.caption_lang = cfg.language;
                    }
                    self.caption
                } else {
                    make_text(&s.caption)?
                };
                let item = obs_scene_add(scene, text);
                if item.is_null() {
                    if !cached {
                        obs_source_release(text)
                    }
                    return Err("Caption".into());
                }
                let w = obs_source_get_width(text) as f32;
                obs_sceneitem_set_scale(item, [scale, scale].as_ptr());
                obs_sceneitem_set_pos(item, [(cw - w * scale).max(0.) / 2., 898. * scale].as_ptr());
                if !cached {
                    obs_source_release(text);
                }
            }
            Ok(base)
        })();
        match result {
            Ok(base) => {
                self.watch = None;
                self.recovered = false;
                nava_set_still(false);
                obs_set_output_source(0, obs_scene_get_source(scene));
                // Never infer that a live source is static from equal frames.
                if poster(cfg) && obs_source_get_width(base) > 0 && obs_source_get_height(base) > 0
                {
                    nava_set_still(true);
                }
                if !self.scene.is_null() {
                    obs_scene_release(self.scene)
                }
                self.canvas_height = cfg.height;
                self.scene = scene;
                self.base = base;
                Ok(())
            }
            Err(err) => {
                obs_scene_release(scene);
                Err(err)
            }
        }
    }
    pub fn encoder(&self, cfg: &Config) -> &'static str {
        if cfg.encoder == 2 || (cfg.encoder == 0 && !self.nv) {
            X264
        } else {
            NV
        }
    }
    pub unsafe fn start(
        &mut self,
        cfg: &Config,
        stream: Option<(&str, &str)>,
    ) -> Result<(), String> {
        if (if stream.is_some() {
            &self.stream
        } else {
            &self.output
        })
        .is_some()
        {
            return Err("Busy".into());
        }
        if !self.ready() {
            return Err(cfg.l("Waiting for video").into());
        }
        self.load();
        if stream.is_some() && !(need("obs-outputs") && need("rtmp-services")) {
            return Err("RTMP unavailable".into());
        }
        if self.encoder(cfg) == X264 {
            need("obs-x264");
        }
        if !self.busy() {
            // Resolve the stock title and bundled still before any encoder is running.
            // Never open a future user-selected camera, file or monitor in advance.
            if needs_title_warmup(cfg) && self.caption.is_null() {
                if let Ok(title) = make_text(cfg.l("Back shortly")) {
                    self.caption = title;
                    self.caption_lang = cfg.language;
                }
            }
            if cfg.quick.is_none()
                && self.art == artwork()
                && self.aurora.is_null()
                && cfg.scenes.iter().any(|scene| scene.kind == Input::Aurora)
            {
                self.aurora = load_aurora().unwrap_or(NIL);
            }
            self.tempo(full(cfg))?;
        }
        let pair = if cfg.shared {
            let other = if stream.is_some() {
                &self.output
            } else {
                &self.stream
            };
            if let Some(o) = other {
                if o.paused.is_some() {
                    return Err(cfg.l("Resume recording first").into());
                }
                if o.stopping.is_some()
                    || !obs_output_active(o.raw)
                    || (o.live && o.state() != "Live")
                {
                    return Err(cfg.l("Wait for the other output").into());
                }
                Some(o.raw)
            } else {
                None
            }
        } else {
            None
        };
        let arm = !cfg.muted[0] && self.sounds[0].is_null();
        if arm {
            self.sound(cfg, 0)?;
        }
        let out = match Output::start(cfg, self.encoder(cfg), stream, pair) {
            Ok(o) => o,
            Err(err) => {
                if arm {
                    self.release_desktop(cfg);
                }
                return Err(err);
            }
        };
        if stream.is_some() {
            self.stream = Some(out)
        } else {
            self.output = Some(out)
        }
        Ok(())
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        if !self.initialized {
            return;
        }
        unsafe {
            self.watch = None;
            self.output.take();
            self.stream.take();
            self.preview(NIL, 0, 0, false);
            nava_set_still(false);
            for i in 0..4 {
                obs_set_output_source(i, NIL)
            }
            for m in self.meters {
                if !m.is_null() {
                    obs_volmeter_destroy(m)
                }
            }
            for s in self.sounds {
                if !s.is_null() {
                    obs_source_release(s)
                }
            }
            if !self.scene.is_null() {
                obs_scene_release(self.scene)
            }
            if !self.aurora.is_null() {
                obs_source_release(self.aurora)
            }
            if !self.wall.is_null() {
                obs_source_release(self.wall)
            }
            if !self.caption.is_null() {
                obs_source_release(self.caption)
            }
            obs_shutdown();
        }
    }
}

fn completed(requested: bool, forced: bool, code: i32, has_data: bool) -> bool {
    requested && !forced && code == 0 && has_data
}
// Signal userdata is heap-stable and disconnected before dropping its owner.
unsafe extern "C" fn stop_result(ctx: P, data: P) {
    let mut code = 0i64;
    if calldata_get_data(data, c"code".as_ptr(), (&mut code as *mut i64).cast(), 8) {
        (*(ctx as *const AtomicI32)).store(code as i32, Ordering::Release)
    }
}

#[derive(Default)]
pub struct Transfer {
    previous: Option<(u128, u64)>,
    pub history: [Option<u32>; 30],
    durations: [u64; 30],
}
impl Transfer {
    pub fn period_secs(&self) -> u64 {
        (self.durations.iter().sum::<u64>() + 500) / 1000
    }
    pub fn count(&self) -> usize {
        self.durations.iter().filter(|v| **v != 0).count()
    }
    pub fn kbps(&self) -> Option<u32> {
        self.history[29]
    }
    fn update(&mut self, ms: u128, bytes: u64, retrying: bool) {
        let Some((then, old)) = self.previous else {
            self.previous = Some((ms, bytes));
            return;
        };
        let dt = ms.saturating_sub(then);
        if dt < 950 {
            return;
        }
        self.previous = Some((ms, bytes));
        self.durations.rotate_left(1);
        self.durations[29] = dt.min(u32::MAX as u128) as u64;
        self.history.rotate_left(1);
        self.history[29] = if retrying || bytes < old || dt > 3000 {
            None
        } else {
            Some((((bytes - old) as u128 * 8) / dt).min(u32::MAX as u128) as u32)
        };
    }
}
fn live_state(stopping: bool, retry: bool, active: bool, frames: i32) -> &'static str {
    if stopping {
        "Stopping"
    } else if retry {
        "Reconnecting"
    } else if active && frames > 0 {
        "Live"
    } else {
        "Connecting"
    }
}
// RTMP connects asynchronously. An inactive output without a stop signal
// can still be negotiating its first connection.
fn live_finished(active: bool, result: i32, stopped: Option<Duration>, joining: bool) -> bool {
    !joining && (stopped.is_some() || result != i32::MIN) && settled(active, result, stopped)
}
pub struct Output {
    cancellation: Option<std::thread::JoinHandle<()>>,
    pub transfer: Transfer,
    pub forced: bool,
    result: Box<AtomicI32>,
    pub raw: P,
    pub live: bool,
    pub path: PathBuf,
    pub since: Instant,
    pub paused: Option<Instant>,
    pub stopping: Option<Instant>,
    pub lag: u32,
    pub skips: u32,

    service: P,
}
// OBS 33 stop codes from obs-defs.h. Never include a server-supplied
// response or a key in the user-facing message.
fn stream_error(code: i32) -> &'static str {
    match code {
        -1 | -2 => "Check server URL",
        -3 => "Check stream key",
        -5 => "Connection lost",
        -8 => "Output failed",
        _ => "Connection failed",
    }
}
impl Output {
    pub fn failure_key(&self) -> &'static str {
        stream_error(self.result.load(Ordering::Acquire))
    }
    pub fn state(&self) -> &'static str {
        unsafe {
            live_state(
                self.stopping.is_some(),
                obs_output_reconnecting(self.raw),
                obs_output_active(self.raw),
                obs_output_get_total_frames(self.raw),
            )
        }
    }
    pub unsafe fn sample(&mut self) {
        self.transfer.update(
            self.since.elapsed().as_millis(),
            obs_output_get_total_bytes(self.raw),
            obs_output_reconnecting(self.raw),
        )
    }
    pub unsafe fn finished(&self) -> bool {
        if self.live {
            return live_finished(
                obs_output_active(self.raw),
                self.result.load(Ordering::Acquire),
                self.stopping.map(|t| t.elapsed()),
                self.cancelling(),
            );
        }
        settled(
            obs_output_active(self.raw),
            self.result.load(Ordering::Acquire),
            self.stopping.map(|t| t.elapsed()),
        )
    }
    pub fn succeeded(&self) -> bool {
        completed(
            self.stopping.is_some(),
            self.forced,
            self.result.load(Ordering::Acquire),
            self.live || self.path.metadata().is_ok_and(|m| m.len() > 0),
        )
    }
    fn context(&self) -> P {
        self.result.as_ref() as *const AtomicI32 as P
    }

    unsafe fn start(
        cfg: &Config,
        encoder: &str,
        stream: Option<(&str, &str)>,
        pair: Option<P>,
    ) -> Result<Self, String> {
        let live = stream.is_some();
        let mut path = PathBuf::new();
        if !live {
            std::fs::create_dir_all(&cfg.folder).map_err(|e| e.to_string())?;
            let mut t = std::mem::zeroed();
            GetLocalTime(&mut t);
            let ext = ["mkv", "mp4"][cfg.format];
            path = cfg.folder.join(format!(
                "Nava-{:04}{:02}{:02}-{:02}{:02}{:02}-{:03}.{ext}",
                t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
            ));
            if path.exists() {
                return Err("File exists".into());
            }
        }
        let out = obs_output_create(
            if live {
                c"rtmp_output"
            } else {
                c"ffmpeg_muxer"
            }
            .as_ptr(),
            if live { c"Broadcast" } else { c"Recording" }.as_ptr(),
            Data::new(json!({"path":path})).0,
            NIL,
        );
        if out.is_null() {
            return Err("Output unavailable".into());
        }
        let mut o = Self {
            raw: out,
            forced: false,
            result: Box::new(AtomicI32::new(i32::MIN)),
            live,
            path,
            since: Instant::now(),
            paused: None,
            stopping: None,
            lag: obs_get_lagged_frames(),
            skips: video_output_get_skipped_frames(obs_get_video()),

            service: NIL,
            cancellation: None,
            transfer: Transfer {
                previous: Some((0, 0)),
                ..Default::default()
            },
        };
        signal_handler_connect(
            obs_output_get_signal_handler(out),
            c"stop".as_ptr(),
            stop_result,
            o.context(),
        );
        if let Some((server, key)) = stream {
            o.service = obs_service_create(
                c"rtmp_custom".as_ptr(),
                c"Live".as_ptr(),
                Data::new(json!({"server":server,"key":key})).0,
                NIL,
            );
            if o.service.is_null() {
                return Err("RTMP service unavailable".into());
            }
            obs_output_set_service(out, o.service);
            obs_output_set_reconnect_settings(out, if cfg.retry { 3 } else { 0 }, 2);
        }
        if let Some(other) = pair {
            // Getters borrow from the still-owned output. The setters retain references.
            let v = obs_output_get_video_encoder(other);
            let a = obs_output_get_audio_encoder(other, 0);
            if v.is_null() || a.is_null() {
                return Err(cfg.l("Wait for the other output").into());
            }
            obs_output_set_video_encoder(out, v);
            obs_output_set_audio_encoder(out, a, 0);
        } else {
            let v = Data::new(output_encoding(cfg, encoder, live));
            let ve = obs_video_encoder_create(
                c(encoder).as_ptr(),
                if live { c"Live video" } else { c"Record video" }.as_ptr(),
                v.0,
                NIL,
            );
            if ve.is_null() {
                return Err(encoder.into());
            }
            obs_encoder_set_video(ve, obs_get_video());
            obs_output_set_video_encoder(out, ve);
            obs_encoder_release(ve);
            let ae = obs_audio_encoder_create(
                c"ffmpeg_aac".as_ptr(),
                if live { c"Live audio" } else { c"Record audio" }.as_ptr(),
                Data::new(json!({"bitrate":cfg.audio_rate})).0,
                0,
                NIL,
            );
            if ae.is_null() {
                return Err("AAC".into());
            }
            obs_encoder_set_audio(ae, obs_get_audio());
            obs_output_set_audio_encoder(out, ae, 0);
            obs_encoder_release(ae);
        }
        if !obs_output_start(out) {
            return Err(o.error());
        }
        Ok(o)
    }
    pub unsafe fn error(&self) -> String {
        if self.live {
            return "RTMP • Connection failed".into();
        }
        let msg = string(obs_output_get_last_error(self.raw));
        if msg.is_empty() {
            "Encoder or output unavailable".into()
        } else {
            msg
        }
    }
    pub unsafe fn pause(&mut self) {
        if !self.live
            && self.stopping.is_none()
            && obs_output_pause(self.raw, self.paused.is_none())
        {
            if let Some(p) = self.paused.take() {
                self.since += p.elapsed()
            } else {
                self.paused = Some(Instant::now())
            }
        }
    }
    pub fn elapsed(&self) -> Duration {
        self.paused
            .unwrap_or_else(Instant::now)
            .duration_since(self.since)
    }
    pub fn cancelling(&self) -> bool {
        self.cancellation
            .as_ref()
            .is_some_and(|job| !job.is_finished())
    }
    pub unsafe fn stop(&mut self) {
        if self.stopping.is_none() {
            if self.paused.is_some() {
                self.pause()
            }
            self.stopping = Some(Instant::now());
            if self.live && (!obs_output_active(self.raw) || obs_output_reconnecting(self.raw)) {
                // In libobs 33 a normal stop during initial negotiation is ignored.
                // Its force-stop may wait for the socket. Keep the UI responsive
                // and retain the output and signal data until this worker exits.
                let address = self.raw as usize;
                match std::thread::Builder::new()
                    .name("live-stop".into())
                    .spawn(move || {
                        obs_output_force_stop(address as P);
                    }) {
                    Ok(worker) => self.cancellation = Some(worker),
                    Err(_) => obs_output_force_stop(self.raw),
                }
            } else {
                obs_output_stop(self.raw)
            }
        }
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        if let Some(worker) = self.cancellation.take() {
            let _ = worker.join();
        }
        unsafe {
            if obs_output_active(self.raw) {
                obs_output_force_stop(self.raw)
            }
            signal_handler_disconnect(
                obs_output_get_signal_handler(self.raw),
                c"stop".as_ptr(),
                stop_result,
                self.context(),
            );
            obs_output_release(self.raw);
            if !self.service.is_null() {
                obs_service_release(self.service)
            }
        }
    }
}
impl Engine {
    pub fn has_meter(&self) -> bool {
        self.sounds.iter().any(|s| !s.is_null())
    }
    pub unsafe fn release_desktop(&mut self, cfg: &Config) {
        if !self.busy() && !self.sounds[0].is_null() {
            let mut off = cfg.clone();
            off.muted[0] = true;
            let _ = self.sound(&off, 0);
        }
    }
    pub fn busy(&self) -> bool {
        self.output.is_some() || self.stream.is_some()
    }
    pub unsafe fn effects(&self, cfg: &Config, i: usize) -> Result<(), String> {
        if !self.sounds[i].is_null() {
            chain(self.sounds[i], cfg.fx[i], cfg.gain[i])?
        }
        Ok(())
    }
    pub unsafe fn check_video_layer(&self, path: &std::path::Path) -> Result<(), String> {
        let sc = obs_scene_create_private(std::ptr::null());
        if sc.is_null() {
            return Err("scene".into());
        }
        let result = layer(
            sc,
            "ffmpeg_source",
            json!({"is_local_file":true,"local_file":path}),
            0.,
            0.,
            1920.,
            1080.,
        )
        .map(|v| obs_source_muted(v) && obs_source_get_audio_mixers(v) == 0);
        obs_scene_release(sc);
        if !result? {
            return Err("A video layer can bypass the mixer".into());
        }
        Ok(())
    }
    pub unsafe fn test_audio(
        &mut self,
        path: &std::path::Path,
        filters: bool,
    ) -> Result<(), String> {
        let v = source(
            "ffmpeg_source",
            json!({"is_local_file":true,"local_file":path,"looping":true,"restart_on_activate":true}),
        )?;
        if filters {
            chain(v, [true; 4], 3)?;
            if obs_source_filter_count(v) != 5 {
                return Err("filter count".into());
            }
            chain(v, [false; 4], 0)?;
            if obs_source_filter_count(v) != 0 {
                return Err("filter reset".into());
            }
            chain(v, [true; 4], 3)?;
            if obs_source_filter_count(v) != 5 {
                return Err("filter restore".into());
            }
            eprintln!("5 filters attached, reset and restored");
        }
        // The synthetic input exercises the same volume, meter and output track as WASAPI.
        self.attach_audio(&Config::default(), 0, v);
        if obs_source_get_audio_mixers(v) != 1 || obs_source_muted(v) {
            return Err("Audio routing".into());
        }
        Ok(())
    }
}

#[test]
fn runtime_is_beside_executable() {
    assert_eq!(
        obs_root(),
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join("runtime")
    );
}

// Only replace the filters owned by this channel, without restarting WASAPI.
unsafe fn chain(s: P, fx: [bool; 4], gain: i32) -> Result<(), String> {
    let definitions = [
        (
            "noise_suppress_filter_v2",
            json!({"method":"rnnoise"}),
            fx[0],
        ),
        (
            "noise_gate_filter",
            json!({"open_threshold":-42.0,"close_threshold":-49.0,"attack_time":12,"hold_time":180,"release_time":140}),
            fx[1],
        ),
        (
            "compressor_filter",
            json!({"ratio":3.0,"threshold":-18.0,"attack_time":6,"release_time":110,"output_gain":2.0}),
            fx[2],
        ),
        ("gain_filter", json!({"db":gain as f64}), gain != 0),
        (
            "limiter_filter",
            json!({"threshold":-1.0,"release_time":75}),
            fx[3],
        ),
    ];
    let mut pending = Vec::new();
    for (id, settings, enabled) in &definitions {
        if !enabled {
            continue;
        }
        need("obs-filters");
        let idc = c(id);
        let f =
            obs_source_create_private(idc.as_ptr(), idc.as_ptr(), Data::new(settings.clone()).0);
        if f.is_null()
            || string(obs_source_get_id(f)) != *id
            || obs_get_source_output_flags(idc.as_ptr()) == 0
        {
            if !f.is_null() {
                obs_source_release(f)
            }
            for prev in pending {
                obs_source_release(prev)
            }
            return Err(format!("Filter unavailable: {id}"));
        }
        pending.push(f);
    }
    for (id, _, _) in definitions {
        let f = obs_source_get_filter_by_name(s, c(id).as_ptr());
        if !f.is_null() {
            obs_source_filter_remove(s, f);
            obs_source_release(f)
        }
    }
    for f in pending {
        obs_source_filter_add(s, f);
        obs_source_release(f)
    }
    Ok(())
}

#[test]
fn report_success_only_after_clean_stop() {
    assert!(completed(true, false, 0, true));
    assert!(!completed(true, true, 0, true));
    assert!(!completed(true, false, -4, true));
    assert!(!completed(true, false, i32::MIN, true));
    assert!(!completed(false, false, 0, true));
    assert!(!completed(true, false, 0, false));
}

#[test]
fn gpu_defaults_use_real_obs_properties() {
    let s = encoding(&Config::default(), NV);
    assert_eq!(s["adaptive_quantization"], false);
    assert_eq!(s["lookahead"], false);
    assert_eq!(s["multipass"], "disabled");
    assert_eq!(s["preset"], "p4");
    assert_eq!(s["bitrate"], 8000);
    let eco = Config {
        height: 720,
        ..Config::default()
    };
    assert_eq!(encoding(&eco, NV)["preset"], "p2");
    assert_eq!(encoding(&eco, X264)["preset"], "ultrafast");
}
#[test]
fn only_static_compositions_can_skip_realtime_preview() {
    let mut c = Config::default();
    assert!(poster(&c));
    assert!(poster(&c));
    c.scene().caption = "text".into();
    assert!(!poster(&c));
    c.active = 1;
    assert!(!poster(&c));
}

const DEFAULT_CAPTION: &str = "تا چند لحظهٔ دیگر برمی‌گردیم";
unsafe fn make_text(s: &str) -> Result<P, String> {
    source(
        "text_gdiplus",
        json!({"text":s,"font":{"face":"Segoe UI","size":54,"flags":1},"outline":true,"outline_size":3,"outline_color":0x201526,"bk_opacity":55,"bk_color":0x201526}),
    )
}
pub fn poster(cfg: &Config) -> bool {
    let s = cfg.current();
    s.kind.built_in() && s.camera.is_empty() && s.caption.is_empty()
}
fn thread_limit(cfg: &Config, encoder: &str, logical: usize) -> Option<usize> {
    (cfg.height == 720 && cfg.fps <= 30 && encoder == X264 && logical >= 6).then_some(4)
}
fn screen_method(method: usize, retry: bool) -> i32 {
    if method == 2 || (method == 0 && retry) {
        1
    } else {
        2
    }
}
fn output_encoding(cfg: &Config, encoder: &str, live: bool) -> Value {
    let mut params = encoding(cfg, encoder);
    if !live && cfg.quality != 0 && !cfg.shared {
        let (mode, key) = if encoder == NV {
            ("CQP", "cqp")
        } else {
            ("CRF", "crf")
        };
        params["rate_control"] = json!(mode);
        params[key] = json!(cfg.quality);
    }
    params
}
fn encoding(cfg: &Config, encoder: &str) -> Value {
    let economy = cfg.height == 720 || cfg.fast;
    let preset = match (encoder == NV, economy) {
        (true, true) => "p2",
        (true, false) => "p4",
        (false, true) => "ultrafast",
        _ => "veryfast",
    };
    let mut params = json!({"rate_control":"CBR","bitrate":cfg.rate,"keyint_sec":cfg.keyint,"preset":preset,"lookahead":false,"multipass":"disabled","adaptive_quantization":false});
    if encoder == NV {
        params["bf"] = json!(if cfg.fast { 0 } else { 2 });
    }
    if let Some(n) = thread_limit(
        cfg,
        encoder,
        std::thread::available_parallelism().map_or(1, usize::from),
    ) {
        params["x264opts"] = json!(format!("threads={n}"));
    }
    params
}

#[test]
fn shared_pause_is_blocked_only_during_dual_output() {
    assert!(!can_pause(true, true));
    assert!(can_pause(true, false));
    assert!(can_pause(false, true));
    assert!(Config::default().shared);
}

pub fn can_pause(shared: bool, stream: bool) -> bool {
    !(shared && stream)
}

#[test]
fn compositor_rests_only_when_nothing_uses_it() {
    // still picture, hidden window, pending start, running output
    assert!(!needs_video(true, false, false, false));
    assert!(!needs_video(false, true, false, false));
    assert!(needs_video(false, false, false, false));
    assert!(needs_video(false, true, true, false));
    for hidden in [true, false] {
        assert!(needs_video(true, hidden, false, true));
    }
    assert_eq!(full(&Config::default()), (1920, 1080, 30));
}
#[test]
fn every_source_type_names_its_module() {
    for (id, module) in [
        ("monitor_capture", "win-capture"),
        ("game_capture", "win-capture"),
        ("dshow_input", "win-dshow"),
        ("wasapi_input_capture", "win-wasapi"),
        ("image_source", "image-source"),
        ("text_gdiplus", "obs-text"),
        ("limiter_filter", "obs-filters"),
    ] {
        assert_eq!(provider(id), module);
    }
}

#[test]
fn economy_composites_at_native_size() {
    assert_eq!(canvas_size(720), (1280, 720));
    assert_eq!(canvas_size(1080), (1920, 1080));
    assert_eq!(canvas_size(1440), (2560, 1440));
    assert_eq!(canvas_size(2160), (3840, 2160));
}

unsafe fn load_aurora() -> Result<P, String> {
    source(
        "image_source",
        json!({"file":artwork().with_file_name("Aurora.bmp"),"unload":false}),
    )
}

#[test]
fn economy_threads_are_only_limited_for_low_frame_rate_cpu_encoding() {
    let mut c = Config {
        height: 720,
        ..Config::default()
    };
    assert_eq!(thread_limit(&c, X264, 12), Some(4));
    assert_eq!(thread_limit(&c, X264, 2), None);
    assert_eq!(thread_limit(&c, NV, 12), None);
    c.fps = 60;
    assert_eq!(thread_limit(&c, X264, 12), None);
    c.height = 1080;
    c.fps = 30;
    assert_eq!(thread_limit(&c, X264, 12), None);
}

#[test]
fn speed_mode_preserves_output_format() {
    let c = Config {
        fast: true,
        ..Config::default()
    };
    let v = encoding(&c, NV);
    assert_eq!(v["preset"], "p2");
    assert_eq!(v["bf"], 0);
    assert_eq!(v["bitrate"], 8000);
    assert_eq!(encoding(&c, X264)["preset"], "ultrafast");
}

#[test]
fn skip_counter_excludes_prior_sessions_and_handles_reset() {
    assert_eq!(frame_delta(22, 20), 2);
    assert_eq!(frame_delta(0, 20), 0);
}

pub fn frame_delta(current: u32, start: u32) -> u32 {
    current.saturating_sub(start)
}

#[test]
fn wait_for_stop_result_when_deactivation_wins_race() {
    assert!(!settled(false, i32::MIN, Some(Duration::from_millis(32))));
    assert!(settled(false, 0, Some(Duration::from_millis(32))));
    assert!(settled(false, -1, Some(Duration::from_millis(32))));
    assert!(!settled(true, 0, Some(Duration::from_secs(3))));
    assert!(settled(false, i32::MIN, Some(Duration::from_secs(3))));
}

// libobs deactivates on a worker and sends the stop result on another thread.
// Give a requested stop a bounded grace period if the result is still in flight.
fn settled(active: bool, result: i32, stopped: Option<Duration>) -> bool {
    !active
        && (result != i32::MIN || !stopped.is_some_and(|elapsed| elapsed < Duration::from_secs(2)))
}

#[test]
fn desktop_uses_windows_capture_first_then_dxgi() {
    assert_eq!(screen_method(0, false), 2);
    assert_eq!(screen_method(0, true), 1);
    assert_eq!(screen_method(1, false), 2);
    assert_eq!(screen_method(2, false), 1);
}
#[test]
fn balanced_stays_at_full_quality() {
    let c = Config::default();
    let v = encoding(&c, NV);
    assert_eq!(v["preset"], "p4");
    assert_eq!(v["bitrate"], 8000);
    assert_eq!(v["keyint_sec"], 2);
    assert_eq!(v["bf"], 2);
}

#[test]
fn local_quality_never_changes_stream_rate_control() {
    let cfg = Config {
        quality: 19,
        shared: false,
        ..Config::default()
    };
    for (encoder, method, field) in [(NV, "CQP", "cqp"), (X264, "CRF", "crf")] {
        let v = output_encoding(&cfg, encoder, false);
        assert_eq!(v["rate_control"], method);
        assert_eq!(v[field], 19);
        assert_eq!(output_encoding(&cfg, encoder, true)["rate_control"], "CBR");
    }
    assert!(cfg.minutes_free().is_none());
}

#[test]
fn live_statistics_ignore_counter_resets_and_short_samples() {
    let mut m = Transfer::default();
    m.update(0, 0, false);
    m.update(100, 100_000, false);
    assert_eq!(m.kbps(), None);
    m.update(1000, 1_000_000, false);
    assert_eq!(m.kbps(), Some(8000));
    m.update(2000, 0, true);
    assert_eq!(m.kbps(), None);
    m.update(3000, 500_000, false);
    assert_eq!(m.kbps(), Some(4000));
    m.update(4000, 10, false);
    assert_eq!(m.kbps(), None);
    assert_eq!(m.period_secs(), 4);
    for tick in 1..=31 {
        m.update(4000 + tick * 1500, 100, false);
    }
    assert_eq!(m.period_secs(), 45);
}
#[test]
fn retry_is_not_an_end_or_success() {
    assert_eq!(live_state(false, true, true, 12), "Reconnecting");
    assert_eq!(live_state(false, false, true, 0), "Connecting");
    assert_eq!(live_state(false, false, true, 2), "Live");
    assert_eq!(live_state(true, true, true, 2), "Stopping");
    assert_eq!(live_state(false, false, false, 2), "Connecting");
}

#[test]
fn cold_start_can_quit_without_loading_any_modules() {
    let mut cfg = Config {
        quick: Some(Scene::blank("")),
        ..Default::default()
    };
    let mut e = Engine::standby(&cfg);
    assert!(!e.ready() && !e.loaded() && !e.busy() && !e.has_meter());
    unsafe {
        e.settle(&cfg, false).unwrap();
        cfg.choose_preset(2);
        e.apply(&cfg).unwrap();
        e.settle(&cfg, true).unwrap();
    }
    assert!(!e.initialized);
    drop(e);
}

#[test]
fn handshake_and_shutdown_worker_are_not_prematurely_released() {
    assert!(!live_finished(false, i32::MIN, None, false));
    assert!(!live_finished(true, 0, Some(Duration::from_secs(8)), false));
    assert!(!live_finished(false, 0, Some(Duration::from_secs(8)), true));
    assert!(live_finished(false, -2, None, false));
    assert!(live_finished(false, 0, Some(Duration::from_secs(1)), false));
}

#[test]
fn safe_service_errors_do_not_forward_provider_messages() {
    assert_eq!(stream_error(-3), "Check stream key");
    assert_eq!(stream_error(-2), "Check server URL");
    assert_eq!(stream_error(-5), "Connection lost");
    assert_eq!(stream_error(-99), "Connection failed");
}

#[test]
fn rejects_foreign_or_mixed_runtime() {
    assert!(compatible_engine(
        0x21000003,
        "Nava Engine 3.1 / libobs 33.0.3"
    ));
    assert!(!compatible_engine(
        0x1f000001,
        "Nava Engine 3.1 / libobs 33.0.3"
    ));
    assert!(!compatible_engine(0x21000003, "stock"));
    assert!(!compatible_engine(
        0x21000004,
        "Nava Engine 3.1 / libobs 33.0.3"
    ));
}

#[test]
fn idle_session_never_preloads_capture_plugins() {
    assert!(!START_MODULES.contains(&"win-capture"));
    assert!(!START_MODULES.contains(&"win-wasapi"));
    let mut c = Config::default();
    assert!(needs_title_warmup(&c));
    c.quick = Some(Scene::blank(""));
    assert!(!needs_title_warmup(&c));
    c.quick = None;
    c.scenes.truncate(1);
    assert!(!needs_title_warmup(&c));
}

#[test]
fn reuse_requires_a_single_visible_game_layer() {
    let mut sc = Scene::blank("");
    sc.kind = Input::Game;
    assert!(can_sample_canvas(&sc));
    sc.caption = "LIVE".to_string();
    assert!(!can_sample_canvas(&sc));
    sc.caption.clear();
    sc.camera = "camera".to_owned();
    assert!(!can_sample_canvas(&sc));
    sc.camera.clear();
    sc.kind = Input::Window;
    assert!(!can_sample_canvas(&sc));
}

#[test]
fn resting_canvas_does_not_scale_up_the_top_left_corner() {
    // libobs stores bounds in units of the live canvas height.
    assert_eq!(scene_extent(REST), (256., 144.));
    assert_eq!(scene_extent((3840, 2160, 60)), (3840., 2160.));
    assert_eq!(scene_extent((1920, 1080, 30)), (1920., 1080.));
}

// libobs normalizes scene items against the canvas at insertion, not the next output.
fn scene_extent((w, h, _): Mode) -> (f32, f32) {
    (w as f32, h as f32)
}
