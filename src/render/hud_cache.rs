//! GAIA-TV OS — Caches Disque HUD, Toasts & Dev Console (`src/render/hud_cache.rs`, Lot 10.1)

use crate::renderer::{LiveHomePipeline, StackBuf, ZeroAllocUiBatcher};

const DEFAULT_CAL_EVENTS: [(&str, &str, &str, &str); 4] = [
    ("Dim 22 Nov", "20:00", "Nettoyage offre emploi", "Automatisme Gmail"),
    ("Mar 24 Nov", "15:00", "Rencontre avec Chloé", "12227 Rue de L'Hôpital"),
    ("Mer 09 Déc", "08:45", "Aide alimentaire", "Québec Centre"),
    ("Lun 14 Déc", "14:40", "Rendez-vous Médical", "Clinique Médicale Québec"),
];

pub(crate) fn parse_fr_day_month(s: &str) -> Option<(u32, u32)> {
    let mut day = None;
    let mut month = None;
    for tok in s.split_whitespace() {
        if day.is_none() {
            if let Ok(d) = tok.parse::<u32>() {
                if (1..=31).contains(&d) {
                    day = Some(d);
                    continue;
                }
            }
        }
        let tl = tok.to_ascii_lowercase();
        let m = if tl.starts_with("jan") { Some(1) }
            else if tl.starts_with("fév") || tl.starts_with("fev") { Some(2) }
            else if tl.starts_with("mar") { Some(3) }
            else if tl.starts_with("avr") { Some(4) }
            else if tl.starts_with("mai") { Some(5) }
            else if tl.starts_with("jun") || (tl.starts_with("jui") && tl.contains('n')) { Some(6) }
            else if tl.starts_with("jul") || tl.starts_with("juil") { Some(7) }
            else if tl.starts_with("aoû") || tl.starts_with("aou") { Some(8) }
            else if tl.starts_with("sep") { Some(9) }
            else if tl.starts_with("oct") { Some(10) }
            else if tl.starts_with("nov") { Some(11) }
            else if tl.starts_with("déc") || tl.starts_with("dec") { Some(12) }
            else { None };
        if m.is_some() { month = m; }
    }
    Some((month?, day?))
}

fn is_upcoming_cal_event(date_str: &str, cal_month: u32, cal_today: u32) -> bool {
    if let Some((em, ed)) = parse_fr_day_month(date_str) {
        if cal_month == 12 && em == 1 { return true; }
        em > cal_month || (em == cal_month && ed >= cal_today)
    } else {
        true
    }
}

pub(crate) fn collect_upcoming_cal_events(
    live_cal: &crate::live_calendar::LiveCalendarSnapshot,
    cal_month: u32,
    cal_today: u32,
) -> Vec<(&str, &str, &str, &str)> {
    let mut upcoming = Vec::with_capacity(6);
    if live_cal.count > 0 {
        for ev in live_cal.events.iter().take(live_cal.count.min(live_cal.events.len())) {
            if ev.title.as_str().is_empty() { continue; }
            let d = ev.date.as_str();
            if is_upcoming_cal_event(d, cal_month, cal_today) {
                upcoming.push((d, ev.time.as_str(), ev.title.as_str(), ev.loc.as_str()));
            }
        }
    } else {
        for &(d, tm, tit, loc) in &DEFAULT_CAL_EVENTS {
            if is_upcoming_cal_event(d, cal_month, cal_today) {
                upcoming.push((d, tm, tit, loc));
            }
        }
    }
    upcoming
}

pub(crate) fn count_upcoming_cal_events(
    live_cal: &crate::live_calendar::LiveCalendarSnapshot,
    cal_month: u32,
    cal_today: u32,
) -> usize {
    collect_upcoming_cal_events(live_cal, cal_month, cal_today).len()
}

