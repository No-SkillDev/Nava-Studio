use crate::{engine::*, ffi::*, i18n::*, model::*, paint::*};
use std::sync::atomic::Ordering;
use Act::*;
/// Height of the header, height reserved for the transport bar, page margin.
pub const TOP: i32 = 64;
pub const BAR: i32 = 92;
const GAP: i32 = 16;
const ON_ART: u32 = 0xf4f5f3;
const ON_ART_DIM: u32 = 0xcfd3d3;

pub fn name(c: &Config, i: usize) -> &str {
    let s = c.scenes[i].name.as_str();
    match s {
        "آغاز" => c.l("Opening"),
        "دسکتاپ" => c.l("Desktop"),
        "استراحت" => c.l("Intermission"),
        _ => s,
    }
}
fn base(c: &Config, i: usize) -> &str {
    c.l(match c.scenes[i].kind {
        Input::Landscape => "Coast",
        Input::Aurora => "Opening art",
        Input::Display => "Display",
        Input::Camera => "Camera",
        Input::Window => "Window",
        Input::Game => "Game Capture",
        Input::Picture => "Image file",
    })
}
fn codec(c: &Config, e: &Engine) -> &'static str {
    if !e.loaded() && c.encoder == 0 {
        // The hardware encoder is looked up right after the window appears.
        c.l("Auto")
    } else if e.encoder(c) == NV {
        "NVENC"
    } else {
        "x264"
    }
}
fn rate_label(c: &Config, e: &Engine) -> String {
    if c.quality == 0 {
        format!("{} kbps", c.rate)
    } else {
        format!(
            "{} {}",
            if e.encoder(c) == NV { "CQP" } else { "CRF" },
            c.quality
        )
    }
}
fn profile(c: &Config) -> &str {
    c.l(c.preset().map_or("Custom", |i| PRESET_NAMES[i]))
}
fn clock(t: u64) -> String {
    format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}
fn headline(s: &str) -> &str {
    s.trim_end_matches(['.', '。'])
}
fn hourly_gb(c: &Config) -> String {
    format!("{:.1}", (c.rate + c.audio_rate) as f32 * 0.00045)
}

pub fn draw(d: &mut Canvas, c: &Config, e: &Engine, page: Act, status: &str) {
    d.clear(d.p.bg);
    header(d, c, page);
    match page {
        Home => studio(d, c, e),
        Quick => quick(d, c, e),
        Broadcast => broadcast(d, c, e),
        Settings => settings(d, c, e),
        _ => help(d, c),
    }
    footer(d, c, e, page, status)
}
fn header(d: &mut Canvas, c: &Config, page: Act) {
    let (w, p) = (d.w, d.p);
    // The waveform is also the mark on the executable and the shape of every meter.
    d.fill(R(GAP, 14, 36, 36), p.raised, 10);
    for (i, len) in [8, 16, 22, 13, 7].into_iter().enumerate() {
        d.fill(R(GAP + 7 + 5 * i as i32, 32 - len / 2, 3, len), p.accent, 2);
    }
    let nava = d.measure("Nava", 19, true) + 2;
    let studio = d.measure("Studio", 19, false) + 2;
    let x = GAP + 48;
    // The product name reads left to right in every language.
    let (a, b) = if d.rtl {
        (x + studio + 6, x)
    } else {
        (x, x + nava + 6)
    };
    d.mid(R(a, 12, nava, 40), "Nava", 19, true, p.ink);
    d.mid(R(b, 12, studio, 40), "Studio", 19, false, p.dim);

    let tabs = [
        (Quick, 0xe7f4, "Recorder"),
        (Home, 0xe714, "Studio"),
        (Broadcast, 0xe704, "Stream"),
        (Settings, 0xe713, "Settings"),
        (Help, 0xe897, "Guide"),
    ];
    let R(start, y, sw, sh) = tab_rect(w, 0);
    d.fill(R(start - 4, y - 4, 5 * sw + 8, sh + 8), p.card, 12);
    let find = |a: Act| tabs.iter().position(|t| t.0 == a);
    let here = find(page).unwrap_or_default() as f32;
    let pos = match d.glide {
        Some((from, t)) => {
            let old = find(from).map_or(here, |x| x as f32);
            old + (here - old) * t
        }
        None => here,
    };
    d.fill(
        R(start + (pos * sw as f32).round() as i32, y, sw, sh),
        p.tint,
        9,
    );
    d.fill(
        R(
            start + (pos * sw as f32).round() as i32 + sw / 2 - 13,
            y + sh - 2,
            26,
            2,
        ),
        p.accent,
        1,
    );
    for (i, (a, g, k)) in tabs.into_iter().enumerate() {
        let r = tab_rect(w, i);
        let hot = d.hit(r, a);
        let on = a == page;
        let ink = if on || hot { p.ink } else { p.dim };
        if sw < 124 || d.measure(c.l(k), 14, true) + 40 > sw {
            d.mid(r, c.l(k), 14, true, ink)
        } else {
            d.tag(r, g, c.l(k), 14, if on { p.accent } else { ink }, ink)
        }
    }
    let r = R(w - 148, 12, 132, 40);
    d.tool(R(r.0 - 92, 12, 40, 40), Folder, 0xe838);
    d.tool(R(r.0 - 48, 12, 40, 40), Theme, 0xe790);
    let hot = d.button(r, Lang, p.bg, p.raised, 10);
    let ink = if hot { p.ink } else { p.dim };
    d.icon(R(r.0 + 8, 12, 24, 40), 0xe774, 16, ink);
    d.text(R(r.0 + 40, 12, 66, 40), LANGS[c.language], 14, true, ink);
    d.chevron(R(r.0 + 106, 12, 20, 40), true, p.dim);
}
fn tab_rect(w: i32, i: usize) -> R {
    let sw = ((w - 500) / 5).clamp(100, 136);
    R((w - 5 * sw) / 2 + i as i32 * sw, 16, sw, 32)
}
/// Areas repainted while a selection slides.
pub fn glide_area(a: Act, w: i32, h: i32) -> Option<R> {
    match a {
        Home | Quick | Broadcast | Settings | Help => Some(R(0, 0, w, TOP)),
        Section(_) => Some(settings_nav(w, h)),
        _ => None,
    }
}
// Stable positions preserve muscle memory when switching to the stream desk.
fn transport_actions(w: i32) -> (R, R) {
    (R(w - 372, 0, 148, 48), R(w - 214, 0, 188, 48))
}
/// Transport bar at the lower edge.
pub fn bar(w: i32, h: i32) -> R {
    R(GAP, h - BAR + 12, w - 2 * GAP, BAR - 24)
}

