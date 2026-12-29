use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub enum Input {
    Landscape,
    Aurora,
    Display,
    Window,
    Game,
    Camera,
    Picture,
}
use Input::*;
impl Input {
    pub fn built_in(&self) -> bool {
        matches!(self, Landscape | Aurora)
    }
    pub fn plugin(&self) -> (&'static str, &'static str) {
        match self {
            Display => ("monitor_capture", "monitor_id"),
            Window => ("window_capture", "window"),
            Game => ("game_capture", "window"),
            Camera => ("dshow_input", "video_device_id"),
            _ => ("image_source", "file"),
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Scene {
    pub name: String,
    pub kind: Input,
    pub id: String,
    pub title: String,
    pub camera: String,
    pub corner: usize,
    pub size: u32,
    pub caption: String,
}
impl Scene {
    pub fn blank(name: &str) -> Self {
        Self {
            name: name.into(),
            kind: Landscape,
            id: String::new(),
            title: String::new(),
            camera: String::new(),
            corner: 0,
            size: 24,
            caption: String::new(),
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Config {
    pub language: usize,
    pub gain: [i32; 2],
    pub fx: [[bool; 4]; 2],
    pub motion: bool,
    pub shared: bool,
    #[serde(skip)]
    pub server: String,
    pub retry: bool,
    pub desktop_audio: bool,
    pub quality: u32,
    pub fast: bool,
    pub method: usize,
    pub keyint: u32,
    pub minimize: bool,
    pub countdown: u32,
    #[serde(skip)]
    pub remaining: u32,
    #[serde(skip)]
    pub quick: Option<Scene>,
    #[serde(skip)]
    pub fallback: bool,
    #[serde(skip)]
    pub failed: bool,
    #[serde(skip)]
    pub pending: bool,

    #[serde(skip)]
    pub focus_mode: bool,
    #[serde(skip)]
    pub section: usize,
    pub theme: usize,
    pub scenes: Vec<Scene>,
    pub active: usize,
    pub vol: [u32; 2],
    #[serde(skip)]
    pub muted: [bool; 2],
    pub devices: [String; 2],
    pub cursor: bool,
    pub height: u32,
    pub fps: u32,
    pub rate: u32,
    pub encoder: usize,
    pub audio_rate: u32,
    pub folder: PathBuf,
    #[serde(skip)]
    pub space: Option<(u64, u64)>,
    pub format: usize,
    pub preview: bool,
    #[serde(skip)]
    pub peek: bool,
    pub eco: bool,
}
impl Default for Config {
    fn default() -> Self {
        let mut desk = Scene::blank("دسکتاپ");
        desk.kind = Display;
        let mut pause = Scene::blank("استراحت");
        pause.kind = Aurora;
        pause.caption = "تا چند لحظهٔ دیگر برمی‌گردیم".into();
        Self {
            language: 1,
            gain: [0, 0],
            fx: [[false; 4]; 2],
            motion: true,
            shared: true,
            server: String::new(),
            retry: true,
            desktop_audio: true,
            quality: 0,
            fast: false,
            method: 0,
            keyint: 2,
            minimize: false,
            countdown: 0,
            remaining: 0,
            quick: None,
            fallback: false,
            failed: false,
            pending: false,
            focus_mode: false,
            section: 0,
            theme: 0,
            scenes: vec![Scene::blank("آغاز"), desk, pause],
            active: 0,
            vol: [80, 90],
            muted: [true, true],
            devices: ["default".into(), "default".into()],
            cursor: true,
            height: 1080,
            fps: 30,
            rate: 8000,
            encoder: 0,
            audio_rate: 160,
            space: None,
            folder: PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default())
                .join("Videos")
                .join("Nava"),
            format: 0,
            preview: true,
            peek: false,
            eco: true,
        }
    }
}
pub const HEIGHTS: [u32; 5] = [720, 900, 1080, 1440, 2160];
pub const MAX_KBPS: u32 = 200000;
pub const EXTRA_MODES: [(u32, u32, u32); 3] =
    [(1080, 120, 28000), (1440, 60, 24000), (2160, 30, 36000)];
pub const PRESETS: [(u32, u32, u32); 3] = [(720, 30, 4000), (1080, 30, 8000), (1080, 60, 14000)];
pub const PRESET_NAMES: [&str; 3] = ["Economy", "Balanced", "Fast motion"];
impl Config {
    pub fn choose_preset(&mut self, i: usize) {
        if let Some(&v) = PRESETS.iter().chain(EXTRA_MODES.iter()).nth(i) {
            if self.quality != 0 {
                self.shared = true;
                self.quality = 0;
            }
            (self.height, self.fps, self.rate) = v;
        }
    }
    pub fn preset(&self) -> Option<usize> {
        if self.quality != 0 {
            return None;
        }
        PRESETS
            .iter()
            .position(|&v| v == (self.height, self.fps, self.rate))
    }
    pub fn valid(&self) -> bool {
        self.language < 8
            && [0, 3, 5, 10].contains(&self.countdown)
            && self.method < 3
            && [1, 2, 4].contains(&self.keyint)
            && self.gain.iter().all(|v| (-15..=15).contains(v))
            && self.folder.is_absolute()
            && self.active < self.scenes.len()
            && self.scenes.len() <= 8
            && self.theme < 3
            && self.encoder < 3
            && self.format < 2
            && HEIGHTS.contains(&self.height)
            && (self.quality == 0 || (!self.shared && (1..=51).contains(&self.quality)))
            && (12..=240).contains(&self.fps)
            && (500..=MAX_KBPS).contains(&self.rate)
            && (64..=320).contains(&self.audio_rate)
            && self.vol.iter().all(|v| *v <= 100)
            && self
                .scenes
                .iter()
                .all(|s| s.corner < 4 && (12..=50).contains(&s.size))
    }
    pub fn current(&self) -> &Scene {
        self.quick.as_ref().unwrap_or(&self.scenes[self.active])
    }
    pub fn scene(&mut self) -> &mut Scene {
        self.quick.as_mut().unwrap_or(&mut self.scenes[self.active])
    }
    pub fn width(&self) -> u32 {
        self.height * 16 / 9
    }
    pub fn l(&self, k: &str) -> &'static str {
        crate::i18n::tr(self.language, k)
    }
    pub fn rtl(&self) -> bool {
        crate::i18n::rtl(self.language)
    }
    pub fn show_preview(&self, busy: bool) -> bool {
        if busy && self.eco {
            self.peek
        } else {
            self.preview
        }
    }
    pub fn toggle_preview(&mut self, busy: bool) {
        if busy && self.eco {
            self.peek = !self.peek;
        } else {
            self.preview = !self.preview;
        }
    }
    pub fn finish_preview(&mut self) {
        self.peek = false;
    }
    pub fn arm_desktop(&mut self) {
        self.muted = [!self.desktop_audio || self.vol[0] == 0, true];
    }
    fn decode(b: &[u8]) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_slice(b).ok()?;
        // 0.5.0 persisted a one-off preview as a permanent opt-out from eco.
        let legacy = value.get("desktop_audio").is_none();
        let mut cfg: Self = serde_json::from_value(value).ok()?;
        if legacy && cfg.preview {
            cfg.eco = true;
        }
        cfg.valid().then_some(cfg)
    }
    pub fn read() -> Self {
        std::fs::read(data_dir().join("settings.json"))
            .ok()
            .and_then(|b| Self::decode(&b))
            .unwrap_or_default()
    }
    pub fn save(&self) -> std::io::Result<()> {
        let path = data_dir();
        let tmp = path.join("settings.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path.join("settings.json"))
    }
}
pub fn artwork() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .with_file_name("assets")
        .join("Coast.bmp")
}
pub fn data_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("NavaStudio07")
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
#[test]
fn config_roundtrip() {
    let mut c = Config::default();
    assert_eq!(c.width(), 1920);
    assert!(
        serde_json::from_str::<Config>(&serde_json::to_string(&c).unwrap())
            .unwrap()
            .valid()
    );
    c.active = 8;
    assert!(!c.valid());
}

#[test]
fn rejects_ambiguous_recording_path() {
    let cfg = Config {
        folder: PathBuf::from("clips"),
        ..Config::default()
    };
    assert!(!cfg.valid());
}
#[test]
fn restoring_scene_does_not_arm_audio() {
    let cfg = Config {
        muted: [false, false],
        ..Config::default()
    };
    let loaded: Config = serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();
    assert_eq!(loaded.muted, [true, true]);
}

#[test]
fn invalid_localization_is_rejected() {
    let mut v = serde_json::to_value(Config::default()).unwrap();
    v["language"] = serde_json::json!(8);
    assert!(!serde_json::from_value::<Config>(v).unwrap().valid());
}
#[test]
fn invalid_gain_is_rejected() {
    let mut v = serde_json::to_value(Config::default()).unwrap();
    v["gain"] = serde_json::json!([999, 5]);
    assert!(!serde_json::from_value::<Config>(v).unwrap().valid());
}

#[test]
fn studio_is_translated() {
    let mut cfg = Config::default();
    let mut labels = std::collections::HashSet::new();
    for i in 0..8 {
        cfg.language = i;
        labels.insert(cfg.l("Record"));
    }
    assert_eq!(labels.len(), 8)
}

#[test]
fn choosing_a_preset_keeps_output_format_and_language() {
    let mut c = Config {
        language: 2,
        format: 1,
        ..Config::default()
    };
    assert_eq!(c.preset(), Some(1));
    c.choose_preset(0);
    assert_eq!((c.height, c.fps, c.rate), (720, 30, 4000));
    assert_eq!((c.language, c.format), (2, 1));
    c.choose_preset(2);
    assert_eq!(c.preset(), Some(2));
    c.rate = 6440;
    assert_eq!(c.preset(), None);
}

#[test]
fn fresh_profile_starts_in_english_with_shared_encoder() {
    let c = Config::default();
    assert_eq!(c.l("Studio"), "Studio");
    assert_eq!(c.language, 1);
    assert!(!c.rtl() && c.shared && !c.fast);
    let fa: Config = serde_json::from_str(r#"{"language":0,"shared":false}"#).unwrap();
    assert!(fa.rtl() && !fa.shared);
}
#[test]
fn focus_and_tab_do_not_persist() {
    let c = Config {
        focus_mode: true,
        section: 3,
        ..Config::default()
    };
    let loaded: Config = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
    assert!(!loaded.focus_mode && loaded.section == 0);
}

#[test]
fn recorder_is_transient_and_never_overwrites_studio() {
    let mut cfg = Config::default();
    let json = serde_json::to_string(&cfg).unwrap();
    cfg.quick = Some(Scene::blank(""));
    cfg.scene().kind = Input::Display;
    assert_eq!(cfg.current().kind, Input::Display);
    assert_eq!(serde_json::to_string(&cfg).unwrap(), json);
    cfg.quick = None;
    assert_eq!(cfg.current().kind, Input::Landscape);
    assert_eq!(cfg.method, 0);
    assert_eq!(cfg.keyint, 2);
    cfg.method = 4;
    assert!(!cfg.valid());
    cfg.method = 0;
    cfg.keyint = 0;
    assert!(!cfg.valid());
}

#[test]
fn countdown_never_survives_reload() {
    let mut cfg = Config {
        countdown: 3,
        remaining: 2,
        pending: true,
        ..Config::default()
    };
    let saved: Config = serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();
    assert_eq!(saved.countdown, 3);
    assert_eq!(saved.remaining, 0);
    assert!(!saved.pending);
    cfg.countdown = 90;
    assert!(!cfg.valid());
}

#[test]
fn disk_estimate_counts_both_encoded_tracks() {
    let mut cfg = Config {
        space: Some((3_672_000_000, 8_000_000_000)),
        ..Config::default()
    };
    assert_eq!(cfg.minutes_free(), Some(60));
    cfg.space = None;
    assert_eq!(cfg.minutes_free(), None);
}

impl Config {
    pub fn minutes_free(&self) -> Option<u64> {
        if self.quality != 0 {
            return None;
        }
        let bytes_per_min = u64::from(self.rate + self.audio_rate) * 7500;
        self.space
            .and_then(|(free, _)| free.checked_div(bytes_per_min))
    }
    pub fn refresh_space(&mut self) {
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        self.space = None;
        if self.folder.to_string_lossy().starts_with(r"\\") {
            return;
        }
        if let Some(dir) = self.folder.ancestors().find(|p| p.is_dir()) {
            let (mut free, mut total) = (0, 0);
            if unsafe {
                GetDiskFreeSpaceExW(
                    wide(&dir.to_string_lossy()).as_ptr(),
                    &mut free,
                    &mut total,
                    std::ptr::null_mut(),
                )
            } != 0
                && total > 0
            {
                self.space = Some((free, total));
            }
        }
    }
}

#[test]
fn desktop_audio_is_armed_by_default_but_mic_stays_off() {
    let mut c = Config::default();
    c.arm_desktop();
    assert_eq!(c.muted, [false, true]);
    let v = serde_json::to_value(c).unwrap();
    assert_eq!(v["desktop_audio"], true);
    let muted: Config = serde_json::from_value(serde_json::json!({"desktop_audio":false})).unwrap();
    assert_eq!(serde_json::to_value(muted).unwrap()["desktop_audio"], false);
}
#[test]
fn advanced_video_modes_round_trip() {
    for h in [720, 900, 1080, 1440, 2160] {
        for f in [24, 25, 30, 48, 50, 60, 90, 120, 144, 165, 240] {
            let cfg = Config {
                height: h,
                fps: f,
                rate: 120000,
                ..Config::default()
            };
            assert!(cfg.valid());
            assert_eq!(cfg.width() * 9, h * 16);
        }
    }
    for f in [0, 241, 999] {
        assert!(!Config {
            fps: f,
            ..Config::default()
        }
        .valid());
    }
}

#[test]
fn single_click_high_modes_keep_output_usable() {
    let mut c = Config {
        quality: 18,
        shared: false,
        ..Config::default()
    };
    for (i, &mode) in EXTRA_MODES.iter().enumerate() {
        c.choose_preset(i + 3);
        assert_eq!((c.height, c.fps, c.rate), mode);
        assert!(c.valid() && c.shared && c.quality == 0);
    }
    c.vol[0] = 0;
    c.arm_desktop();
    assert_eq!(c.muted, [true, true]);
}

#[test]
fn checking_a_live_preview_keeps_the_next_session_efficient() {
    let mut c = Config::default();
    let json = serde_json::to_string(&c).unwrap();
    assert!(c.show_preview(false));
    assert!(!c.show_preview(true));
    c.toggle_preview(true);
    assert!(c.show_preview(true));
    assert_eq!(json, serde_json::to_string(&c).unwrap());
    c.finish_preview();
    assert!(!c.show_preview(true));
    c.toggle_preview(false);
    assert!(!c.show_preview(false));
}

#[test]
fn legacy_preview_setting_is_repaired_only_on_upgrade() {
    let old = Config::decode(br#"{"eco":false,"preview":true,"language":0}"#).unwrap();
    assert!(old.eco && old.preview && old.language == 0);
    let explicit = Config {
        eco: false,
        desktop_audio: false,
        ..old
    };
    let new = Config::decode(&serde_json::to_vec(&explicit).unwrap()).unwrap();
    assert!(!new.eco && !new.desktop_audio);
}

#[test]
fn live_destination_stays_in_memory() {
    let c = Config {
        server: "rtmp://localhost/app-private".into(),
        retry: false,
        ..Default::default()
    };
    let bytes = serde_json::to_vec(&c).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("app-private"));
    let loaded: Config = serde_json::from_slice(&bytes).unwrap();
    assert!(loaded.server.is_empty() && !loaded.retry);
    assert!(serde_json::from_str::<Config>("{}").unwrap().retry);
}
