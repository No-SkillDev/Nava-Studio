#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod actions;
mod dialogs;
mod engine;
mod ffi;
mod i18n;

mod model;
mod paint;
mod recovery;
mod tray;
mod view;
mod window;
use engine::*;
use ffi::*;
use model::*;
use std::{io::Write, path::PathBuf, thread::sleep, time::Duration};
use windows_sys::Win32::System::Com::*;
fn helpers() -> Result<(), String> {
    if !obs_root().join("bin/64bit/obs.dll").is_file()
        || !std::env::current_exe()
            .unwrap()
            .with_file_name("obs-ffmpeg-mux.exe")
            .is_file()
    {
        return Err(
            "Nava runtime missing. Extract the entire ZIP. • همهٔ فایل‌های بسته را استخراج کنید"
                .into(),
        );
    }
    Ok(())
}
unsafe fn check(dir: PathBuf) -> Result<(), String> {
    let mut f = std::fs::File::create(dir.join("test.log")).map_err(|e| e.to_string())?;
    macro_rules! log{($($a:tt)*)=>{{writeln!(f,$($a)*).unwrap();f.flush().unwrap()}}}
    let mut cfg = Config {
        folder: dir.clone(),
        ..Config::default()
    };
    if let Some(arg) = std::env::args().find_map(|s| s.strip_prefix("--mode=").map(str::to_owned)) {
        let nums = arg
            .split(',')
            .map(str::parse::<u32>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "mode")?;
        let [h, f, r, q] = nums.as_slice() else {
            return Err("mode".into());
        };
        cfg.height = *h;
        cfg.fps = *f;
        cfg.rate = *r;
        cfg.quality = *q;
    }
    if std::env::args().any(|a| a == "--cpu") {
        cfg.encoder = 2;
        cfg.height = 720;
    }
    cfg.fast = std::env::args().any(|a| a == "--fast");
    cfg.shared = std::env::args().any(|a| a == "--shared");
    if !cfg.valid() {
        return Err("Invalid check configuration".into());
    }
    let local = std::env::args().any(|a| a == "--loopback");
    if std::env::args().any(|a| a == "--mp4") {
        cfg.format = 1
    }
    log!("init");
    helpers()?;
    let probe = std::env::args().any(|a| a == "--probe-screen");
    if probe {
        cfg.quick = Some(Scene::blank(""));
    }
    let mut e = Engine::new(&cfg, dir.clone())?;
    log!(
        "engine={} api={:#x}",
        string(nava_engine_id()),
        obs_get_version()
    );
    e.load();
    if probe {
        if options("monitor_capture", "monitor_id").len() != 1 || e.ready() || e.busy() {
            return Err("Expected one display and no active source".into());
        }
        let t = std::time::Instant::now();
        // Exercise the initial arm only. No UI timer, file encoder or stream.
        let mut page = paint::Act::Quick;
        actions::action(
            NIL,
            paint::Act::Record,
            paint::R::default(),
            &mut page,
            &mut cfg,
            &mut e,
        )?;
        if !cfg.pending || cfg.current().kind != Input::Display || e.busy() {
            return Err("Unexpected screen probe state".into());
        }
        for _ in 0..100 {
            if e.ready() {
                break;
            }
            sleep(Duration::from_millis(50));
        }
        log!(
            "screen {}x{} ready={} ms={}",
            obs_source_get_width(e.base),
            obs_source_get_height(e.base),
            e.ready(),
            t.elapsed().as_millis()
        );
        if !e.ready() || e.busy() {
            return Err("Missing frame or unexpected output".into());
        }
        e.clear_capture();
        return Ok(());
    }
    if std::env::args().any(|a| a == "--layout") {
        cfg.arm_desktop();
        let mut clipped = Vec::new();
        cfg.shared = true;
        cfg.space = Some((132_000_000_000, 512_000_000_000));
        cfg.folder = PathBuf::from(r"C:\Videos\Nava");
        for (page, lang, theme, w, h, file) in [
            (paint::Act::Broadcast, 1, 0, 1304, 881, "stream-en"),
            (paint::Act::Broadcast, 0, 0, 1304, 881, "stream-fa"),
            (paint::Act::Broadcast, 3, 1, 1024, 697, "compactstream"),
            (paint::Act::Quick, 1, 0, 1304, 881, "recorder"),
            (paint::Act::Quick, 0, 0, 1304, 881, "recorder-fa"),
            (paint::Act::Quick, 7, 0, 1304, 881, "chinese"),
            (paint::Act::Quick, 1, 1, 1024, 697, "compactrecorder"),
            (paint::Act::Home, 0, 0, 1304, 881, "studio"),
            (paint::Act::Home, 1, 0, 1304, 881, "studio-en"),
            (paint::Act::Home, 1, 0, 1304, 881, "focus"),
            (paint::Act::Settings, 1, 0, 1304, 881, "settings-en"),
            (paint::Act::Settings, 1, 0, 1304, 881, "performance"),
            (paint::Act::Settings, 0, 0, 1304, 881, "advanced"),
            (paint::Act::Settings, 0, 0, 1304, 881, "performance-fa"),
            (paint::Act::Home, 1, 1, 1024, 697, "compact"),
            (paint::Act::Home, 2, 2, 1304, 881, "arabic"),
            (paint::Act::Settings, 0, 0, 1304, 881, "settings"),
            (paint::Act::Settings, 3, 0, 1024, 697, "compactsettings"),
            (paint::Act::Help, 0, 0, 1304, 881, "help"),
        ] {
            cfg.language = lang;
            cfg.quick = if matches!(page, paint::Act::Quick | paint::Act::Broadcast) {
                Some(Scene::blank(""))
            } else {
                None
            };
            cfg.theme = theme;
            cfg.section = if file.starts_with("performance") {
                2
            } else if file == "advanced" {
                1
            } else {
                0
            };
            if file == "advanced" {
                cfg.height = 2160;
                cfg.fps = 120;
                cfg.rate = 85000;
            } else {
                cfg.height = 1080;
                cfg.fps = 30;
                cfg.rate = 8000;
            }
            cfg.focus_mode = file == "focus";
            window::render_layout(&cfg, &e, page, w, h, 1., dir.join(format!("{file}.bgrx")))?;
        }
        // The same pages at the most common laptop scale.
        cfg.theme = 0;
        cfg.section = 0;
        for (page, lang, file) in [
            (paint::Act::Quick, 0, "recorder-fa-125"),
            (paint::Act::Home, 1, "studio-125"),
        ] {
            cfg.language = lang;
            cfg.quick = (matches!(page, paint::Act::Quick | paint::Act::Broadcast))
                .then(|| Scene::blank(""));
            let path = dir.join(format!("{file}.bgrx"));
            window::render_layout(&cfg, &e, page, 1304, 780, 1.25, path)?;
        }
        // Exercise every translation and compact advanced settings without private inputs.
        for lang in 0..8 {
            cfg.language = lang;
            for (page, section) in [
                (paint::Act::Quick, 0),
                (paint::Act::Broadcast, 0),
                (paint::Act::Settings, 0),
                (paint::Act::Settings, 1),
                (paint::Act::Settings, 2),
                (paint::Act::Settings, 3),
                (paint::Act::Settings, 4),
                (paint::Act::Home, 0),
                (paint::Act::Help, 0),
            ] {
                cfg.quick = (matches!(page, paint::Act::Quick | paint::Act::Broadcast))
                    .then(|| Scene::blank(""));
                cfg.section = section;
                let path = dir.join("compactcheck.bgrx");
                for text in window::render_layout(&cfg, &e, page, 1024, 697, 1., path)? {
                    clipped.push(format!("{} {page:?} {section}: {text}", i18n::LANGS[lang]));
                }
            }
        }
        for line in &clipped {
            log!("clipped {line}");
        }
        log!("paint {}", window::paint_cost(&cfg, &e)?);
        if !clipped.is_empty() {
            return Err("Clipped UI labels".into());
        }
        log!("layout checks complete");
        return Ok(());
    }
    log!("encoder={}", e.encoder(&cfg));
    if std::env::args().any(|a| a == "--devices") {
        let sinks = options(SOUND[0], "device_id").len();
        let mics = options(SOUND[1], "device_id").len();
        log!("Output choices={sinks}, input choices={mics}");
        return if sinks > 0 {
            Ok(())
        } else {
            Err("No system output device".into())
        };
    }
    if std::env::args().any(|a| a == "--window-test") {
        let windows = options("window_capture", "window");
        let (_, target) = windows
            .into_iter()
            .find(|(_, id)| {
                id.to_lowercase().starts_with("nava studio")
                    && id.contains(env!("CARGO_PKG_VERSION"))
                    && id.to_lowercase().ends_with(":navastudio:nava.exe")
            })
            .ok_or("Open a second Nava Studio on the test scene first")?;
        cfg.scene().kind = Input::Window;
        cfg.scene().id = target;
        e.apply(&cfg)?;
    }
    // Only the synthetic OpenGL fixture can be selected by this smoke test.
    if std::env::args().any(|a| a == "--rally-test") {
        let target = options("game_capture", "window")
            .into_iter()
            .find(|(_, id)| id.eq_ignore_ascii_case("Nava Rally Test:NavaRallyTest:rallytest.exe"))
            .ok_or("Open the Nava Rally test fixture first")?;
        if obs_get_source_output_flags(c"game_capture".as_ptr()) == 0 {
            return Err("Game Capture not registered".into());
        }
        cfg.scene().kind = Input::Game;
        cfg.scene().id = target.1;
        e.apply(&cfg)?;
        log!("Game source created");
    }
    let tone = dir.join("tone.wav");
    if tone.is_file() {
        e.check_video_layer(&tone)?;
        log!("Video-only layer muted, mixer mask zero");
        e.test_audio(&tone, std::env::args().any(|a| a == "--filters"))?;
    }
    // WGC can take more than one second to supply its first frame.
    let started = std::time::Instant::now();
    while !e.ready() && started.elapsed() < Duration::from_secs(6) {
        sleep(Duration::from_millis(25))
    }
    log!(
        "source width={} ready after {} ms",
        obs_source_get_width(e.base),
        started.elapsed().as_millis()
    );
    let dual = std::env::args().any(|a| a == "--dual");
    let soak = std::env::args()
        .find_map(|s| s.strip_prefix("--soak=").map(str::to_owned))
        .map(|s| soak_ticks(&s, dual).ok_or("Use --dual with a soak of 1..7200 seconds"))
        .transpose()?;
    if dual && local {
        return Err("Select one test mode".into());
    }
    let reverse = dual && std::env::args().any(|a| a == "--reverse");
    let endpoint = "rtmp://127.0.0.1:19359/live";
    let target = Some((endpoint, "test"));
    e.start(&cfg, if local || reverse { target } else { None })?;
    if dual {
        if reverse {
            sleep(Duration::from_millis(650));
        }
        e.start(&cfg, if reverse { None } else { target })?;
    }
    if dual && cfg.shared {
        let r = e.output.as_ref().unwrap().raw;
        let l = e.stream.as_ref().unwrap().raw;
        if obs_output_get_video_encoder(r) != obs_output_get_video_encoder(l)
            || obs_output_get_audio_encoder(r, 0) != obs_output_get_audio_encoder(l, 0)
        {
            return Err("Expected shared encoders".into());
        }
        log!("Shared video and audio encoders verified");
    }
    let p = if local {
        PathBuf::new()
    } else {
        e.output.as_ref().unwrap().path.clone()
    };
    log!("path={}", p.display());
    let endurance = std::env::args().any(|a| a == "--endurance");
    let baseline = std::env::args().any(|a| a == "--baseline");
    let stream_layout = std::env::args().any(|a| a == "--stream-layout");
    if stream_layout {
        cfg.server = endpoint.into();
    }
    let ticks = if let Some(duration) = soak {
        duration
    } else if baseline {
        40
    } else if endurance {
        80
    } else {
        8
    };
    for i in 0..ticks {
        sleep(Duration::from_millis(750));
        let (switch, pause) = check_actions(i, baseline || soak.is_some(), endurance);
        if switch {
            cfg.active = if cfg.active == 0 { 2 } else { 0 };
            e.apply(&cfg)?
        }
        if let Some(o) = e.stream.as_mut() {
            o.sample();
            if i % 2 == 1 {
                log!("stream {} measured_kbps={:?}", o.state(), o.transfer.kbps());
            }
        }
        let net = e
            .stream
            .as_ref()
            .map(|s| obs_output_get_frames_dropped(s.raw))
            .unwrap_or_default();
        let o = if local {
            e.stream.as_mut()
        } else {
            e.output.as_mut()
        }
        .unwrap();
        if pause && can_pause(cfg.shared, dual) && !std::env::args().any(|a| a == "--continuous") {
            o.pause()
        }
        log!(
            "{} fps={:.2} frames={} lag={} dropped={} paused={} skipped={} network_drops={}",
            i,
            obs_get_active_fps(),
            obs_output_get_total_frames(o.raw),
            obs_get_lagged_frames() - o.lag,
            obs_output_get_frames_dropped(o.raw),
            o.paused.is_some(),
            video_output_get_skipped_frames(obs_get_video()),
            net
        );
        if !obs_output_active(o.raw) {
            return Err(o.error());
        }
    }
    if stream_layout {
        let live = e.stream.as_ref().ok_or("Stream required")?;
        if live.state() != "Live" || live.transfer.kbps().unwrap_or_default() == 0 {
            return Err("Missing live metrics".into());
        }
        for lang in 0..8 {
            let mut view = cfg.clone();
            view.language = lang;
            let file = dir.join(format!("live-{lang}.bgrx"));
            let clipped =
                window::render_layout(&view, &e, paint::Act::Broadcast, 1024, 697, 1., file)?;
            if !clipped.is_empty() {
                log!("clipped {lang} {clipped:?}");
                return Err("Clipped stream controls".into());
            }
            if lang <= 1 {
                window::render_layout(
                    &view,
                    &e,
                    paint::Act::Broadcast,
                    1304,
                    881,
                    1.,
                    dir.join(format!("desk-{lang}.bgrx")),
                )?;
            }
        }
    }
    let o = if local || reverse {
        e.stream.as_mut()
    } else {
        e.output.as_mut()
    }
    .unwrap();
    o.stop();
    for _ in 0..200 {
        if o.finished() {
            break;
        }
        sleep(Duration::from_millis(50))
    }
    if obs_output_active(o.raw) {
        return Err("stop timeout".into());
    }
    if !o.succeeded() {
        return Err("Unclean output stop".into());
    }
    log!("stopped cleanly");
    if dual {
        if reverse {
            e.stream.take();
        } else {
            e.output.take();
        }
        let live = if reverse {
            e.output.as_mut()
        } else {
            e.stream.as_mut()
        }
        .unwrap();
        let before = obs_output_get_total_frames(live.raw);
        sleep(Duration::from_secs(1));
        let after = obs_output_get_total_frames(live.raw);
        log!(
            "{} after first output stopped: {} -> {}",
            if reverse { "recording" } else { "live" },
            before,
            after
        );
        if before < 80 || after <= before {
            return Err("Second output did not continue".into());
        }
        live.stop();
        for _ in 0..200 {
            if live.finished() {
                break;
            }
            sleep(Duration::from_millis(50))
        }
        if obs_output_active(live.raw) {
            return Err("live stop timeout".into());
        }
        if !live.succeeded() {
            return Err("Unclean live stop".into());
        }
    }

    log!("reused_still_frames={}", nava_reused_frames());
    log!("high_resolution_waits={}", nava_timer_waits());
    drop(e);
    if !local && p.metadata().map_err(|e| e.to_string())?.len() < 10000 {
        return Err("empty".into());
    }
    log!("done");
    Ok(())
}
// Do not forward the capture engine's private PATH and proxy overrides
// when handing a recording directory to Windows Explorer.
type Environment = Vec<(std::ffi::OsString, std::ffi::OsString)>;
static DESKTOP_ENV: std::sync::OnceLock<Environment> = std::sync::OnceLock::new();