pub fn footer(d: &mut Canvas, c: &Config, e: &Engine, page: Act, status: &str) {
    let p = d.p;
    let t = |k: &str| c.l(k);
    let card = bar(d.w, d.h);
    d.card(card);
    let R(x, _, _, _) = card;
    let cy = card.1 + card.3 / 2;

    if !e.busy() && matches!(page, Settings | Help) && !c.pending {
        storage_bar(d, c, card, cy);
        return;
    }
    let (rec, live) = (e.output.as_ref(), e.stream.as_ref());
    let paused = rec.is_some_and(|o| o.paused.is_some());
    let quick = c.quick.is_some();
    let idle = quick && c.current().kind.built_in();

    // Actions, trailing edge first.
    let (mut second, mut r) = transport_actions(d.w);
    second.1 = cy - 24;
    r.1 = cy - 24;
    let on_air_page = page == Broadcast;
    if on_air_page && rec.is_none() && !c.pending {
        if e.ready() {
            d.button(r, Record, p.raised, p.line, 12);
        } else {
            d.fill(r, p.raised, 12);
        }
        d.signal(
            r,
            false,
            t("Record"),
            14,
            if e.ready() { p.ink } else { p.dim },
        );
    } else {
        record_button(d, c, e, r);
    }
    if idle && !on_air_page {
        let hot = d.button(second, Folder, p.raised, p.line, 12);
        let ink = if hot { p.ink } else { blend(p.ink, p.dim, 0.3) };
        d.tag(second, 0xe838, t("Clips"), 14, ink, ink);
    } else {
        let on = live.is_some();
        let label = if live.is_some_and(|o| o.stopping.is_some()) {
            t("Stopping")
        } else if on {
            t("End live")
        } else {
            t("Go live")
        };
        if on || (e.ready() && !idle && !c.pending) {
            let (bg, hot, fg) = if on {
                (p.tint, blend(p.tint, p.accent, 0.2), p.accent)
            } else {
                if on_air_page {
                    (p.accent, blend(p.accent, p.ink, 0.12), p.bg)
                } else {
                    (p.raised, p.line, p.ink)
                }
            };
            d.button(second, Live, bg, hot, 12);
            if on {
                let size = if d.measure(label, 14, true) + 38 > second.2 {
                    13
                } else {
                    14
                };
                d.signal(second, true, label, size, fg)
            } else {
                d.tag(
                    second,
                    0xe704,
                    label,
                    14,
                    if on_air_page { fg } else { p.accent },
                    fg,
                )
            }
        } else {
            d.fill(second, blend(p.card, p.raised, 0.6), 12);
            d.tag(second, 0xe704, label, 14, p.dim, p.dim);
        }
    }
    let mut end = second.0.min(r.0) - 10;
    if rec.is_some() && can_pause(c.shared, live.is_some()) {
        let r = R(end - 48, cy - 24, 48, 48);
        d.button(r, Pause, p.raised, p.line, 12);
        d.icon(r, if paused { 0xe768 } else { 0xe769 }, 17, p.ink);
        end = r.0 - 10;
    }

    // Time, state and the format that is or will be written.
    let from = x + 20;
    if e.busy() {
        let mut at = from;
        for (stream, out) in [(false, rec), (true, live)] {
            let Some(o) = out else { continue };
            let empty = unsafe { obs_output_get_total_frames(o.raw) } == 0;
            let hold = !stream && paused;
            let label = match (stream, empty) {
                (true, _) => t(o.state()),
                _ if hold => t("Pause"),
                (false, true) => t("Waiting for keyframe"),
                _ => t("Recording"),
            };
            d.fill(
                R(at, cy - 16, 10, 10),
                if hold {
                    p.warm
                } else if stream {
                    p.accent
                } else {
                    p.red
                },
                5,
            );
            let time = clock(o.elapsed().as_secs());
            let tw = d.measure("00:00:00", 20, true) + 4;
            d.text(R(at + 20, cy - 26, tw, 30), &time, 20, true, p.ink);
            let lw = d.measure(label, 14, false).min(150) + 4;
            d.text(R(at + 28 + tw, cy - 25, lw, 30), label, 14, false, p.dim);
            at += 28 + tw + lw + 24;
        }
        if !status.is_empty() {
            d.text(
                R(at, cy - 25, (end - at).max(0), 30),
                status,
                14,
                false,
                p.dim,
            )
        }
        if let Some(o) = live.or(rec) {
            let stats = unsafe {
                format!(
                    "{} fps  ·  {}  ·  {}  ·  {} lag  ·  {} skip  ·  {} drop",
                    obs_get_active_fps().round(),
                    codec(c, e),
                    if live.is_some() {
                        format!("{} kbps", c.rate)
                    } else {
                        rate_label(c, e)
                    },
                    obs_get_lagged_frames().saturating_sub(o.lag),
                    frame_delta(video_output_get_skipped_frames(obs_get_video()), o.skips),
                    obs_output_get_frames_dropped(o.raw)
                )
            };
            d.text(R(from, cy + 3, end - from, 24), &stats, 13, false, p.dim);
        }
        return;
    }
    let tw = d.measure("00:00:00", 24, true) + 6;
    d.text(R(from, cy - 24, tw, 48), "00:00:00", 24, true, p.dim);
    d.fill(R(from + tw + 14, cy - 18, 1, 36), p.line, 0);
    let from = from + tw + 32;
    let blind = (!idle && !e.ready()) || (idle && on_air_page);
    let state = if c.remaining > 0 {
        t("Start countdown")
    } else if c.pending {
        t("Connecting to source…")
    } else if idle && on_air_page {
        t("Choose a source")
    } else if c.failed && blind {
        t("No video signal")
    } else if blind {
        t("Waiting for video")
    } else if c.muted == [true, true] {
        t("No audio")
    } else {
        t("Ready")
    };
    let label = if !status.is_empty() {
        status
    } else {
        hint_key(d.hover).map_or(state, t)
    };
    let chip = R(end - 186, cy - 18, 176, 36);
    let wide = chip.0 - from > 330;
    let room = if wide { chip.0 } else { end } - from - 12;
    d.fill(
        R(from, cy - 15, 8, 8),
        if blind || c.muted == [true, true] {
            p.warm
        } else {
            p.accent
        },
        4,
    );
    d.text(R(from + 18, cy - 25, room - 18, 28), label, 15, true, p.ink);
    let spec = format!(
        "{} × {}  ·  {} fps  ·  {}  ·  {}",
        c.width(),
        c.height,
        c.fps,
        codec(c, e),
        if on_air_page {
            format!("{} kbps", c.rate)
        } else {
            rate_label(c, e)
        }
    );
    d.text(R(from, cy + 2, room, 24), &spec, 13, false, p.dim);
    if wide {
        let key = if c.fast {
            "Fast encoding"
        } else if c.shared {
            "Shared encoder"
        } else {
            "Performance"
        };
        let hot = d.button(chip, Section(2), p.card, p.raised, 10);
        let ink = if hot { p.ink } else { p.dim };
        d.tag(chip, 0xe9d9, t(key), 13, ink, ink);
    }
}
fn record_button(d: &mut Canvas, c: &Config, e: &Engine, r: R) {
    let p = d.p;
    let t = |k: &str| c.l(k);
    let quick = c.quick.is_some();
    let active = e.output.is_some();
    let ready = e.ready() || (quick && !e.busy());
    if !(active || c.pending || ready) {
        d.fill(r, blend(p.card, p.raised, 0.6), 12);
        d.signal(r, false, t("Start recording"), 15, p.dim);
        return;
    }
    if c.pending {
        d.button(r, CancelStart, p.raised, p.line, 12);
        let label = if c.remaining > 0 {
            format!("{}  ·  {}", t("Cancel"), c.remaining)
        } else {
            t("Cancel").to_owned()
        };
        d.mid(r, &label, 15, true, p.ink);
    } else if active {
        // A calm, inverted button. Red already marks the running clock.
        d.button(r, Record, p.ink, blend(p.ink, p.bg, 0.14), 12);
        let stopping = e.output.as_ref().is_some_and(|o| o.stopping.is_some());
        let label = t(if stopping {
            "Stopping"
        } else {
            "Stop recording"
        });
        d.signal(r, true, label, 15, p.bg);
    } else {
        let heat = d.heat(Record).min(1.);
        d.wash(r.inset(-3), p.red, 0.12 + heat * 0.13, 15);
        d.button(r, Record, p.red, blend(p.red, 0xffffff, 0.07), 12);
        d.edge(r, 0xffd0c7, 0.32, 12, 1.);
        let key = match (quick, &c.current().kind) {
            (true, Input::Window) => "Record window",
            (true, Input::Game) => "Record game",
            (true, _) => "Record screen",
            _ => "Start recording",
        };
        d.signal(r, false, t(key), 15, 0xffffff);
    }
}
fn storage_bar(d: &mut Canvas, c: &Config, card: R, cy: i32) {
    let p = d.p;
    let back = if c.quick.is_some() { Quick } else { Home };
    let r = R(card.0 + card.2 - 198, cy - 24, 188, 48);
    d.button(r, back, p.raised, p.line, 12);
    let label = c.l(if back == Quick { "Recorder" } else { "Studio" });
    let arrow = if d.rtl { 0xe72a } else { 0xe72b };
    d.tag(r, arrow, label, 15, p.accent, p.ink);
    let mut end = r.0 - 24;
    if let Some((free, total)) = c.space {
        let bw = if d.w >= 1120 { 300 } else { 250 };
        let b = R(end - bw, cy + 10, bw, 4);
        capacity(d, c, b, free, total);
        let (label, left) = space_label(c, free);
        d.text(
            R(b.0, cy - 21, bw / 2 + 10, 26),
            c.l("Space left"),
            13,
            false,
            p.dim,
        );
        d.end(
            R(b.0 + bw / 2 - 40, cy - 21, bw / 2 + 40, 26),
            &if left.is_empty() {
                label
            } else {
                format!("{label}  ·  {left}")
            },
            13,
            true,
            p.ink,
        );
        end = b.0 - 24;
    }
    let path = R(card.0 + 8, cy - 26, end - card.0 - 8, 52);
    d.button(path, Folder, p.card, p.raised, 12);
    d.icon(R(path.0 + 12, path.1, 24, 52), 0xe838, 18, p.accent);
    d.text(
        R(path.0 + 48, cy - 23, path.2 - 60, 24),
        c.l("Save folder"),
        14,
        true,
        p.ink,
    );
    path_text(
        d,
        R(path.0 + 48, cy, path.2 - 60, 22),
        &c.folder.to_string_lossy(),
    );
}
fn path_text(d: &mut Canvas, r: R, s: &str) {
    // A long path is expected to end in an ellipsis, so it is not reported as clipped.
    let keep = d.clipped.take();
    let dim = d.p.dim;
    d.text(r, s, 13, false, dim);
    d.clipped = keep;
}
fn capacity(d: &Canvas, c: &Config, b: R, free: u64, total: u64) {
    let used = (1. - free as f64 / total as f64).clamp(0., 1.);
    let low = c.minutes_free().is_some_and(|m| m < 10);
    d.fill(b, d.p.line, 2);
    d.fill(
        R(b.0, b.1, ((used * b.2 as f64) as i32).max(4), b.3),
        if low { d.p.red } else { d.p.accent },
        2,
    );
}
fn space_label(c: &Config, free: u64) -> (String, String) {
    (
        format!("{:.1} GB", free as f64 / 1e9),
        c.minutes_free()
            .map(|m| format!("≈ {}h {:02}m", m / 60, m % 60))
            .unwrap_or_default(),
    )
}

pub fn contained(r: R, b: R) -> bool {
    r.0 >= b.0 && r.1 >= b.1 && r.0 + r.2 <= b.0 + b.2 && r.1 + r.3 <= b.1 + b.3
}