pub static ASTRO_NIGHT_RED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// 0 = Off, 1 = Mire HDR 10-step + RGBW, 2 = Grille 4K / Netteté
pub static CALIB_PATTERN_MODE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub(crate) fn read_hdmi_cec_label(port_id: &str, t: f32) -> Option<String> {
    static CACHE: std::sync::Mutex<(f32, Vec<(String, String)>)> = std::sync::Mutex::new((-99.0, Vec::new()));
    let Ok(mut g) = CACHE.try_lock() else { return None; };
    if (t - g.0).abs() >= 5.0 {
        g.0 = t;
        g.1.clear();
        if let Ok(raw) = std::fs::read_to_string(crate::paths::HDMI_INPUTS_PATH) {
            for line in raw.lines() {
                if let Some((k, v)) = line.split_once('|') {
                    let kt = k.trim().to_ascii_uppercase();
                    let vt = v.trim().to_string();
                    if !kt.is_empty() && !vt.is_empty() {
                        g.1.push((kt, vt));
                    }
                }
            }
        }
    }
    let up = port_id.to_ascii_uppercase();
    g.1.iter().find(|(k, _)| *k == up).map(|(_, v)| v.clone())
}

pub(crate) fn read_watch_next_cached(t: f32) -> Option<String> {
    static CACHE: std::sync::Mutex<(f32, Option<String>)> = std::sync::Mutex::new((-99.0, None));
    let Ok(mut g) = CACHE.try_lock() else { return None; };
    if (t - g.0).abs() >= 4.0 {
        g.0 = t;
        g.1 = std::fs::read_to_string(crate::paths::WATCH_NEXT_PATH)
            .ok()
            .and_then(|raw| raw.lines().next().and_then(|l| l.split('|').next()).map(|s| s.trim().to_string()))
            .filter(|s| !s.is_empty());
    }
    g.1.clone()
}

static NOW_PLAYING_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn read_net_online_cached(t: f32) -> bool {
    static NET_CACHE: std::sync::Mutex<(f32, bool)> = std::sync::Mutex::new((-99.0, false));
    if let Ok(mut g) = NET_CACHE.lock() {
        if (t - g.0).abs() < 5.0 && g.0 >= 0.0 {
            return g.1;
        }
        let online = std::fs::read_to_string("/proc/net/route")
            .map(|s| s.lines().skip(1).any(|l| l.split_whitespace().nth(1) == Some("00000000")))
            .unwrap_or(!crate::vpn_tunnel::get_status().exit_ip.is_empty());
        *g = (t, online);
        return online;
    }
    false
}

pub(crate) fn read_ha_indoor_temp_cached(t: f32) -> Option<f32> {
    static HA_CACHE: std::sync::Mutex<(f32, Option<f32>)> = std::sync::Mutex::new((-99.0, None));
    if let Ok(mut g) = HA_CACHE.lock() {
        if (t - g.0).abs() < 5.0 && g.0 >= 0.0 {
            return g.1;
        }
        let val = std::fs::read_to_string(crate::paths::HA_TEMP_PATH)
            .ok()
            .and_then(|s| s.trim().parse::<f32>().ok());
        *g = (t, val);
        return val;
    }
    None
}

pub(crate) fn read_hud_telemetry_cached(t: f32) -> (f32, u64) {
    static TELEM_CACHE: std::sync::Mutex<(f32, f32, u64)> = std::sync::Mutex::new((-99.0, 42.0, 512));
    let Ok(mut g) = TELEM_CACHE.try_lock() else { return (42.0, 512); };
    if (t - g.0).abs() >= 5.0 {
        g.0 = t;
        let (temp, ram) = crate::powervr_cache::read_tv_vitals();
        g.1 = temp;
        g.2 = ram as u64;
    }
    (g.1, g.2)
}

