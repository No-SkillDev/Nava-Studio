use crate::{dialogs::*, engine::*, ffi::*, i18n::*, model::*, paint::*, view::name};
use Act::*;
macro_rules! take {
    ($x:expr) => {
        match $x {
            Some(v) => v,
            None => return Ok(()),
        }
    };
}
fn requires_engine(a: Act) -> bool {
    matches!(
        a,
        Home | Source(_)
            | Audio(_)
            | Device(_)
            | Record
            | Live
            | Quality
            | Encoder
            | Reconnect
            | Base
            | Add
            | Select(_)
            | More
            | Camera
            | Caption
            | Filters(_)
    )
}
pub unsafe fn action(
    w: P,
    a: Act,
    r: R,
    page: &mut Act,
    c: &mut Config,
    e: &mut Engine,
) -> Result<(), String> {
    let lang = c.language;
    let t = |k: &str| tr(lang, k);
    if requires_engine(a) && !e.loaded() {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let prev = SetCursor(LoadCursorW(NIL, IDC_WAIT));
        let result = e.wake(c);
        SetCursor(prev);
        result?;
    }
    // Menus open on the value in use and mark it.
    let now = std::cell::Cell::new(None);
    let pick = |labels: &[&str]| menu(w, r, labels, a, now.get());
    let at = |i: Option<usize>| now.set(i);
    let input = |title: &str, value: &str, n| prompt(w, lang, title, value, false, n);
    if e.busy()
        && matches!(
            a,
            Shared
                | Keyint
                | Method
                | Source(_)
                | Reconnect
                | Fast
                | Profile
                | Preset(_)
                | Size
                | Fps
                | Quality
                | Rate
                | Encoder
                | Bitrate
                | FileType
                | Directory
        )
    {
        return Err(t("Stop outputs before changing quality").into());
    }
    if matches!(a, Settings | Section(_)) {
        c.refresh_space();
    }
    let old = c.clone();
    match a {
        Quick | Home if (a == Quick) != c.quick.is_some() => {
            if e.busy() {
                return Err(t("Stop outputs before changing quality").into());
            }
            if a == Home
                && (!c.scenes[c.active].kind.built_in() || !c.scenes[c.active].camera.is_empty())
                && !ask(w, t("Open the last camera or screen source?"))
            {
                return Ok(());
            }
            c.pending = false;
            c.failed = false;
            c.fallback = false;
            c.focus_mode = false;
            c.quick = if a == Quick {
                Some(Scene::blank(""))
            } else {
                None
            };
            if let Err(err) = e.apply(c) {
                *c = old;
                return Err(err);
            }
            *page = a;
            return Ok(());
        }
        Broadcast | Quick | Home | Settings | Help => {
            *page = a;
            return Ok(());
        }
        Server | Retry if e.stream.is_some() => return Err(t("Wait for the other output").into()),
        Server => {
            let server = take!(input(
                t("Server URL"),
                if c.server.is_empty() {
                    "rtmps://"
                } else {
                    &c.server
                },
                512
            ));
            if !valid_server(&server) {
                return Err("RTMPS / RTMP URL".into());
            }
            c.server = server;
            return Ok(());
        }
        Retry => c.retry = !c.retry,
        Source(i) => {
            if c.quick.is_none() {
                return Ok(());
            }
            let mut kind = [Input::Display, Input::Window, Input::Game][i].clone();
            let (id, key) = kind.plugin();
            let pair = match choose(w, r, id, key, lang) {
                Choice::Value(v) => v,
                Choice::Window => {
                    kind = Input::Window;
                    take!(choose(w, r, "window_capture", "window", lang).value())
                }
                Choice::Cancel => return Ok(()),
            };
            c.quick = Some(Scene {
                kind,
                id: pair.1,
                title: pair.0,
                ..Scene::blank("")
            });
            c.fallback = false;
            c.failed = false;
            c.preview = true;
            if let Err(err) = e.apply(c) {
                *c = old;
                return Err(err);
            }
            return Ok(());
        }
        Reconnect => {
            c.failed = false;
            c.fallback = false;
            if c.current().kind == Input::Display {
                let items = options("monitor_capture", "monitor_id");
                if !display_present(&c.current().id, &items) {
                    let v = take!(choose(w, r, "monitor_capture", "monitor_id", lang).value());
                    c.scene().title = v.0;
                    c.scene().id = v.1;
                }
            }
            if let Err(err) = e.apply(c) {
                *c = old;
                return Err(err);
            }
            return Ok(());
        }
        Method => {
            at(Some(c.method));
            c.method = take!(pick(&[t("Auto"), "Windows Graphics Capture", "DXGI"]));
            c.fallback = false;
            c.failed = false;
        }
        Keyint => {
            at([1, 2, 4].iter().position(|v| *v == c.keyint));
            c.keyint = [1, 2, 4][take!(pick(&["1 s", "2 s", "4 s"]))]
        }
        CancelStart => {
            c.pending = false;
            c.remaining = 0;
            return Ok(());
        }
        Countdown => {
            at([0, 3, 5, 10].iter().position(|v| *v == c.countdown));
            c.countdown = [0, 3, 5, 10][take!(pick(&[t("Off"), "3 s", "5 s", "10 s"]))]
        }
        Minimize => c.minimize = !c.minimize,
        Lang => {
            at(Some(c.language));
            c.language = take!(pick(&LANGS))
        }
        Theme => {
            at(Some(c.theme));
            c.theme = take!(pick(&[t("Midnight"), t("Daylight"), t("Plum")]))
        }
        Folder => {
            std::fs::create_dir_all(&c.folder).map_err(|x| x.to_string())?;
            crate::explorer()
                .arg(&c.folder)
                .spawn()
                .map_err(|v| v.to_string())?;
            return Ok(());
        }
        Add => {
            if c.scenes.len() >= 8 {
                return Err(t("Up to 8 scenes").into());
            }
            let n = take!(input(t("Scene name"), "", 40));
            if n.is_empty() {
                return Ok(());
            }
            c.active = c.scenes.len();
            c.scenes.push(Scene::blank(&n));
        }
        Select(i) => {
            if i >= c.scenes.len() || i == c.active {
                return Ok(());
            }
            c.active = i
        }
        More => {
            let mut labels: Vec<_> = (0..c.scenes.len())
                .map(|i| format!("F{}     {}", i + 1, name(c, i)))
                .collect();
            labels.push(t("Rename").into());
            if c.scenes.len() > 1 {
                labels.push(t("Delete").into())
            }
            at(Some(c.active));
            let i = take!(pick(&labels.iter().map(|x| x.as_str()).collect::<Vec<_>>()));
            if i < c.scenes.len() {
                c.active = i
            } else if i == c.scenes.len() {
                let n = take!(input(t("Scene name"), name(c, c.active), 40));
                if !n.is_empty() {
                    c.scene().name = n
                }
                return c.save().map_err(|err| err.to_string());
            } else if c.scenes.len() > 1 && ask(w, t("Delete scene?")) {
                c.scenes.remove(c.active);
                c.active = c.active.min(c.scenes.len() - 1)
            }
        }
        Base => {
            let mut kind = [
                Input::Display,
                Input::Window,
                Input::Game,
                Input::Camera,
                Input::Picture,
                Input::Landscape,
            ][take!(pick(&[
                t("Display"),
                t("Window"),
                t("Game Capture"),
                t("Camera"),
                t("Image file"),
                t("Studio scene")
            ]))]
            .clone();
            if kind == Input::Landscape
                && take!(menu(
                    w,
                    r,
                    &[t("Coast"), t("Opening art")],
                    Act::Select(c.active),
                    None
                )) == 1
            {
                kind = Input::Aurora;
            }
            let (title, value) = loop {
                let (id, key) = kind.plugin();
                break match kind {
                    Input::Landscape | Input::Aurora => (String::new(), String::new()),
                    Input::Picture => {
                        let path = take!(image_file(w));
                        (
                            path.file_name().unwrap().to_string_lossy().to_string(),
                            path.to_string_lossy().into_owned(),
                        )
                    }
                    _ => match choose(w, r, id, key, lang) {
                        Choice::Value(v) => v,
                        Choice::Window => {
                            kind = Input::Window;
                            continue;
                        }
                        Choice::Cancel => return Ok(()),
                    },
                };
            };
            let s = c.scene();
            if kind == Input::Camera {
                s.camera.clear()
            }
            s.kind = kind;
            s.id = value;
            s.title = title;
        }
        Camera => {
            if c.current().kind == Input::Camera {
                return Err(t("Camera is the main source").into());
            }
            let s = c.scene();
            let v = if s.camera.is_empty() {
                0
            } else {
                take!(pick(&[t("Camera"), t("Position"), t("Size"), t("Delete")]))
            };
            match v {
                0 => {
                    s.camera = take!(choose(w, r, "dshow_input", "video_device_id", lang).value()).1
                }
                1 => {
                    s.corner = take!(pick(&[
                        t("Bottom right"),
                        t("Bottom left"),
                        t("Top right"),
                        t("Top left")
                    ]))
                }
                2 => s.size = [16, 24, 32, 40][take!(pick(&["16%", "24%", "32%", "40%"]))],
                _ => s.camera.clear(),
            }
        }
        Caption => {
            let val = take!(input(
                &format!("{} · {}", t("Caption"), t("Leave blank to remove")),
                &c.current().caption,
                54
            ));
            c.scene().caption = val
        }
        Preview => c.toggle_preview(e.busy()),
        Audio(i) => {
            c.muted[i] = !c.muted[i];
            if !c.muted[i] && c.vol[i] == 0 {
                c.vol[i] = if i == 0 { 80 } else { 90 };
            }
            if i == 0 {
                c.desktop_audio = !c.muted[0];
            }
            if let Err(err) = e.sound(c, i) {
                *c = old;
                return Err(err);
            }
        }
        Device(i) => {
            let item = take!(choose(w, r, SOUND[i], "device_id", lang).value());
            c.devices[i] = item.1;
            if i == 0 {
                c.muted[0] = false;
                c.desktop_audio = true;
                if c.vol[0] == 0 {
                    c.vol[0] = 80;
                }
            }
            if let Err(err) = e.sound(c, i) {
                *c = old;
                return Err(err);
            }
        }
        Filters(i) => {
            let mut items = vec![t("Voice preset").to_owned()];
            for (j, key) in ["Noise suppression", "Noise gate", "Compressor", "Limiter"]
                .iter()
                .enumerate()
            {
                items.push(format!(
                    "{}    {}",
                    if c.fx[i][j] { "✓" } else { "○" },
                    t(key)
                ))
            }
            items.push(format!("{}    {:+} dB", t("Gain"), c.gain[i]));
            items.push(t("Reset").into());
            let idx = take!(pick(&items.iter().map(|x| x.as_str()).collect::<Vec<_>>()));
            match idx {
                0 => {
                    c.fx[i] = [true, true, true, true];
                    c.gain[i] = 0
                }
                1..=4 => c.fx[i][idx - 1] = !c.fx[i][idx - 1],
                5 => {
                    c.gain[i] = take!(input(
                        &format!("{}  −15 … +15 dB", t("Gain")),
                        &c.gain[i].to_string(),
                        3
                    ))
                    .parse()
                    .ok()
                    .filter(|v| (-15..=15).contains(v))
                    .ok_or("−15 … +15 dB")?
                }
                _ => {
                    c.fx[i] = [false; 4];
                    c.gain[i] = 0
                }
            }
            if let Err(err) = e.effects(c, i) {
                *c = old;
                let _ = e.effects(c, i);
                return Err(err);
            }
        }
        Volume(_) => {}
        Record | Live => {
            if a == Record && c.quick.is_some() && e.output.is_none() && !e.busy() && !e.ready() {
                if c.pending {
                    c.pending = false;
                    return Ok(());
                }
                if c.current().kind == Input::Display
                    && !display_present(&c.current().id, &options("monitor_capture", "monitor_id"))
                {
                    return Err(t("Choose display").into());
                }
                if c.current().kind.built_in() {
                    let mut list = options("monitor_capture", "monitor_id");
                    let v = if list.len() == 1 {
                        list.remove(0)
                    } else {
                        take!(choose(w, r, "monitor_capture", "monitor_id", lang).value())
                    };
                    c.quick = Some(Scene {
                        kind: Input::Display,
                        id: v.1,
                        title: v.0,
                        ..Scene::blank("")
                    });
                }
                c.failed = false;
                c.fallback = false;
                if let Err(err) = e.apply(c) {
                    *c = old;
                    return Err(err);
                }
                c.pending = true;
                return Ok(());
            }
            if let Some(o) = if a == Live {
                e.stream.as_mut()
            } else {
                e.output.as_mut()
            } {
                o.stop();
                return Ok(());
            }
            if a == Live {
                if c.shared && e.output.as_ref().is_some_and(|o| o.paused.is_some()) {
                    return Err(t("Resume recording first").into());
                }
                if !e.ready() {
                    return Err(t("Waiting for video").into());
                }
                let server = if c.server.is_empty() {
                    take!(input(t("Server URL"), "rtmps://", 512))
                } else {
                    c.server.clone()
                };
                if !valid_server(&server) {
                    return Err("RTMPS / RTMP URL".into());
                }
                c.server.clone_from(&server);
                let key = take!(prompt(w, lang, t("Stream key · not saved"), "", true, 512));
                if !valid_key(&key) {
                    return Err(t("Check stream key").into());
                }
                let warning = if server.starts_with("rtmp://") {
                    t("Unencrypted connection")
                } else {
                    "RTMPS"
                };
                if ask(
                    w,
                    &format!(
                        "{} · {}\n{}p · {} fps · {} kbps\n{}",
                        warning,
                        authority(&server),
                        c.height,
                        c.fps,
                        c.rate,
                        t("Start streaming this scene?")
                    ),
                ) {
                    e.start(c, Some((&server, &key)))
                        .map_err(|_| t("Connection failed"))?
                }
            } else {
                e.start(c, None)?
            }
            return Ok(());
        }
        Shared => {
            if c.shared
                || ask(
                    w,
                    t("Sharing reduces load. Pause is unavailable while both outputs run."),
                )
            {
                c.shared = !c.shared;
                if c.shared {
                    c.quality = 0;
                }
            }
        }
        Pause => {
            if !can_pause(c.shared, e.stream.is_some()) {
                return Err(t(
                    "Sharing reduces load. Pause is unavailable while both outputs run.",
                )
                .into());
            }
            if let Some(o) = e.output.as_mut() {
                o.pause()
            }
            return Ok(());
        }
        Preset(i) => c.choose_preset(i),
        Profile => {
            let labels = std::array::from_fn::<_, 7, _>(|i| {
                if i == 6 {
                    return t("Advanced").to_owned();
                }
                if i >= 3 {
                    let (h, f, r) = EXTRA_MODES[i - 3];
                    return format!("{h}p    ·    {f} fps    ·    {} Mbps", r / 1000);
                }
                let (h, f, _) = PRESETS[i];
                format!("{}    {h}p · {f} fps", t(PRESET_NAMES[i]))
            });
            let mode = (c.height, c.fps, c.rate);
            at(PRESETS
                .iter()
                .chain(EXTRA_MODES.iter())
                .position(|v| *v == mode && c.quality == 0));
            let index = take!(pick(&labels.each_ref().map(String::as_str)));
            if index == 6 {
                c.section = 1;
                c.refresh_space();
                *page = Settings;
                return Ok(());
            }
            c.choose_preset(index);
        }
        Size => {
            let labels = HEIGHTS.map(|h| format!("{} × {}    ·    {}p", h * 16 / 9, h, h));
            at(HEIGHTS.iter().position(|h| *h == c.height));
            c.height = HEIGHTS[take!(pick(&labels.each_ref().map(String::as_str)))]
        }
        Fps => {
            at([24, 30, 50, 60, 90, 120, 144, 240]
                .iter()
                .position(|v| *v == c.fps)
                .or(Some(8)));
            let i = take!(pick(&[
                "24 fps",
                "30 fps",
                "50 fps",
                "60 fps",
                "90 fps",
                "120 fps",
                "144 fps",
                "240 fps",
                t("Custom")
            ]));
            c.fps = if i == 8 {
                take!(input(
                    &format!("{}   12 … 240 fps", t("Frame rate")),
                    &c.fps.to_string(),
                    3
                ))
                .parse()
                .ok()
                .filter(|v| (12..=240).contains(v))
                .ok_or("12 – 240 fps")?
            } else {
                [24, 30, 50, 60, 90, 120, 144, 240][i]
            };
        }
        Quality => {
            let mode = if e.encoder(c) == NV { "CQP" } else { "CRF" };
            let labels = [
                format!("CBR   ·   {} kbps", c.rate),
                format!("{mode} 16"),
                format!("{mode} 20"),
                format!("{mode} 24"),
                format!("{mode}   ·   {}", t("Custom")),
            ];
            at([0, 16, 20, 24]
                .iter()
                .position(|v| *v == c.quality)
                .or(Some(4)));
            let i = take!(pick(&labels.each_ref().map(String::as_str)));
            let q = if i == 4 {
                take!(input(
                    &format!("{mode}    1 … 51"),
                    &if c.quality == 0 { 20 } else { c.quality }.to_string(),
                    2
                ))
                .parse()
                .ok()
                .filter(|v| (1..=51).contains(v))
                .ok_or("1 – 51")?
            } else {
                [0, 16, 20, 24][i]
            };
            if q > 0 && c.shared && !ask(w, t("Separate encoders?")) {
                return Ok(());
            }
            if q != 0 || c.quality != 0 {
                c.shared = q == 0;
            }
            c.quality = q;
        }
        Encoder => {
            at(Some(c.encoder));
            let v = take!(pick(&[t("Auto"), "NVIDIA NVENC H.264", "CPU x264"]));
            if v == 1 && !e.nv {
                return Err("NVENC".into());
            }
            c.encoder = v
        }
        Rate => {
            let val = take!(input(
                &format!("{}    500 … 200000 kbps", t("Video bitrate")),
                &c.rate.to_string(),
                6
            ));
            c.rate = val
                .parse()
                .ok()
                .filter(|v| (500..=MAX_KBPS).contains(v))
                .ok_or("500 – 200000 kbps")?
        }
        Bitrate => {
            at([96, 128, 160, 192, 256, 320]
                .iter()
                .position(|v| *v == c.audio_rate));
            c.audio_rate = [96, 128, 160, 192, 256, 320][take!(pick(&[
                "96 kbps", "128 kbps", "160 kbps", "192 kbps", "256 kbps", "320 kbps"
            ]))]
        }
        FileType => {
            at(Some(c.format));
            c.format = take!(pick(&["MKV", "MP4"]))
        }
        Directory => {
            let dir = take!(pick_directory(w, t("Save folder")));
            if !dir.is_absolute() || dir.is_file() {
                return Err(t("Invalid folder").into());
            }
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            c.folder = dir;
            c.refresh_space()
        }
        Cursor => c.cursor = !c.cursor,
        Eco => {
            c.finish_preview();
            c.eco = !c.eco;
        }
        Fast => c.fast = !c.fast,
        Section(i) => {
            c.section = i;
            *page = Settings;
            return Ok(());
        }
        FocusMode => {
            *page = if c.quick.is_some() { Quick } else { Home };
            c.focus_mode = !c.focus_mode;
            return Ok(());
        }
        Motion => c.motion = !c.motion,
    }
    if c.fps != old.fps || c.height != old.height {
        if let Err(err) = e.retune(c) {
            *c = old;
            return Err(err);
        }
    }
    let resize = canvas_size(old.height) != canvas_size(c.height);
    if matches!(a, Base | Select(_) | More | Add | Cursor) {
        c.fallback = false;
        c.failed = false;
    }
    if resize
        || (a == Method && c.current().kind == Input::Display)
        || matches!(a, Base | Camera | Caption | Cursor | Select(_) | More | Add)
        || a == Lang && c.current().caption == "تا چند لحظهٔ دیگر برمی‌گردیم"
    {
        if let Err(err) = e.apply(c) {
            *c = old;
            if resize {
                e.retune(c)?;
            }
            return Err(err);
        }
    }
    c.save().map_err(|v| v.to_string())
}
fn valid_server(v: &str) -> bool {
    let Some(body) = v
        .strip_prefix("rtmps://")
        .or_else(|| v.strip_prefix("rtmp://"))
    else {
        return false;
    };
    if v.chars().any(|c| c.is_control() || c.is_whitespace()) || v.contains(['?', '#', '\\']) {
        return false;
    }
    let (authority, path) = body.split_once('/').unwrap_or((body, ""));
    if path.starts_with('/')
        || path
            .chars()
            .any(|ch| matches!(ch,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return false;
    }
    let (host, port) = if let Some(rest) = authority.strip_prefix('[') {
        let Some((addr, suffix)) = rest.split_once(']') else {
            return false;
        };
        if addr.parse::<std::net::Ipv6Addr>().is_err() {
            return false;
        }
        if suffix.is_empty() {
            return true;
        }
        let Some(port) = suffix.strip_prefix(':') else {
            return false;
        };
        ("localhost", Some(port))
    } else if let Some((h, p)) = authority.split_once(':') {
        (h, Some(p))
    } else {
        (authority, None)
    };
    host.len() <= 253
        && host.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        && port.is_none_or(|p| {
            p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u16>().is_ok_and(|n| n > 0)
        })
}
fn valid_key(k: &str) -> bool {
    !k.is_empty() && !k.contains("://") && !k.chars().any(|c| c.is_control() || c.is_whitespace())
}
pub fn authority(server: &str) -> &str {
    server
        .split_once("://")
        .and_then(|(_, v)| v.split('/').next())
        .unwrap_or_default()
}
#[test]
fn validate_server() {
    assert!(valid_server("rtmps://example.com/live"));
    assert!(valid_server("rtmp://127.0.0.1:19359/live"));
    for v in [
        "rtmp://",
        "rtmps:///test",
        "rtmp://a:b@host/live",
        "https://example.com",
        "rtmps://site/live?key=q",
    ] {
        assert!(!valid_server(v))
    }
}

#[test]
fn same_display_can_retry_but_stale_ids_never_select_a_new_screen() {
    let displays = vec![("Monitor A".to_owned(), "A".to_owned())];
    assert!(display_present("A", &displays));
    assert!(!display_present("B", &displays));
    assert!(!display_present("A", &[]));
}

fn display_present(id: &str, items: &[(String, String)]) -> bool {
    items.iter().any(|(_, v)| v == id)
}

#[test]
fn stream_destination_is_unambiguous() {
    for v in [
        "rtmp://host:0/app",
        "rtmps://host:65536/app",
        "rtmp://..",
        "rtmp://-host/live",
        "rtmp://host:/app",
        "rtmp://host:bad/app",
        "rtmp://[bad]/app",
        "rtmp://a\u{202e}b/app",
        "rtmp://host//",
    ] {
        assert!(!valid_server(v), "{v}");
    }
    assert!(valid_server("rtmps://edge-1.example.org:443/app"));
    assert!(valid_server("rtmp://[::1]:1935/live"));
    for k in ["", "  ", "a\nb", "rtmps://a/live/key"] {
        assert!(!valid_key(k));
    }
    assert!(valid_key("aBc-_?token=3&auth=1"));
}

#[test]
fn simple_navigation_does_not_open_capture_devices() {
    for a in [
        Quick,
        Settings,
        Help,
        Theme,
        Lang,
        Broadcast,
        Retry,
        Server,
        Section(1),
        Preset(2),
        Cursor,
    ] {
        assert!(!requires_engine(a), "{a:?}");
    }
    for a in [
        Home,
        Source(0),
        Audio(1),
        Device(0),
        Record,
        Live,
        Encoder,
        Quality,
    ] {
        assert!(requires_engine(a), "{a:?}");
    }
}