/// Only the statistics card and transport bar change on each stream tick.
pub fn live_stats(w: i32, h: i32) -> R {
    let right = (w * 38 / 100).clamp(380, 550);
    R(GAP, TOP + 48, w - right - 3 * GAP, h - BAR - TOP - 48 - 142)
}
fn broadcast(d: &mut Canvas, c: &Config, e: &Engine) {
    let p = d.p;
    let t = |k: &str| c.l(k);
    let R(x, y, w, h) = live_stats(d.w, d.h);
    let live = e.stream.as_ref();
    let dest = crate::actions::authority(&c.server);
    let quick = c.quick.is_some();
    let absent = quick && c.current().kind.built_in();
    d.text(R(x + 4, TOP, 400, 40), t("Live controls"), 22, true, p.ink);
    let spec = format!(
        "{}p  ·  {} fps  ·  {}  ·  {} kbps",
        c.height,
        c.fps,
        codec(c, e),
        c.rate
    );
    d.end(R(d.w - 456, TOP, 436, 40), &spec, 14, true, p.dim);
    let card = R(x, y, w, h);
    d.card(card);
    let state = t(live.map_or("Off air", Output::state));
    let tone = match live.map(Output::state) {
        Some("Live") => p.accent,
        None => p.dim,
        _ => p.warm,
    };
    let bw = d.measure(state, 14, true) + 46;
    let badge = R(x + w - bw - 22, y + 18, bw, 32);
    d.wash(badge, tone, 0.12, 16);
    d.fill(R(badge.0 + 15, badge.1 + 12, 8, 8), tone, 4);
    d.text(R(badge.0 + 31, badge.1, bw - 32, 32), state, 14, true, tone);
    d.icon(R(x + 20, y + 14, 28, 40), 0xe704, 20, p.accent);
    d.text(
        R(x + 58, y + 14, w - bw - 90, 40),
        t("Stream health"),
        18,
        true,
        p.ink,
    );
    let chart = R(x + 22, y + 146, w - 44, h - 191);
    let col = (w - 44) / 3;
    let speed = live
        .and_then(|o| o.transfer.kbps())
        .map_or("—".to_string(), |n| format!("{n}"));
    let lost = live.map_or("—".to_string(), |o| unsafe {
        obs_output_get_frames_dropped(o.raw).to_string()
    });
    let fps = live.map_or("—".to_string(), |_| unsafe {
        format!("{:.1}", obs_get_active_fps())
    });
    for (i, (k, value)) in [
        (t("Upload rate"), speed.as_str()),
        ("FPS", fps.as_str()),
        (t("Dropped frames"), lost.as_str()),
    ]
    .iter()
    .enumerate()
    {
        let left = x + 24 + col * i as i32;
        d.text(R(left, y + 69, col - 8, 24), k, 13, false, p.dim);
        d.text(
            R(left, y + 93, col - 8, 39),
            value,
            26,
            true,
            if i == 0 { p.accent } else { p.ink },
        );
    }
    let R(cx, cy, cw, ch) = chart;
    d.fill(chart, blend(p.card, p.bg, 0.64), 12);
    for j in 1..4 {
        d.wash(R(cx + 14, cy + ch * j / 4, cw - 28, 1), p.dim, 0.16, 0);
    }
    let mut ceiling = c.rate;
    if let Some(o) = live {
        let n = o.transfer.count().max(1);
        let hist = &o.transfer.history[30 - n..];
        let max = c
            .rate
            .max(hist.iter().flatten().copied().max().unwrap_or(0))
            .max(1);
        ceiling = max;
        for (i, sample) in hist.iter().enumerate() {
            if let Some(rate) = sample {
                let height = ((*rate as f64 / max as f64) * (ch - 24) as f64) as i32;
                let col = (cw - 24) / n as i32;
                let left = cx + (cw - col * n as i32) / 2 + col * i as i32;
                if height > 0 {
                    d.fill(
                        R(left, cy + ch - 12 - height, col - 4, height),
                        blend(p.tint, p.accent, 0.28 + (i + 1) as f32 * 0.72 / n as f32),
                        4,
                    );
                }
            }
        }
    } else {
        // The idle desk explains when measurements begin. Never show a simulated trace.
        let mid = cx + cw / 2;
        let y = cy + ch / 2;
        if ch > 110 {
            d.fill(R(mid - 31, y - 55, 62, 62), blend(p.card, p.bg, 0.64), 30);
            d.fill(R(mid - 25, y - 49, 50, 50), p.tint, 25);
            d.icon(R(mid - 25, y - 49, 50, 50), 0xe9d9, 23, p.accent);
        }
        let msg = t("Measured after connection");
        let width = d.measure(msg, 14, true) + 36;
        let chip = R(
            cx + (cw - width) / 2,
            cy + (ch - 36) / 2 + if ch > 110 { 28 } else { 0 },
            width,
            36,
        );
        d.fill(chip, p.raised, 18);
        d.mid(chip, msg, 14, true, p.dim);
    }
    let period = live.map_or(0, |o| o.transfer.period_secs());
    if period > 0 {
        d.text(
            R(cx, cy + ch + 4, cw / 2, 30),
            &format!("−{period} s"),
            12,
            false,
            p.dim,
        );
    }
    d.end(
        R(cx + cw / 2, cy + ch + 4, cw / 2, 30),
        &format!("0 – {ceiling} kbps"),
        12,
        false,
        p.dim,
    );
    let sy = y + h + 14;
    d.card(R(x, sy, w, 128));
    let label = if absent {
        t("Choose a source")
    } else if quick {
        &c.current().title
    } else {
        name(c, c.active)
    };
    d.fill(
        R(x + 22, sy + 28, 9, 9),
        if absent || !e.ready() {
            p.warm
        } else {
            p.accent
        },
        5,
    );
    d.text(R(x + 42, sy + 12, w - 116, 40), label, 16, true, p.ink);
    d.tool(
        R(x + w - 56, sy + 10, 40, 40),
        if quick { Quick } else { Home },
        0xe7b3,
    );
    if quick {
        let col = (w - 60) / 3;
        for (i, (label, kind)) in [
            ("Screen", Input::Display),
            ("Window", Input::Window),
            ("Game", Input::Game),
        ]
        .into_iter()
        .enumerate()
        {
            let r = R(x + 22 + i as i32 * (col + 8), sy + 62, col, 46);
            let on = c.current().kind == kind;
            let bg = if on { p.tint } else { p.raised };
            if e.busy() {
                d.fill(r, bg, 10)
            } else {
                d.button(r, Source(i), bg, p.line, 10);
            }
            let fg = if on {
                p.accent
            } else if e.busy() {
                p.dim
            } else {
                p.ink
            };
            d.tag(r, input_icon(&kind), t(label), 14, fg, fg);
        }
    } else {
        let r = R(x + 22, sy + 62, w - 44, 46);
        d.button(r, Home, p.raised, p.line, 10);
        d.tag(r, 0xe714, t("Studio"), 14, p.accent, p.ink);
    }
    let rx = x + w + GAP;
    let rw = d.w - GAP - rx;
    let bottom = d.h - BAR;
    d.card(R(rx, y, rw, bottom - y));
    let left = rx + 22;
    let width = rw - 44;
    d.text(
        R(left, y + 14, width, 40),
        t("Live destination"),
        18,
        true,
        p.ink,
    );
    let r = R(left, y + 64, width, 56);
    if live.is_some() {
        d.fill(r, p.raised, 12);
    } else {
        d.button(r, Server, p.raised, p.line, 12);
    }
    d.icon(R(left + 10, r.1, 36, 56), 0xe774, 18, p.accent);
    d.text(
        R(left + 52, r.1, width - 94, 56),
        if dest.is_empty() {
            t("Server URL")
        } else {
            dest
        },
        15,
        true,
        p.ink,
    );
    if live.is_none() {
        d.icon(R(left + width - 36, r.1, 24, 56), 0xe70f, 15, p.dim);
    }
    d.para(
        R(left, y + 130, width, 50),
        t(if c.server.starts_with("rtmp://") {
            "Unencrypted connection"
        } else {
            "Enter the key at start. It is never saved."
        }),
        14,
        if c.server.starts_with("rtmp://") {
            p.warm
        } else {
            p.dim
        },
    );
    let r = R(left, y + 182, width, 62);
    if live.is_none() {
        d.button(r, Retry, p.card, p.raised, 10);
    }
    d.text(
        R(left + 4, r.1 + 4, width - 68, 26),
        t("Auto reconnect"),
        15,
        true,
        p.ink,
    );
    d.text(
        R(left + 4, r.1 + 30, width - 68, 26),
        t("Up to 3 retries"),
        13,
        false,
        p.dim,
    );
    d.switch(Retry, R(left + width - 50, r.1 + 19, 44, 24), c.retry);
    d.rule(left, y + 255, width);
    let ay = y + 266;
    d.text(R(left, ay, width, 36), t("Audio inputs"), 16, true, p.ink);
    for (i, k) in ["System audio", "Microphone"].iter().enumerate() {
        let r = R(left, ay + 38 + 48 * i as i32, width, 46);
        d.button(r, Audio(i), p.card, p.raised, 10);
        let on = !c.muted[i];
        d.icon(
            R(left + 2, r.1, 30, 46),
            if i == 0 { 0xe767 } else { 0xe720 },
            18,
            if on { p.accent } else { p.dim },
        );
        d.text(
            R(left + 42, r.1, width - 104, 46),
            t(k),
            14,
            true,
            if on { p.ink } else { p.dim },
        );
        d.switch(Audio(i), R(left + width - 50, r.1 + 11, 44, 24), on);
    }
    if bottom - ay >= 290 {
        d.rule(left, ay + 148, width);
        let spec = format!("{} kbps  ·  AAC {} kbps", c.rate, c.audio_rate);
        let z = ay + 163;
        d.icon(R(left, z, 34, 44), 0xe9d9, 18, p.accent);
        d.text(
            R(left + 42, z, width - 44, 22),
            &format!("H.264   /   {}   /   CBR", codec(c, e)),
            14,
            true,
            p.ink,
        );
        d.text(
            R(left + 42, z + 22, width - 44, 22),
            &spec,
            13,
            false,
            p.dim,
        );
    }
    let r = R(left, bottom - 66, width, 46);
    d.button(r, Section(1), p.tint, p.raised, 12);
    d.tag(r, 0xe713, t("Stream settings"), 14, p.accent, p.ink);
}
/// Centred message used whenever the stage has no picture.
#[allow(clippy::too_many_arguments)]
fn notice(
    d: &mut Canvas,
    r: R,
    glyph: u32,
    tone: u32,
    title: &str,
    body: &str,
    act: Option<(Act, &str)>,
) {
    let p = d.p;
    let cy = r.1 + r.3 / 2 - if act.is_some() { 28 } else { 6 };
    let mid = r.0 + r.2 / 2;
    d.icon(R(mid - 30, cy - 72, 60, 48), glyph, 34, tone);
    d.mid(R(r.0 + 16, cy - 14, r.2 - 32, 34), title, 20, true, p.ink);
    if !body.is_empty() {
        d.mid(R(r.0 + 16, cy + 20, r.2 - 32, 26), body, 14, false, p.dim);
    }
    if let Some((a, label)) = act {
        let bw = (d.measure(label, 14, true) + 48).clamp(140, r.2 - 32);
        let b = R(mid - bw / 2, cy + 60, bw, 40);
        d.button(b, a, p.raised, p.line, 10);
        d.mid(b, label, 14, true, p.ink);
    }
}