pub fn has_now_playing() -> bool {
    NOW_PLAYING_ACTIVE.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn read_quebec_rss_headline(t: f32) -> Option<String> {
    static CACHE: std::sync::Mutex<(f32, Vec<String>)> = std::sync::Mutex::new((-99.0, Vec::new()));
    let Ok(mut g) = CACHE.try_lock() else { return None; };
    if (t - g.0).abs() >= 10.0 {
        g.0 = t;
        g.1.clear();
        if let Ok(raw) = std::fs::read_to_string(crate::paths::NEWS_LIVE_V2_PATH) {
            for line in raw.lines().take(18) {
                let mut parts = line.split('|');
                let region = parts.next().unwrap_or("").trim();
                let title = parts.next().unwrap_or("").trim();
                if !title.is_empty() {
                    g.1.push(if region.is_empty() { title.to_string() } else { format!("{} · {}", region, title) });
                }
            }
        }
    }
    if g.1.is_empty() { return None; }
    let idx = ((t / 12.0).floor() as usize) % g.1.len();
    Some(g.1[idx].clone())
}

pub(crate) fn read_postit_cached(t: f32) -> Option<String> {
    static CACHE: std::sync::Mutex<(f32, Option<String>)> = std::sync::Mutex::new((-99.0, None));
    let Ok(mut g) = CACHE.try_lock() else { return None; };
    if (t - g.0).abs() >= 3.0 {
        g.0 = t;
        g.1 = std::fs::read_to_string(crate::paths::POSTIT_PATH)
            .ok()
            .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
            .filter(|s| !s.is_empty());
    }
    g.1.clone()
}

pub(crate) fn read_now_playing_cached(t: f32) -> Option<String> {
    if let Some(raop_np) = gaia_companion::raop::now_playing_text() {
        NOW_PLAYING_ACTIVE.store(true, std::sync::atomic::Ordering::Relaxed);
        return Some(raop_np);
    }
    static CACHE: std::sync::Mutex<(f32, Option<String>)> = std::sync::Mutex::new((-99.0, None));
    let Ok(mut g) = CACHE.try_lock() else { return None; };
    if (t - g.0).abs() >= 3.0 {
        g.0 = t;
        g.1 = std::fs::read_to_string(crate::paths::NOW_PLAYING_PATH)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        NOW_PLAYING_ACTIVE.store(g.1.is_some(), std::sync::atomic::Ordering::Relaxed);
    }
    g.1.clone()
}

#[derive(Clone)]
pub(crate) struct StoreStatusView {
    pub(crate) id: String,
    pub(crate) state: String,
    pub(crate) pct: String,
    pub(crate) msg: String,
}

pub(crate) fn read_store_status_parsed(t: f32) -> Option<StoreStatusView> {
    static LAST_POLL_T: std::sync::Mutex<(f32, Option<StoreStatusView>)> = std::sync::Mutex::new((-99.0, None));
    let Ok(mut guard) = LAST_POLL_T.try_lock() else { return None; };
    if (t - guard.0).abs() >= 0.45 {
        guard.0 = t;
        guard.1 = std::fs::read_to_string(crate::paths::STORE_STATUS_PATH)
            .ok()
            .and_then(|raw| {
                let extract = |k: &str| -> Option<String> {
                    let pat = format!("\"{}\":", k);
                    let pos = raw.find(&pat)? + pat.len();
                    let rest = raw[pos..].trim_start();
                    if let Some(s) = rest.strip_prefix('"') {
                        let end = s.find('"')?;
                        Some(s[..end].to_string())
                    } else {
                        let end = rest.find([',', '}']).unwrap_or(rest.len());
                        Some(rest[..end].trim().to_string())
                    }
                };
                let state = extract("state")?;
                if state == "idle" { return None; }
                Some(StoreStatusView {
                    id: extract("id").unwrap_or_default(),
                    state,
                    pct: extract("pct").unwrap_or_else(|| "0".to_string()),
                    msg: extract("msg").unwrap_or_default(),
                })
            });
    }
    guard.1.clone()
}

pub(crate) fn format_store_banner(st: &StoreStatusView) -> String {
    if st.state == "downloading" {
        format!("TÉLÉCHARGEMENT {} · {}% ({})", st.id.to_uppercase(), st.pct, st.msg)
    } else if st.state == "error" {
        format!("ERREUR {} · {}", st.id.to_uppercase(), st.msg)
    } else {
        format!("{} · {}", st.id.to_uppercase(), st.msg)
    }
}


pub(crate) unsafe fn render_floating_toast(
    gl: &glow::Context,
    pipe: &LiveHomePipeline,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    vp_w: f32,
    vp_h: f32,
    sx: f32,
    sy: f32,
    t: f32,
) {
    use glow::HasContext;
    let Some((msg, kind, alpha)) = crate::notif_toast::current_toast() else { return; };
    let tw = fonts.measure_text(&msg, 18.0 * sy);
    let pw = (tw + 52.0 * sx).clamp(240.0 * sx, 680.0 * sx);
    let ph = 44.0 * sy;
    let px = (vp_w - pw) * 0.5;
    let py = (96.0 - (1.0 - alpha) * 20.0) * sy;
    let accent = match kind {
        crate::notif_toast::NotifKind::Success => [0.30, 0.92, 0.62],
        crate::notif_toast::NotifKind::Warning => [0.98, 0.68, 0.25],
        crate::notif_toast::NotifKind::Info => [0.35, 0.84, 1.0],
    };

    gl.enable(glow::BLEND);
    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
    gl.use_program(Some(pipe.glass_prog));
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
    pipe.glass_u.upload_weather(gl, t, 0.0, 0.0);
    pipe.glass_u.upload(gl, t, alpha, accent, pw, ph, 22.0 * sy, vp_w, vp_h);
    batcher.begin();
    batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [0.05, 0.08, 0.14, 0.82 * alpha]);
    batcher.flush_with_current_program(gl);

    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
    fonts.queue_text(&msg, px + 26.0 * sx, py + 11.0 * sy, 18.0 * sy, vp_w, vp_h, [0.98, 0.99, 1.0, alpha]);
    fonts.flush(gl);
}