pub fn explorer() -> std::process::Command {
    let path =
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()));
    let mut command = std::process::Command::new(path.join("explorer.exe"));
    if let Some(vars) = DESKTOP_ENV.get() {
        command
            .env_clear()
            .envs(vars.iter().map(|(key, value)| (key, value)));
    }
    command
}

// The bundled 33.0.3 win-capture and rtmp-services modules start HTTPS
// metadata checks and join their unbounded curl transfers on shutdown.
// This build uses curl HTTPS only for those checks. Reject the scheme
// before DNS in this process only. Neither RTMP nor RTMPS uses curl.
// Revisit before adding any HTTPS source, uploader or updater.
fn configure_metadata() {
    if std::env::var_os("NAVA_SERVICE_UPDATES").as_deref() != Some(std::ffi::OsStr::new("1")) {
        std::env::set_var("https_proxy", "nava-offline://localhost");
        std::env::set_var("no_proxy", "");
    }
}

fn main() {
    DESKTOP_ENV.get_or_init(|| std::env::vars_os().collect());
    configure_metadata();
    unsafe {
        use windows_sys::Win32::UI::HiDpi::*;
        // Draw at the real resolution instead of letting Windows stretch the window.
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        for font in [
            "NavaFarsi-Regular.ttf",
            "NavaFarsi-Bold.ttf",
            "NavaSans-Regular.ttf",
            "NavaSans-Bold.ttf",
            "NavaHan-Regular.ttf",
            "NavaHan-Bold.ttf",
        ] {
            let path = std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap()
                .join("fonts")
                .join(font);
            windows_sys::Win32::Graphics::Gdi::AddFontResourceExW(
                wide(&path.to_string_lossy()).as_ptr(),
                0x10,
                NIL,
            );
        }
        let com = init_com();
        let args: Vec<_> = std::env::args_os().collect();
        if args.get(1).is_some_and(|x| x == "--check") {
            if args.len() < 3 {
                std::process::exit(2)
            }
            let dir = std::path::absolute(PathBuf::from(&args[2])).unwrap();
            std::fs::create_dir_all(&dir).unwrap();
            if let Err(e) = check(dir.clone()) {
                std::fs::write(dir.join("error.log"), e).unwrap();
                std::process::exit(1)
            }
        } else {
            if let Err(err) = window::run() {
                dialogs::warn(NIL, &err)
            }
        }
        if com >= 0 {
            CoUninitialize();
        }
    }
}