// ---------------------------------------------------------------- Studio
struct Desk {
    sources: R,
    mixer: R,
    title: R,
    stage: R,
    strip: R,
}
fn desk(w: i32, h: i32, focus: bool) -> Desk {
    let side = (w * 26 / 100).clamp(300, 352);
    let (y, end) = (TOP, h - BAR);
    let total = end - y - 12;
    let row = ((total - 56 - 268) / 3).clamp(56, 84);
    let sh = 56 + 3 * row;
    let x = if focus { GAP } else { 2 * GAP + side };
    let ww = w - x - GAP;
    let strip = if focus {
        0
    } else {
        ((h - 194) / 5).clamp(112, 164)
    };
    Desk {
        sources: R(GAP, y, side, sh),
        mixer: R(GAP, y + sh + 12, side, total - sh),
        title: R(x, y, ww, 40),
        stage: R(
            x,
            y + 48,
            ww,
            end - y - 48 - if focus { 0 } else { strip + 8 },
        ),
        strip: R(x, end - strip, ww, strip),
    }
}
fn studio(d: &mut Canvas, c: &Config, e: &Engine) {
    let p = d.p;
    let t = |k: &str| c.l(k);
    let k = desk(d.w, d.h, c.focus_mode);
    let s = c.current();
    let show = c.show_preview(e.busy());
    let ready = e.ready();
    let tone = if !ready {
        p.warm
    } else if e.busy() {
        p.red
    } else {
        p.accent
    };
    let R(x, y, ww, th) = k.title;
    // Tools on the trailing edge, title in what is left.
    let zoom = R(x + ww - 40, y, 40, th);
    if c.focus_mode {
        d.fill(zoom, p.raised, 10);
    }
    d.tool(zoom, FocusMode, if c.focus_mode { 0xe73f } else { 0xe740 });
    d.tool(
        R(zoom.0 - 44, y, 40, th),
        Preview,
        if show { 0xe7b3 } else { 0xed1a },
    );
    let q = R(zoom.0 - 44 - 252, y + 2, 244, 36);
    d.button(q, Profile, p.card, p.raised, 10);
    let spec = format!("{}p · {} fps", c.height, c.fps);
    let sw = d.measure(&spec, 13, false) + 4;
    d.text(R(q.0 + 14, q.1, 206 - sw, 36), profile(c), 14, true, p.ink);
    d.end(R(q.0 + 216 - sw, q.1, sw, 36), &spec, 13, false, p.dim);
    d.chevron(R(q.0 + 220, q.1, 18, 36), true, p.dim);
    d.fill(R(x + 4, y + th / 2 - 4, 8, 8), tone, 4);
    d.text(
        R(x + 22, y, q.0 - x - 34, th),
        name(c, c.active),
        19,
        true,
        p.ink,
    );

    let a = k.stage;
    let rw = a.2.min(a.3 * 16 / 9);
    let rh = rw * 9 / 16;
    let r = R(a.0 + (a.2 - rw) / 2, a.1 + (a.3 - rh) / 2, rw, rh);
    if show && ready && poster(c) {
        d.picture(r, s.kind == Input::Aurora, 14);
        if e.busy() {
            d.edge(r, p.red, 1., 14, 2.);
        }
    } else if show && ready {
        d.stroke(r, 0x0b0c0d, if e.busy() { p.red } else { p.line }, 6);
        d.view = d.px(r.inset(3));
    } else {
        d.card(a);
        if !show {
            let act = Some((Preview, t("Click to show")));
            notice(d, a, 0xed1a, p.dim, t("Preview paused"), "", act);
        } else if c.failed {
            let act = (!e.busy()).then_some((Reconnect, t("Retry")));
            notice(d, a, 0xe7ba, p.warm, t("No video signal"), &s.title, act);
        } else {
            let msg = t("Connecting to source…");
            notice(d, a, input_icon(&s.kind), p.accent, msg, &s.title, None);
        }
    }
    if c.focus_mode {
        return;
    }
    scenes(d, c, k.strip);
    sources(d, c, k.sources);
    mixer(d, c, k.mixer);
}
fn scenes(d: &mut Canvas, c: &Config, r: R) {
    let p = d.p;
    let R(x, y, w, h) = r;
    let title = c.l("Scenes");
    let tw = d.measure(title, 15, true) + 4;
    d.text(R(x + 2, y, tw, 34), title, 15, true, p.ink);
    d.text(
        R(x + tw + 12, y, 80, 34),
        &format!("{} / {}", c.active + 1, c.scenes.len()),
        13,
        false,
        p.dim,
    );
    d.tool(R(x + w - 36, y, 36, 32), More, 0xe712);
    let (first, count, tile) = strip(w, c.scenes.len(), c.active);
    let (b, th) = (y + 38, h - 38);
    for (j, i) in (first..first + count).enumerate() {
        let r = R(x + j as i32 * (tile + 12), b, tile, th);
        let on = i == c.active;
        let hot = d.hit(r, Select(i));
        let scene = &c.scenes[i];
        let art = scene.kind.built_in();
        if art {
            d.picture(r, scene.kind == Input::Aurora, 12);
            d.scrim(R(r.0, b + th / 3, tile, th - th / 3), 0., 0.86, 12);
        } else {
            // Never sample an inactive screen, camera or game.
            d.fill(r, p.card, 12);
            let ir = R(r.0, b + 2, tile, th - 26);
            d.icon(ir, input_icon(&scene.kind), 24, p.accent);
        }
        let key = R(r.0 + 8, b + 8, 28, 20);
        d.wash(key, 0x0b0c0d, if art { 0.66 } else { 0.0 }, 6);
        d.mid(
            key,
            &format!("F{}", i + 1),
            12,
            true,
            if art { ON_ART } else { p.dim },
        );
        d.text(
            R(r.0 + 12, b + th - 32, tile - 24, 28),
            name(c, i),
            14,
            true,
            if art { ON_ART } else { p.ink },
        );
        if on {
            d.edge(r, p.accent, 1., 12, 2.);
        } else if hot {
            d.edge(r, p.dim, d.progress, 12, 1.);
        } else if !art {
            d.edge(r, p.line, 1., 12, 1.);
        }
    }
    let plus = R(x + count as i32 * (tile + 12), b, 56, th);
    let hot = d.button(plus, Add, p.card, p.raised, 12);
    d.edge(plus, p.line, 1., 12, 1.);
    d.icon(plus, 0xe710, 16, if hot { p.ink } else { p.dim });
}
fn sources(d: &mut Canvas, c: &Config, card: R) {
    let p = d.p;
    let t = |k: &str| c.l(k);
    let s = c.current();
    d.card(card);
    let R(x, y, w, h) = card;
    d.text(R(x + 16, y + 6, w - 32, 42), t("Sources"), 16, true, p.ink);
    let row = (h - 56) / 3;
    let cam = !s.camera.is_empty();
    let cap = !s.caption.is_empty();
    let video = if s.title.is_empty() {
        base(c, c.active)
    } else {
        s.title.as_str()
    };
    let state = |on| if on { t("On") } else { t("Off") };
    let words = if s.caption == "تا چند لحظهٔ دیگر برمی‌گردیم" {
        t("Back shortly")
    } else if cap {
        &s.caption
    } else {
        t("Off")
    };
    for (i, (a, g, title, sub, on)) in [
        (Base, input_icon(&s.kind), t("Main video"), video, true),
        (Camera, 0xe714, t("Webcam"), state(cam), cam),
        (Caption, 0xe8d2, t("Caption"), words, cap),
    ]
    .into_iter()
    .enumerate()
    {
        let r = R(x + 8, y + 48 + i as i32 * row, w - 16, row - 4);
        let cy = r.1 + r.3 / 2;
        let hot = d.button(r, a, p.card, p.raised, 10);
        let ir = R(r.0 + 8, cy - 20, 40, 40);
        if i == 0 && s.kind.built_in() {
            d.picture(ir, s.kind == Input::Aurora, 8)
        } else {
            d.fill(
                ir,
                if on {
                    p.tint
                } else if hot {
                    p.line
                } else {
                    p.raised
                },
                8,
            );
            d.icon(ir, g, 17, if on { p.accent } else { p.dim });
        }
        d.text(R(r.0 + 60, cy - 23, r.2 - 100, 24), title, 15, true, p.ink);
        d.text(R(r.0 + 60, cy, r.2 - 100, 22), sub, 13, false, p.dim);
        let mark = R(r.0 + r.2 - 34, cy - 14, 26, 28);
        let ink = if hot { p.ink } else { p.dim };
        if on {
            d.chevron(mark, false, ink)
        } else {
            d.icon(mark, 0xe710, 13, ink)
        }
    }
}
/// Row height and level strip of a mixer channel.
fn channel(card: R, i: usize) -> (R, R) {
    let line = ((card.3 - 56) / 2).clamp(96, 164);
    let r = R(
        card.0 + 16,
        card.1 + 48 + i as i32 * line,
        card.2 - 32,
        line,
    );
    let thick = if line >= 132 { 14 } else { 8 };
    (r, R(r.0, r.1 + 42 + (line - 96) / 6, r.2, thick))
}
fn mixer(d: &mut Canvas, c: &Config, card: R) {
    let p = d.p;
    let t = |k: &str| c.l(k);
    d.card(card);
    d.text(
        R(card.0 + 16, card.1 + 6, card.2 - 32, 42),
        t("Audio mixer"),
        16,
        true,
        p.ink,
    );
    for i in 0..2 {
        let (r, strip) = channel(card, i);
        let on = !c.muted[i];
        if i == 1 {
            d.rule(r.0, r.1 - 2, r.2);
        }
        let mute = R(r.0 - 6, r.1 + 3, 34, 34);
        d.button(mute, Audio(i), p.card, p.raised, 9);
        let g = match (i, on) {
            (0, true) => 0xe767,
            (0, false) => 0xe74f,
            (_, true) => 0xe720,
            _ => 0xf781,
        };
        d.icon(mute, g, 17, if on { p.accent } else { p.dim });
        d.text(
            R(r.0 + 36, r.1 + 3, r.2 - 116, 34),
            t(["System audio", "Microphone"][i]),
            14,
            true,
            if on { p.ink } else { p.dim },
        );
        d.tool(R(r.0 + r.2 - 30, r.1 + 3, 34, 34), Device(i), 0xe712);
        let fx = R(r.0 + r.2 - 72, r.1 + 7, 36, 26);
        let active = c.fx[i].iter().any(|v| *v) || c.gain[i] != 0;
        d.button(
            fx,
            Filters(i),
            if active { p.tint } else { p.card },
            p.raised,
            7,
        );
        d.mid(fx, "FX", 12, true, if active { p.accent } else { p.dim });
        meter(d, strip, i, on);
        if strip.3 > 8 {
            for (j, db) in ["-60", "-40", "-20", "0"].into_iter().enumerate() {
                let at = strip.0 + strip.2 * j as i32 / 3;
                let b = R(at - 14, strip.1 + strip.3 + 4, 28, 16);
                match j {
                    0 => d.text(R(strip.0, b.1, 28, 16), db, 11, false, p.dim),
                    3 => d.end(R(at - 28, b.1, 28, 16), db, 11, false, p.dim),
                    _ => d.mid(b, db, 11, false, p.dim),
                }
            }
        }
        let y = r.1 + r.3 - if r.3 >= 132 { 30 } else { 24 };
        slider(d, R(r.0, y, r.2 - 52, 0), c.vol[i], on, i);
        d.end(
            R(r.0 + r.2 - 46, y - 13, 46, 26),
            &format!("{}%", c.vol[i]),
            13,
            false,
            p.dim,
        );
    }
}
fn slider(d: &mut Canvas, r: R, value: u32, on: bool, i: usize) {
    let p = d.p;
    // The pointer handler reads the same 6 px inset back from this rectangle.
    let (x, y, len) = (r.0 + 8, r.1, r.2 - 16);
    let pos = len * value as i32 / 100;
    let hot = d.hit(R(x - 6, y - 14, len + 12, 28), Volume(i));
    d.fill(R(x, y - 2, len, 4), p.line, 2);
    d.fill(R(x, y - 2, pos, 4), if on { p.accent } else { p.dim }, 2);
    let n = if hot { 9 } else { 8 };
    d.fill(R(x + pos - n, y - n, 2 * n, 2 * n), p.card, n);
    let n = n - 2;
    d.fill(
        R(x + pos - n, y - n, 2 * n, 2 * n),
        if on { p.ink } else { p.dim },
        n,
    );
}
fn meter(d: &mut Canvas, r: R, channel: usize, on: bool) {
    let m = Meter {
        r,
        channel,
        bg: d.p.card,
        on,
    };
    d.level(m, LEVEL[channel].load(Ordering::Relaxed));
    d.meters.push(m);
}