pub(crate) unsafe fn render_dev_console_overlay(
    gl: &glow::Context,
    pipe: &LiveHomePipeline,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    shell: &crate::app_shell::AppShellState,
    vp_w: f32,
    vp_h: f32,
    sx: f32,
    sy: f32,
    t: f32,
) {
    use core::fmt::Write;
    use glow::HasContext;
    if !gaia_core::dev_console::is_open() {
        return;
    }
    let pw = 760.0 * sx;
    let ph = 290.0 * sy;
    let px = 48.0 * sx;
    let py = vp_h - ph - 44.0 * sy;
    let accent = [0.22, 0.92, 0.56];

    gl.enable(glow::BLEND);
    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
    gl.use_program(Some(pipe.glass_prog));
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(pipe.bento.blur_tex[0]));
    pipe.glass_u.upload_weather(gl, t, 0.0, 0.0);
    pipe.glass_u.upload(gl, t, 0.94, accent, pw, ph, 16.0 * sy, vp_w, vp_h);
    batcher.begin();
    batcher.push_px_quad(px, py, pw, ph, vp_w, vp_h, [0.02, 0.05, 0.04, 0.90]);
    batcher.flush_with_current_program(gl);

    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
    fonts.begin();
    fonts.queue_text("GAIA DEV CONSOLE · KONAMI", px + 22.0 * sx, py + 16.0 * sy, 18.0 * sy, vp_w, vp_h, [0.22, 0.96, 0.60, 0.98]);

    let mut vit = StackBuf::<96>::new();
    let eco = gaia_core::stutter_guard::ECO_VRAM_AUTO.load(std::sync::atomic::Ordering::Relaxed);
    let heals = gaia_core::stutter_guard::STUTTER_HEAL_COUNT.load(std::sync::atomic::Ordering::Relaxed);
    let _ = write!(
        vit,
        "FPS: {:.1} | p99: {:.1} ms | EcoVRAM: {} | Heals: {}",
        shell.profiler.avg_fps(),
        shell.profiler.p99_ms,
        if eco { "ON" } else { "OFF" },
        heals
    );
    fonts.queue_text(vit.as_str(), px + 22.0 * sx, py + 46.0 * sy, 14.5 * sy, vp_w, vp_h, [0.84, 0.95, 0.90, 0.94]);

    if let Ok(guard) = crate::ring_log::RING_LOG.try_lock() {
        let mut buf = [gaia_core::ring_log::RingLogEntry::empty(); gaia_core::ring_log::RING_LOG_CAP];
        let count = guard.snapshot_ordered(&mut buf);
        let start = count.saturating_sub(6);
        for (row, entry) in buf[start..count].iter().rev().enumerate() {
            let mut lbuf = StackBuf::<96>::new();
            let _ = write!(lbuf, "[{}] {}: {}", entry.level.as_str(), entry.code, entry.message_str());
            let ly = py + (78.0 + (row as f32) * 30.0) * sy;
            fonts.queue_text(lbuf.as_str(), px + 22.0 * sx, ly, 13.5 * sy, vp_w, vp_h, [0.70, 0.88, 0.78, 0.88]);
        }
    }
    fonts.flush(gl);
}