#[test]
fn baseline_does_not_change_the_scene_or_pause() {
    for tick in 0..40 {
        assert_eq!(check_actions(tick, true, false), (false, false));
    }
    assert_eq!(check_actions(2, false, false), (true, false));
    assert_eq!(check_actions(4, false, false), (false, true));
    assert_eq!(
        (0..80).filter(|&t| check_actions(t, false, true).0).count(),
        20
    );
}

fn check_actions(tick: u32, baseline: bool, endurance: bool) -> (bool, bool) {
    (
        !baseline && (tick == 2 || (endurance && tick % 4 == 2)),
        !baseline && matches!(tick, 3 | 4),
    )
}

#[test]
fn main_thread_can_share_the_runtime_com_apartment() {
    unsafe {
        let hr = init_com();
        assert!(hr >= 0);
        let libobs = CoInitializeEx(NIL, COINIT_APARTMENTTHREADED as _);
        CoUninitialize();
        if libobs >= 0 {
            CoUninitialize();
        }
        assert!(libobs >= 0);
    }
}

// Match libobs initialize_com() on the UI thread. WASAPI uses its own worker.
unsafe fn init_com() -> i32 {
    CoInitializeEx(NIL, COINIT_APARTMENTTHREADED as _)
}

#[test]
fn bounded_loopback_check_duration() {
    assert_eq!(soak_ticks("180", true), Some(240));
    assert_eq!(soak_ticks("7200", true), Some(9600));
    assert_eq!(soak_ticks("7201", true), None);
    assert_eq!(soak_ticks("0", true), None);
    assert_eq!(soak_ticks("180", false), None);
    assert_eq!(soak_ticks("bad", true), None);
}

fn soak_ticks(seconds: &str, dual: bool) -> Option<u32> {
    let value = seconds.parse::<u32>().ok()?;
    if dual && (1..=7200).contains(&value) {
        Some((value * 4).div_ceil(3))
    } else {
        None
    }
}