// -------------------------------------------------------------- Settings
pub fn settings_nav(w: i32, h: i32) -> R {
    R(GAP, TOP, (w * 22 / 100).clamp(228, 276), h - BAR - TOP)
}
fn settings(d: &mut Canvas, c: &Config, e: &Engine) {
    let (w, h, p) = (d.w, d.h, d.p);
    let t = |k: &str| c.l(k);
    let pages = [
        ("Output", 0xe7f4),
        ("Advanced", 0xe9e9),
        ("Performance", 0xe9d9),
        ("Audio mixer", 0xe767),
        ("Workspace", 0xe771),
    ];
    let idx = c.section.min(pages.len() - 1);
    let nav = settings_nav(w, h);
    d.card(nav);
    let R(nx, ny, nw, nh) = nav;
    d.text(
        R(nx + 20, ny + 8, nw - 40, 44),
        t("Settings"),
        18,
        true,
        p.ink,
    );
    let pos = match d.glide {
        Some((Section(i), t)) => i as f32 + (idx as f32 - i as f32) * t,
        _ => idx as f32,
    };
    let top = ny + 56;
    d.fill(
        R(nx + 8, top + (44. * pos).round() as i32, nw - 16, 40),
        p.raised,
        10,
    );
    for (i, (k, g)) in pages.iter().enumerate() {
        let r = R(nx + 8, top + 44 * i as i32, nw - 16, 40);
        let on = i == idx;
        let hot = d.hit(r, Section(i));
        if hot && !on {
            d.wash(r, p.raised, d.progress * 0.6, 10);
        }
        let ink = if on || hot { p.ink } else { p.dim };
        let ir = R(r.0 + 10, r.1, 24, 40);
        d.icon(ir, *g, 17, if on { p.accent } else { ink });
        d.text(R(r.0 + 44, r.1, r.2 - 52, 40), t(k), 15, true, ink);
    }
    let b = ny + nh - 100;
    d.rule(nx + 20, b, nw - 40);
    d.text(R(nx + 20, b + 10, nw - 40, 28), profile(c), 15, true, p.ink);
    d.text(
        R(nx + 20, b + 36, nw - 40, 24),
        &format!("{}p · {} fps · {}", c.height, c.fps, codec(c, e)),
        13,
        false,
        p.dim,
    );
    let estimate = if c.quality == 0 {
        format!("≈ {} GB {}", hourly_gb(c), t("per hour"))
    } else {
        rate_label(c, e)
    };
    d.text(R(nx + 20, b + 60, nw - 40, 24), &estimate, 13, false, p.dim);

    let left = nx + nw + GAP;
    let width = (w - left - GAP).min(1040);
    let x = left + (w - GAP - left - width) / 2;
    d.text(
        R(x + 4, ny, width - 280, 44),
        t(pages[idx].0),
        22,
        true,
        p.ink,
    );
    if idx == 1 {
        let r = R(x + width - 236, ny + 3, 236, 38);
        d.button(r, Profile, p.card, p.raised, 10);
        d.text(R(r.0 + 14, r.1, 100, 38), profile(c), 14, true, p.ink);
        d.end(
            R(r.0 + 96, r.1, 110, 38),
            &format!("{}p · {} fps", c.height, c.fps),
            13,
            false,
            p.dim,
        );
        d.chevron(R(r.0 + 211, r.1, 18, 38), true, p.dim);
    }
    let mut top = ny + 56;
    if idx == 0 {
        let gap = 12;
        let tile = (width - 2 * gap) / 3;
        for i in 0..PRESETS.len() {
            preset_tile(d, c, R(x + i as i32 * (tile + gap), top, tile, 116), i);
        }
        top += 116 + 16;
    }
    let rows = setting_rows(c, e, idx);
    let count = rows.len() as i32;
    let line = ((h - BAR - top - 16) / count).min(72);
    d.card(R(x, top, width, count * line + 16));
    let field = (width * 42 / 100).clamp(230, 400);
    for (j, (act, key, value, g)) in rows.into_iter().enumerate() {
        let b = top + 8 + j as i32 * line;
        let cy = b + line / 2;
        if j > 0 {
            d.rule(x + 60, b, width - 76);
        }
        let r = R(x + 8, b + 3, width - 16, line - 6);
        let hot = d.hit(r, act);
        if hot {
            d.wash(r, p.raised, d.progress * 0.5, 10);
        }
        d.icon(
            R(x + 20, cy - 18, 24, 36),
            g,
            17,
            if hot { p.accent } else { p.dim },
        );
        let toggle = match act {
            Audio(i) => Some(!c.muted[i]),
            Cursor => Some(c.cursor),
            Motion => Some(c.motion),
            Minimize => Some(c.minimize),
            Shared => Some(c.shared),
            Eco => Some(c.eco),
            Fast => Some(c.fast),
            _ => None,
        };
        if let Some(on) = toggle {
            let two = !value.is_empty();
            let up = if two { 12 } else { 0 };
            d.text(
                R(x + 60, cy - 14 - up, width - 140, 28),
                t(key),
                15,
                true,
                p.ink,
            );
            if two {
                d.text(R(x + 60, cy, width - 140, 24), &value, 13, false, p.dim);
            }
            d.switch(act, R(x + width - 64, cy - 12, 44, 24), on);
            continue;
        }
        let f = R(x + width - 16 - field, cy - 19, field, 38);
        d.text(
            R(x + 60, cy - 16, f.0 - x - 72, 32),
            t(key),
            15,
            true,
            p.ink,
        );
        d.fill(f, blend(p.raised, p.line, d.heat(act).min(1.) * 0.7), 9);
        let room = R(f.0 + 14, f.1, field - 48, 38);
        let keep = d.clipped.take();
        d.text(room, &value, 14, false, p.ink);
        d.clipped = keep;
        d.chevron(
            R(f.0 + field - 30, f.1, 20, 38),
            !matches!(act, Section(_)),
            p.dim,
        );
    }
}
fn preset_tile(d: &mut Canvas, c: &Config, r: R, i: usize) {
    let p = d.p;
    let (res, fps, rate) = PRESETS[i];
    let on = c.preset() == Some(i);
    d.button(r, Preset(i), if on { p.tint } else { p.card }, p.raised, 14);
    d.edge(
        r,
        if on { p.accent } else { p.line },
        1.,
        14,
        if on { 2. } else { 1. },
    );
    let R(x, y, w, _) = r;
    d.text(
        R(x + 18, y + 12, w - 60, 24),
        c.l(PRESET_NAMES[i]),
        14,
        true,
        if on { p.accent } else { p.dim },
    );
    if on {
        d.icon(R(x + w - 38, y + 12, 22, 24), 0xe73e, 14, p.accent);
    }
    let big = format!("{res}p");
    let bw = d.measure(&big, 30, true) + 4;
    d.text(R(x + 18, y + 38, bw, 42), &big, 30, true, p.ink);
    d.text(
        R(x + 26 + bw, y + 47, w - bw - 36, 30),
        &format!("{fps} fps"),
        15,
        false,
        p.dim,
    );
    d.text(
        R(x + 18, y + 82, w - 32, 24),
        &format!("{} Mbps", rate / 1000),
        13,
        false,
        p.dim,
    );
}
type Row = (Act, &'static str, String, u32);
fn setting_rows(c: &Config, e: &Engine, idx: usize) -> Vec<Row> {
    let t = |k: &str| c.l(k);
    let auto = codec(c, e);
    match idx {
        0 => vec![
            (
                Countdown,
                "Start countdown",
                if c.countdown == 0 {
                    t("Off").into()
                } else {
                    format!("{} s", c.countdown)
                },
                0xe823,
            ),
            (
                FileType,
                "File type",
                ["MKV", "MP4"][c.format].into(),
                0xe8a5,
            ),
            (
                Directory,
                "Save folder",
                c.folder.to_string_lossy().to_string(),
                0xe838,
            ),
            (
                Section(1),
                "Advanced",
                format!("{}  ·  {}", auto, rate_label(c, e)),
                0xe9e9,
            ),
        ],
        1 => vec![
            (
                Size,
                "Resolution",
                format!("{} × {}", c.width(), c.height),
                0xe7f4,
            ),
            (Fps, "Frame rate", format!("{} fps", c.fps), 0xe916),
            (
                Encoder,
                "Encoder",
                match c.encoder {
                    0 if e.loaded() => format!("{}  ·  {}", t("Auto"), auto),
                    0 => t("Auto").into(),
                    1 => "NVENC".into(),
                    _ => "x264".into(),
                },
                0xe950,
            ),
            (
                Quality,
                "Quality",
                if c.quality == 0 {
                    "CBR".to_owned()
                } else {
                    rate_label(c, e)
                },
                0xe9a6,
            ),
            (
                Rate,
                if c.quality == 0 {
                    "Video bitrate"
                } else {
                    "Stream bitrate"
                },
                format!("{} kbps", c.rate),
                0xe9d9,
            ),
            (
                Bitrate,
                "Audio bitrate",
                format!("{} kbps", c.audio_rate),
                0xe767,
            ),
            (
                Keyint,
                "Keyframe interval",
                format!("{} s", c.keyint),
                0xe823,
            ),
        ],
        2 => vec![
            (
                Method,
                "Capture method",
                match c.method {
                    0 => t("Auto").to_owned() + "  ·  WGC → DXGI",
                    1 => "Windows Graphics Capture".into(),
                    _ => "DXGI".into(),
                },
                0xe7f4,
            ),
            (
                Shared,
                "Shared encoder",
                t("Encode once to save resources. Turn off to pause recording while live.").into(),
                0xe71b,
            ),
            (
                Eco,
                "Hide preview on start",
                t("Pause the preview while recording or live.").into(),
                0xe7b3,
            ),
            (
                Fast,
                "Fast encoding",
                t("Reduce load at the cost of some detail.").into(),
                0xe945,
            ),
        ],
        3 => (0..2)
            .flat_map(|i| {
                let n = c.fx[i].iter().filter(|v| **v).count();
                let device = t(if c.devices[i] == "default" {
                    "Default device"
                } else {
                    "Custom"
                });
                [
                    (
                        Audio(i),
                        ["System audio", "Microphone"][i],
                        String::new(),
                        [0xe767, 0xe720][i],
                    ),
                    (Device(i), "Device", device.into(), 0xe7f4),
                    (
                        Filters(i),
                        "Filters",
                        format!("{n} FX  ·  {:+} dB", c.gain[i]),
                        0xe9e9,
                    ),
                ]
            })
            .collect(),
        _ => vec![
            (Lang, "Language", LANGS[c.language].into(), 0xe774),
            (
                Theme,
                "Theme",
                t(["Midnight", "Daylight", "Plum"][c.theme]).into(),
                0xe790,
            ),
            (Minimize, "Minimize on record", String::new(), 0xe921),
            (Motion, "Animations", String::new(), 0xe768),
            (Cursor, "Capture cursor", String::new(), 0xe8b0),
        ],
    }
}

// ----------------------------------------------------------------- Guide
fn help(d: &mut Canvas, c: &Config) {
    let (w, h, p) = (d.w, d.h, d.p);
    let t = |k: &str| c.l(k);
    let width = (w - 2 * GAP).min(1280);
    let x = (w - width) / 2;
    d.text(
        R(x + 4, TOP, width - 240, 44),
        t("Quick start"),
        22,
        true,
        p.ink,
    );
    let focus = R(x + width - 176, TOP + 2, 176, 40);
    d.button(focus, FocusMode, p.bg, p.raised, 10);
    d.end(
        R(focus.0 + 8, focus.1, 112, 40),
        t("Focus"),
        14,
        true,
        p.dim,
    );
    keycap(d, focus.0 + 130, focus.1 + 7, "F11");
    let top = TOP + 56;
    let tile = (width - 12) / 2;
    // Three rows of notes, then one row of shortcuts.
    let foot = 84;
    let height = ((h - BAR - top - foot - 36) / 3).min(132);
    for (i, (key, body, g)) in [
        ("Recorder", "Click Record screen to start.", 0xe7f4),
        (
            "Game Capture",
            "Open the game first. Select its window or try Window capture.",
            0xe7fc,
        ),
        (
            "Audio mixer",
            "Check the system sound switch. Enable the microphone if needed.",
            0xe767,
        ),
        (
            "Clips",
            "The folder icon opens your clips. Preview can pause to save power.",
            0xe838,
        ),
        (
            "Live controls",
            "Enter the RTMPS URL and key separately. Live and record work together.",
            0xe704,
        ),
        (
            "Pause",
            "Pause affects only the file. Shortcuts work in the active app.",
            0xe769,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let r = R(
            x + (i as i32 % 2) * (tile + 12),
            top + (i as i32 / 2) * (height + 12),
            tile,
            height,
        );
        d.card(r);
        d.icon(R(r.0 + 20, r.1 + 18, 24, 28), g, 20, p.accent);
        d.text(
            R(r.0 + 56, r.1 + 18, tile - 80, 28),
            t(key),
            16,
            true,
            p.ink,
        );
        let body = if key == "Pause" && c.shared {
            "No pause during shared output"
        } else {
            body
        };
        d.para(
            R(r.0 + 56, r.1 + 50, tile - 80, height - 58),
            t(body),
            14,
            p.dim,
        );
    }
    let r = R(x, top + 3 * (height + 12), width, foot);
    d.card(r);
    let cell = (width - 24) / 5;
    for (i, (key, keys)) in [
        ("Record", &["Ctrl", "R"][..]),
        ("Pause", &["Ctrl", "P"]),
        ("Scenes", &["F1", "F8"]),
        ("Focus", &["F11"]),
        ("Cancel", &["Esc"]),
    ]
    .into_iter()
    .enumerate()
    {
        let cx = r.0 + 20 + i as i32 * cell;
        d.text(R(cx, r.1 + 10, cell - 12, 26), t(key), 13, false, p.dim);
        let mut kx = cx;
        // Shortcuts keep their left-to-right order on mirrored pages.
        for j in 0..keys.len() {
            let k = keys[if d.rtl { keys.len() - 1 - j } else { j }];
            keycap(d, kx, r.1 + 42, k);
            kx += keycap_width(d, k) + 6;
            if key == "Scenes" && j == 0 {
                d.mid(R(kx - 2, r.1 + 42, 10, 25), "–", 13, false, p.dim);
                kx += 14;
            }
        }
    }
}
fn keycap_width(d: &mut Canvas, s: &str) -> i32 {
    d.measure(s, 12, true) + 18
}
fn keycap(d: &mut Canvas, x: i32, y: i32, s: &str) {
    let p = d.p;
    let r = R(x, y, keycap_width(d, s), 26);
    d.fill(r, p.line, 7);
    d.fill(R(r.0 + 1, r.1 + 1, r.2 - 2, 23), p.raised, 6);
    d.mid(R(r.0, r.1, r.2, 25), s, 12, true, p.ink);
}

// -------------------------------------------------------------- Recorder
#[derive(Debug)]
struct Rail {
    card: R,
    row: i32,
    audio: i32,
    quality: i32,
    presets: bool,
    storage: Option<i32>,
}
/// Optional blocks appear only when the five main rows keep their height.
fn rail(w: i32, h: i32) -> Rail {
    let rw = (w * 28 / 100).clamp(312, 372);
    let card = R(w - GAP - rw, TOP, rw, h - BAR - TOP);
    let mut spare = card.3 - (48 + 8 + 48 + 8 + 72) - 5 * 56;
    let presets = spare >= 48;
    if presets {
        spare -= 48
    }
    let storage = spare >= 76;
    if storage {
        spare -= 76
    }
    let row = 56 + (spare / 5).clamp(0, 14);
    let end = card.1 + card.3;
    let below = if storage { 76 } else { 0 };
    Rail {
        card,
        row,
        audio: card.1 + 48 + 3 * row + 8,
        quality: end - below - 72 - if presets { 48 } else { 0 },
        presets,
        storage: storage.then_some(end - 76),
    }
}
fn quick_meter(k: &Rail, i: usize) -> R {
    let y = k.audio + 48 + i as i32 * k.row + k.row / 2 + 9;
    R(k.card.0 + 60, y, k.card.2 - 60 - 82, 6)
}
fn quick(d: &mut Canvas, c: &Config, e: &Engine) {
    let (w, h, p) = (d.w, d.h, d.p);
    let t = |k: &str| c.l(k);
    let s = c.current();
    let idle = s.kind.built_in();
    let ready = !idle && e.ready();
    let preview = ready && c.remaining == 0 && c.show_preview(e.busy());
    let k = rail(w, h);
    let width = if c.focus_mode {
        w - 2 * GAP
    } else {
        k.card.0 - 2 * GAP
    };
    let x = GAP;
    let title = if idle {
        t("Screen recorder")
    } else if s.title.is_empty() {
        t("Entire screen")
    } else {
        &s.title
    };
    let mut end = x + width - 40;
    d.tool(
        R(end, TOP, 40, 40),
        FocusMode,
        if c.focus_mode { 0xe73f } else { 0xe740 },
    );
    if ready {
        end -= 44;
        d.tool(
            R(end, TOP, 40, 40),
            Preview,
            if preview { 0xe7b3 } else { 0xed1a },
        );
    }
    if idle {
        let label = t("Advanced");
        let bw = d.measure(label, 14, true) + 58;
        end -= bw + 4;
        let r = R(end, TOP, bw, 40);
        let hot = d.button(r, Section(1), p.bg, p.raised, 10);
        let ink = if hot { p.ink } else { p.dim };
        d.tag(r, 0xe9e9, label, 14, ink, ink);
    }
    let keep = d.clipped.take();
    d.text(R(x + 4, TOP, end - x - 16, 40), title, 22, true, p.ink);
    d.clipped = keep;
    let stage = R(x, TOP + 48, width, h - BAR - TOP - 48);
    if idle {
        // One picture carries the colour of this page. It is scaled once and kept.
        d.picture(stage, c.theme != 1, 16);
        let foot = stage.3.min(230);
        d.scrim(
            R(stage.0, stage.1 + stage.3 - foot, stage.2, foot),
            0.,
            0.9,
            16,
        );
        d.edge(stage, 0xa0defe, 0.22, 16, 1.);
        let txt = t("Preview off");
        let chip = R(x + 22, stage.1 + 22, d.measure(txt, 13, true) + 56, 34);
        d.wash(chip, 0x051424, 0.78, 17);
        d.edge(chip, 0xbbe3ff, 0.27, 17, 1.);
        d.tag(chip, 0xed1a, txt, 13, 0x92dfff, ON_ART);
        let label = t("Preview screen");
        let bw = d.measure(label, 14, true) + 62;
        let b = R(stage.0 + stage.2 - 40 - bw, stage.1 + stage.3 - 84, bw, 44);
        d.hit(b, Source(0));
        d.wash(b, 0x174164, 0.78, 11);
        d.wash(b, 0xbfe9ff, 0.1 + 0.18 * d.heat(Source(0)).min(1.), 11);
        d.edge(b, 0xffffff, 0.24, 11, 1.);
        d.tag(b, 0xe7b3, label, 14, 0x88ddff, ON_ART);
        let tw = b.0 - stage.0 - 60;
        d.text(
            R(stage.0 + 40, b.1 - 8, tw, 34),
            headline(t("Click Record screen to start.")),
            if tw < 430 { 18 } else { 22 },
            true,
            ON_ART,
        );
        d.text(
            R(stage.0 + 40, b.1 + 26, tw, 24),
            &format!(
                "{}p  ·  {} fps  ·  {}",
                c.height,
                c.fps,
                ["MKV", "MP4"][c.format]
            ),
            14,
            false,
            ON_ART_DIM,
        );
    } else if preview {
        let line = if e.busy() { p.red } else { p.line };
        let rw = (width - 8).min((stage.3 - 8) * 16 / 9);
        let rh = rw * 9 / 16;
        let r = R(
            stage.0 + (width - rw) / 2,
            stage.1 + (stage.3 - rh) / 2,
            rw,
            rh,
        );
        d.stroke(r.inset(-4), 0x0b0c0d, line, 8);
        d.view = d.px(r);
    } else {
        d.card(stage);
        if e.busy() {
            d.edge(stage, p.red, 0.8, 16, 1.);
        }
        if c.remaining > 0 {
            let cy = stage.1 + stage.3 / 2;
            d.mid(
                R(stage.0, cy - 96, width, 120),
                &c.remaining.to_string(),
                96,
                true,
                p.ink,
            );
            d.mid(
                R(stage.0, cy + 34, width, 32),
                t("Start countdown"),
                16,
                false,
                p.dim,
            );
        } else if ready {
            let (g, tone, info) = if e.output.is_some() {
                (0xe7c8, p.red, "Recording in progress")
            } else if let Some(live) = &e.stream {
                (0xe704, p.accent, live.state())
            } else {
                (0xed1a, p.dim, "Preview paused")
            };
            let act = Some((Preview, t("Click to show")));
            notice(d, stage, g, tone, t(info), "", act);
        } else if c.failed {
            let act = (!e.busy()).then_some((Reconnect, t("Retry")));
            let body = t("Retry or change the capture method.");
            notice(d, stage, 0xe7ba, p.warm, t("No video signal"), body, act);
        } else {
            let msg = t("Connecting to source…");
            notice(d, stage, input_icon(&s.kind), p.accent, msg, "", None);
        }
    }
    if !c.focus_mode {
        setup(d, c, e, &k, idle);
    }
}
fn setup(d: &mut Canvas, c: &Config, e: &Engine, k: &Rail, idle: bool) {
    let p = d.p;
    let t = |k: &str| c.l(k);
    let s = c.current();
    d.card(k.card);
    let R(x, y, w, _) = k.card;
    let kind = match s.kind {
        Input::Window => 1,
        Input::Game => 2,
        _ => 0,
    };
    d.text(
        R(x + 20, y + 6, w - 80, 42),
        t("Capture setup"),
        16,
        true,
        p.ink,
    );
    d.tool(R(x + w - 48, y + 9, 36, 36), Section(2), 0xe9e9);
    for (i, (key, g)) in [("Screen", 0xe7f4), ("Window", 0xe737), ("Game", 0xe7fc)]
        .into_iter()
        .enumerate()
    {
        let r = R(x + 8, y + 48 + k.row * i as i32, w - 16, k.row - 4);
        let on = i == kind;
        let cy = r.1 + r.3 / 2;
        let base = if on { p.tint } else { p.card };
        let hot = if e.busy() {
            d.fill(r, base, 11);
            false
        } else {
            let to = if on {
                blend(p.tint, p.accent, 0.12)
            } else {
                p.raised
            };
            d.button(r, Source(i), base, to, 11)
        };
        let ink = if on {
            p.accent
        } else if hot {
            p.ink
        } else {
            p.dim
        };
        if on {
            d.edge(r, p.accent, 0.36, 11, 1.);
        }
        d.fill(
            R(r.0 + 9, cy - 17, 34, 34),
            if on { p.accent } else { p.raised },
            10,
        );
        d.icon(
            R(r.0 + 12, r.1, 28, r.3),
            g,
            18,
            if on { p.bg } else { ink },
        );
        d.text(R(r.0 + 52, cy - 22, w - 124, 24), t(key), 15, true, p.ink);
        let keep = d.clipped.take();
        d.text(
            R(r.0 + 52, cy, w - 124, 22),
            if on && !idle && !s.title.is_empty() {
                &s.title
            } else {
                t(["Entire screen", "Choose window", "Choose game"][i])
            },
            13,
            false,
            p.dim,
        );
        d.clipped = keep;
        if !e.busy() {
            d.chevron(R(r.0 + r.2 - 36, cy - 14, 24, 28), on, p.dim);
        }
    }
    let y = k.audio;
    d.rule(x + 20, y - 2, w - 40);
    d.text(
        R(x + 20, y + 4, w - 80, 42),
        t("Audio inputs"),
        16,
        true,
        p.ink,
    );
    d.tool(R(x + w - 48, y + 7, 36, 36), Section(3), 0xe712);
    for i in 0..2 {
        let r = R(x + 8, y + 48 + k.row * i as i32, w - 16, k.row - 4);
        let cy = r.1 + r.3 / 2;
        let on = !c.muted[i];
        let hot = d.hit(r, Audio(i));
        if hot {
            d.wash(r, p.raised, d.progress * 0.5, 11);
        }
        d.icon(
            R(r.0 + 12, r.1, 28, r.3),
            [0xe767, 0xe720][i],
            19,
            if on { p.accent } else { p.dim },
        );
        d.text(
            R(r.0 + 52, cy - if on { 22 } else { 14 }, w - 146, 28),
            t(["System audio", "Microphone"][i]),
            15,
            true,
            if on { p.ink } else { p.dim },
        );
        if on {
            let m = Meter {
                r: quick_meter(k, i),
                channel: i,
                bg: blend(p.card, p.raised, if hot { d.progress * 0.5 } else { 0. }),
                on,
            };
            d.level(m, LEVEL[i].load(Ordering::Relaxed));
            d.meters.push(m);
        }
        d.switch(Audio(i), R(r.0 + r.2 - 56, cy - 12, 44, 24), on);
    }
    let y = k.quality;
    d.rule(x + 20, y, w - 40);
    let r = R(x + 8, y + 7, w - 16, 58);
    d.button(r, Profile, p.card, p.raised, 11);
    d.icon(R(r.0 + 12, r.1, 28, 58), 0xe9d9, 19, p.dim);
    d.text(
        R(r.0 + 52, r.1 + 7, w - 124, 24),
        profile(c),
        15,
        true,
        p.ink,
    );
    d.text(
        R(r.0 + 52, r.1 + 29, w - 124, 22),
        &format!(
            "{}p  ·  {} fps  ·  {}",
            c.height,
            c.fps,
            ["MKV", "MP4"][c.format]
        ),
        13,
        false,
        p.dim,
    );
    d.chevron(R(r.0 + r.2 - 36, r.1, 24, 58), true, p.dim);
    if k.presets {
        let track = R(x + 16, y + 70, w - 32, 38);
        d.fill(track, p.bg, 10);
        let cell = (track.2 - 6) / 3;
        for (i, preset_name) in PRESET_NAMES.iter().enumerate() {
            let r = R(track.0 + 3 + cell * i as i32, track.1 + 3, cell, 32);
            let on = c.preset() == Some(i);
            let hot = d.hit(r, Preset(i));
            if on {
                d.fill(r, p.raised, 7);
            }
            d.mid(
                r,
                t(preset_name),
                13,
                true,
                if on || hot { p.ink } else { p.dim },
            );
        }
    }
    let Some(y) = k.storage else { return };
    d.rule(x + 20, y, w - 40);
    let r = R(x + 8, y + 6, w - 16, 62);
    if e.busy() {
        d.fill(r, p.card, 11)
    } else {
        d.button(r, Directory, p.card, p.raised, 11);
    }
    d.icon(R(r.0 + 12, r.1, 28, 62), 0xe838, 19, p.dim);
    let Some((free, total)) = c.space else {
        d.text(
            R(r.0 + 52, r.1 + 7, w - 80, 24),
            t("Save folder"),
            15,
            true,
            p.ink,
        );
        path_text(
            d,
            R(r.0 + 52, r.1 + 30, w - 80, 22),
            &c.folder.to_string_lossy(),
        );
        return;
    };
    let (gb, left) = space_label(c, free);
    let inner = r.2 - 52 - 14;
    d.text(
        R(r.0 + 52, r.1 + 8, inner - 90, 24),
        t("Space left"),
        14,
        true,
        p.ink,
    );
    d.end(R(r.0 + 52, r.1 + 8, inner, 24), &gb, 13, false, p.ink);
    capacity(d, c, R(r.0 + 52, r.1 + 36, inner, 4), free, total);
    d.text(R(r.0 + 52, r.1 + 41, inner, 20), &left, 12, false, p.dim);
}

fn strip(width: i32, n: usize, active: usize) -> (usize, usize, i32) {
    let count = n.min(((width - 56) / 148).clamp(1, 6) as usize).max(1);
    let first = (active + 1).saturating_sub(count);
    let tile = ((width - 56) / count as i32 - 12).min(325);
    (first, count, tile)
}
pub fn hint_key(act: Option<Act>) -> Option<&'static str> {
    match act {
        Some(Folder) => Some("Clips"),
        Some(Device(_)) => Some("Device"),
        Some(Filters(_)) => Some("Filters"),
        Some(Add) => Some("Add scene"),
        Some(More) => Some("Scenes"),
        Some(Preview) => Some("Preview"),
        Some(FocusMode) => Some("Focus"),
        Some(Theme) => Some("Theme"),
        Some(Lang) => Some("Language"),
        Some(Profile) => Some("Quality"),
        _ => None,
    }
}

#[test]
fn studio_panels_never_overlap() {
    for (w, h) in [(1024, 697), (1304, 780), (1304, 881), (2560, 1440)] {
        for focus in [false, true] {
            let k = desk(w, h, focus);
            let page = R(0, TOP, w, h - BAR - TOP);
            let panels = if focus {
                vec![k.title, k.stage]
            } else {
                vec![k.sources, k.mixer, k.title, k.stage, k.strip]
            };
            for (i, a) in panels.iter().enumerate() {
                assert!(contained(*a, page), "{w}x{h} {a:?}");
                assert!(a.2 > 200 && a.3 >= 40, "{w}x{h} {a:?}");
                assert!(panels[i + 1..].iter().all(|b| !a.meets(*b)));
            }
            for i in 0..2 {
                let (row, level) = channel(k.mixer, i);
                assert!(contained(row, k.mixer) && contained(level, row));
            }
        }
    }
}
#[test]
fn recorder_blocks_stay_in_order_and_inside_the_card() {
    for (w, h) in [(1024, 697), (1304, 780), (1304, 881), (1920, 1080)] {
        let k = rail(w, h);
        assert!(contained(k.card, R(0, TOP, w, h - BAR - TOP)));
        assert!(k.row >= 56);
        assert!(k.audio + 48 + 2 * k.row <= k.quality, "{w}x{h} {k:?}");
        let end = k.card.1 + k.card.3;
        assert!(k.storage.unwrap_or(end) >= k.quality + 72);
        for i in 0..2 {
            assert!(contained(quick_meter(&k, i), k.card));
        }
    }
}
#[test]
fn moving_selection_repaints_only_its_own_panel() {
    for (w, h) in [(1024, 697), (1304, 881), (2560, 1440)] {
        let tabs = glide_area(Home, w, h).unwrap();
        assert!((0..5).all(|i| contained(tab_rect(w, i), tabs)));
        assert!(!tabs.meets(bar(w, h)));
        assert!(!glide_area(Section(1), w, h).unwrap().meets(bar(w, h)));
        assert_eq!(glide_area(Audio(0), w, h), None);
    }
}
#[test]
fn scene_strip_keeps_active_and_add_visible() {
    for width in [600, 880, 1240, 2100] {
        for active in 0..12 {
            let (start, count, tile) = strip(width, 12, active);
            assert!((start..start + count).contains(&active));
            assert!(start + count <= 12 && tile >= 125);
            assert!(count as i32 * (tile + 12) + 56 <= width);
        }
    }
}
#[test]
fn footer_hint_changes_only_for_actions_with_a_tip() {
    assert_eq!(hint_key(Some(FocusMode)), Some("Focus"));
    assert_eq!(hint_key(Some(Volume(1))), None);
    assert_eq!(hint_key(None), None);
}
#[test]
fn output_clock_and_storage_estimate_match_settings() {
    assert_eq!(clock(3661), "01:01:01");
    assert_eq!(hourly_gb(&Config::default()), "3.7");
    assert_eq!(
        headline("Click Record screen to start."),
        "Click Record screen to start"
    );
}

#[test]
fn stream_and_record_never_switch_places() {
    for w in [1024, 1304, 1920] {
        let (live, record) = transport_actions(w);
        assert!(live.0 + live.2 < record.0);
        assert_eq!(record.0 + record.2, w - 26);
    }
}
