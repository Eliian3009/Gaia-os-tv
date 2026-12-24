//! Handlers typés : Média, AirPlay, RAOP, Audio, File de lecture & DLNA (`src/http/handlers/media.rs`).

use crate::http::request::Request;
use crate::http::response::Response;
use std::sync::atomic::Ordering;

pub fn handle_cast_history() -> Response {
    Response::json_public_ro(gaia_companion::airplay::cast_history_json())
}

pub fn handle_cast(req: &Request) -> Response {
    let dec = req.query_param_decoded("url").unwrap_or_default();
    let ok = crate::http_server::is_safe_cast_url(&dec);
    if ok {
        gaia_companion::airplay::record_cast_history("cast_url", &dec);
        if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
            q.push_back(format!("CAST:{}", dec));
        }
        crate::notif_toast::push("[TV] Cast URL recu", crate::notif_toast::NotifKind::Info);
    }
    Response::json_ok(format!(
        "{{\"ok\":{},\"url\":\"{}\"}}",
        ok,
        if ok { dec.replace('"', "") } else { String::new() }
    ))
}

pub fn handle_queue_list() -> Response {
    Response::json_public_ro(gaia_companion::airplay::queue_json())
}

pub fn handle_queue_add(req: &Request) -> Response {
    let dec_u = req.query_param_decoded("url").unwrap_or_default();
    let dec_src = req
        .query_param_decoded("source")
        .unwrap_or_else(|| "cast".to_string());
    if crate::http_server::is_safe_cast_url(&dec_u) {
        let len = gaia_companion::airplay::enqueue_media(&dec_src, &dec_u);
        Response::json_ok(format!("{{\"ok\":true,\"len\":{}}}", len))
    } else {
        Response::json_ok("{\"ok\":false,\"error\":\"invalid_url\"}")
    }
}

pub fn handle_queue_next() -> Response {
    if let Some(item) = gaia_companion::airplay::pop_next_media() {
        gaia_companion::airplay::record_cast_history("queue", &item.url);
        if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
            q.push_back(format!("AIRPLAY_VIDEO:{}", item.url));
        }
        crate::notif_toast::push(">> File : lecture suivante", crate::notif_toast::NotifKind::Info);
        Response::json_ok(format!(
            "{{\"ok\":true,\"source\":\"{}\",\"url\":\"{}\"}}",
            item.source.replace('"', "'"),
            item.url.replace('"', "'")
        ))
    } else {
        Response::json_ok("{\"ok\":false,\"empty\":true}")
    }
}

pub fn handle_queue_remove(req: &Request) -> Response {
    let idx = req.query_param("idx").and_then(|v| v.parse::<usize>().ok());
    let removed = idx.map(gaia_companion::airplay::remove_queue_item).unwrap_or(false);
    Response::json_ok(format!("{{\"ok\":{}}}", removed))
}

pub fn handle_queue_clear() -> Response {
    gaia_companion::airplay::clear_queue();
    Response::json_ok("{\"ok\":true}")
}

pub fn handle_airplay_status() -> Response {
    Response::json_public_ro(gaia_companion::airplay::status_json())
}

pub fn handle_airplay_stop() -> Response {
    gaia_companion::airplay::set_stopped();
    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
        q.push_back("AIRPLAY_STOP".to_string());
    }
    Response::json_ok("{\"ok\":true,\"playing\":false}")
}

pub fn handle_raop_status() -> Response {
    Response::json_public_ro(gaia_companion::raop::status_json())
}

pub fn handle_raop_artwork() -> Response {
    if let Some((mime, data)) = gaia_companion::raop::get_artwork() {
        Response::binary("200 OK", mime, data).with_header("Cache-Control", "no-store")
    } else {
        Response::json("404 Not Found", "{\"ok\":false,\"error\":\"no_artwork\"}")
    }
}

pub fn handle_dlna_discover() -> Response {
    let servers = gaia_companion::upnp_dlna::discover_media_servers(600);
    Response::json_public_ro(gaia_companion::upnp_dlna::servers_json(&servers))
}

/// Page web sobre NetStream (`/netstream`, zéro CDN externe).
pub fn handle_netstream_html() -> Response {
    Response::html(gaia_companion::netstream_html::render_netstream_page())
}

/// Retourne les sous-réseaux locaux privés (RFC 1918) détectés immédiatement.
pub fn handle_netstream_subnets() -> Response {
    let subnets = gaia_companion::netstream_auto::detect_accessible_subnets();
    let arr = subnets
        .iter()
        .map(|s| format!("\"{}\"", s.cidr()))
        .collect::<Vec<_>>()
        .join(",");
    Response::json_public_ro(format!("{{\"ok\":true,\"subnets\":[{arr}]}}"))
}

static NETSTREAM_SCAN_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

struct ScanBusyGuard;

impl Drop for ScanBusyGuard {
    fn drop(&mut self) {
        NETSTREAM_SCAN_BUSY.store(false, std::sync::atomic::Ordering::Release);
    }
}

/// Lance un scan borné ONVIF + réseaux privés RFC 1918 + sondage RTSP `OPTIONS`.
/// Protégé par verrou single-flight (`429 Too Many Requests` si un scan tourne déjà).
pub fn handle_netstream_scan(req: &Request) -> Response {
    if NETSTREAM_SCAN_BUSY
        .compare_exchange(
            false,
            true,
            std::sync::atomic::Ordering::AcqRel,
            std::sync::atomic::Ordering::Acquire,
        )
        .is_err()
    {
        return Response::json(
            "429 Too Many Requests",
            "{\"ok\":false,\"error\":\"scan_in_progress\"}",
        );
    }
    let _guard = ScanBusyGuard;
    let timeout_secs = req
        .query_param("timeout")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(2)
        .clamp(1, 3);
    let max_subnets = req
        .query_param("max_subnets")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(3)
        .clamp(1, 4);
    let report = gaia_companion::netstream_auto::auto_discover_streams(timeout_secs, max_subnets);
    Response::json_public_ro(gaia_companion::netstream_auto::report_to_json(&report))
}

/// Sonde une URL RTSP LAN (anti-SSRF RFC 1918, zéro fuite d'identifiants).
pub fn handle_netstream_probe(req: &Request) -> Response {
    let url = req.query_param_decoded("url").unwrap_or_default();
    if !gaia_companion::ha_ws::is_safe_lan_rtsp_url(&url) {
        return Response::json(
            "400 Bad Request",
            "{\"ok\":false,\"error\":\"lan_rtsp_only\"}",
        );
    }
    match gaia_companion::netstream_auto::probe_rtsp_stream(&url, 600) {
        Ok(res) => {
            let safe = res.url.replace('\\', "\\\\").replace('"', "\\\"");
            Response::json_public_ro(format!(
                "{{\"ok\":true,\"url\":\"{safe}\",\"status\":{},\"auth_required\":{},\"latency_ms\":{}}}",
                res.status_code, res.auth_required, res.latency_ms
            ))
        }
        Err(e) => {
            let msg = e.to_string().replace('\\', "\\\\").replace('"', "\\\"");
            Response::json("502 Bad Gateway", format!("{{\"ok\":false,\"error\":\"{msg}\"}}"))
        }
    }
}

pub fn handle_dlna_browse(req: &Request) -> Response {
    let dec_url = req.query_param_decoded("url").unwrap_or_default();
    let obj_id = req.query_param("id").unwrap_or("0");
    let start = req
        .query_param("start")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let max_items = req
        .query_param("max")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(gaia_companion::dlna_browse::DLNA_MAX_PAGINATED_ITEMS);
    let json = match gaia_companion::dlna_browse::browse_lan_http_paginated(&dec_url, obj_id, start, max_items) {
        Ok(items) => gaia_companion::dlna_browse::items_json(&items),
        Err(e) => format!("{{\"items\":[],\"error\":\"{}\"}}", e.replace('"', "'")),
    };
    Response::json_ok(json)
}

pub fn handle_audio_content(req: &Request) -> Response {
    let dec = req.query_param_decoded("hint").unwrap_or_default();
    let prof = gaia_audio::content_dsp::ContentEqProfile::from_hint(&dec);
    match prof {
        gaia_audio::content_dsp::ContentEqProfile::Cinema => {
            crate::convars::apply_convar("gaia_eq", "1");
            crate::convars::apply_convar("gaia_virtual_bass", "1");
        }
        gaia_audio::content_dsp::ContentEqProfile::Speech => {
            crate::convars::apply_convar("gaia_eq", "2");
            crate::convars::apply_convar("gaia_virtual_bass", "0");
        }
        gaia_audio::content_dsp::ContentEqProfile::Retro8Bit => {
            crate::convars::apply_convar("gaia_eq", "3");
            crate::convars::apply_convar("gaia_virtual_bass", "0");
        }
        gaia_audio::content_dsp::ContentEqProfile::Standard => {
            crate::convars::apply_convar("gaia_eq", "0");
        }
    }
    Response::json_ok(format!("{{\"ok\":true,\"profile\":\"{}\"}}", prof.label()))
}

pub fn handle_audio_sweep() -> Response {
    crate::audio::trigger_karplus_dpad(12.0, 2);
    Response::json_ok("{\"ok\":true,\"sweep\":\"karplus_48k\"}")
}

pub fn handle_audio_global_drc(req: &Request) -> Response {
    let on = req.query_param("on") == Some("1");
    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
        q.push_back(if on { "NIGHT_DRC:ON" } else { "NIGHT_DRC:OFF" }.to_string());
    }
    crate::convars::apply_convar("gaia_drc", if on { "1" } else { "0" });
    Response::json_ok(format!("{{\"ok\":true,\"global_drc\":{}}}", on))
}

pub fn handle_audio_status() -> Response {
    let sil = crate::audio::SILENCE_AUTO_PAUSED.load(Ordering::Relaxed);
    let drc = crate::room_acoustics::DRC_NIGHT_ACTIVE.load(Ordering::Relaxed);
    let vb = crate::room_acoustics::VIRTUAL_BASS_ACTIVE.load(Ordering::Relaxed);
    let eq = crate::room_acoustics::get_eq_profile().label();
    let raop_underruns = gaia_audio::raop_pcm::raop_underrun_count();
    let raop_active = gaia_audio::raop_pcm::is_raop_stream_live();
    let raop_buf_ms = gaia_audio::raop_pcm::buffered_ms();
    Response::json_public_ro(format!(
        "{{\"silence_auto_paused\":{},\"drc\":{},\"vbass\":{},\"eq\":\"{}\",\"raop_underruns\":{},\"raop_active\":{},\"raop_buffered_ms\":{}}}",
        sil, drc, vb, eq, raop_underruns, raop_active, raop_buf_ms
    ))
}

pub fn handle_radio_list() -> Response {
    Response::json_public_ro("{\"ok\":true,\"stations\":[{\"idx\":0,\"name\":\"FIP Radio (France)\",\"url\":\"https://icecast.radiofrance.fr/fip-hifi.aac\"},{\"idx\":1,\"name\":\"FIP Jazz\",\"url\":\"https://icecast.radiofrance.fr/fipjazz-hifi.aac\"},{\"idx\":2,\"name\":\"FIP Electro / Lo-Fi\",\"url\":\"https://icecast.radiofrance.fr/fipelectro-hifi.aac\"},{\"idx\":3,\"name\":\"ICI Musique Québec\",\"url\":\"https://rcavliveaudio.akamaized.net/hls/live/2006635/P-2QMTL0_MTL/master.m3u8\"}]}")
}

pub fn handle_radio_play(req: &Request) -> Response {
    let idx = req
        .query_param("idx")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let urls = [
        ("FIP Radio", "https://icecast.radiofrance.fr/fip-hifi.aac"),
        ("FIP Jazz", "https://icecast.radiofrance.fr/fipjazz-hifi.aac"),
        ("FIP Electro", "https://icecast.radiofrance.fr/fipelectro-hifi.aac"),
        (
            "ICI Musique QC",
            "https://rcavliveaudio.akamaized.net/hls/live/2006635/P-2QMTL0_MTL/master.m3u8",
        ),
    ];
    let (name, url) = urls[idx.min(urls.len() - 1)];
    crate::ipc_ram::send_abstract_ipc(&format!("CAST_URL:{}", url));
    crate::notif_toast::push(&format!("Radio : {}", name), crate::notif_toast::NotifKind::Info);
    Response::json_ok(format!("{{\"ok\":true,\"station\":\"{}\"}}", name))
}

pub fn handle_media_scan() -> Response {
    let mut found: Vec<String> = Vec::new();
    let mut dirs: Vec<String> = vec![
        "/sdcard/Download".into(),
        "/sdcard/Movies".into(),
        "/sdcard/Music".into(),
        "/sdcard/Android/data/org.gaiatv.gaia/files".into(),
    ];
    if let Ok(rd) = std::fs::read_dir("/mnt/media_rw") {
        for e in rd.flatten().take(4) {
            dirs.push(e.path().to_string_lossy().to_string());
        }
    }
    for dir in &dirs {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten().take(32) {
                let p = e.path();
                if let Some(ext) = p.extension().and_then(|x| x.to_str()) {
                    let el = ext.to_ascii_lowercase();
                    if matches!(el.as_str(), "cbz" | "cbr" | "mp4" | "mkv" | "flac" | "wav") {
                        let name = e.file_name().to_string_lossy().replace('"', "'");
                        let full = p.to_string_lossy().replace('"', "'");
                        found.push(format!(
                            "{{\"name\":\"{}\",\"ext\":\"{}\",\"path\":\"{}\"}}",
                            name, el, full
                        ));
                    }
                }
            }
        }
    }
    Response::json_ok(format!(
        "{{\"ok\":true,\"count\":{},\"files\":[{}]}}",
        found.len(),
        found.join(",")
    ))
}

pub fn handle_media_open(req: &Request) -> Response {
    let dec = req.query_param_decoded("path").unwrap_or_default();
    let ok = !dec.trim().is_empty();
    if ok {
        crate::ipc_ram::send_abstract_ipc(&format!("MEDIA_PATH:{}", dec.trim()));
    }
    Response::json_ok(format!("{{\"ok\":{}}}", ok))
}

pub fn handle_vol(req: &Request) -> Response {
    let pct = req
        .query_param("pct")
        .and_then(|v| v.parse::<u8>().ok())
        .unwrap_or(50)
        .min(100);
    crate::audio::set_master_volume_pct(pct);
    crate::ipc_ram::send_abstract_ipc(&format!("VOL:{}", pct));
    Response::json_ok(format!("{{\"ok\":true,\"vol\":{}}}", pct))
}

pub fn handle_voice() -> Response {
    crate::ipc_ram::send_abstract_ipc("VOICE_LISTEN");
    Response::json_ok("{\"ok\":true,\"msg\":\"Ecoute du micro demandee (reponse a venir)\"}")
}

pub fn handle_pip(req: &Request) -> Response {
    let url = req.query_param_decoded("url").unwrap_or_default();
    if !url.is_empty() && crate::http_server::is_safe_cast_url(&url) {
        crate::ipc_ram::send_abstract_ipc(&format!("PIP_MEDIA:{}", url));
    }
    Response::json_ok("{\"ok\":true}")
}

pub fn handle_resume() -> Response {
    let recents = crate::gaia_persist::load_recent_targets();
    if let Some((label, target)) = recents.first() {
        if target.starts_with("HDMI:") || target.starts_with("APP:") || target.starts_with("WAD:") {
            crate::ipc_ram::send_abstract_ipc(target);
        } else {
            crate::ipc_ram::send_abstract_ipc(&format!("APP:{}", target));
        }
        crate::notif_toast::push(&format!(">> Reprise : {}", label), crate::notif_toast::NotifKind::Info);
        Response::json_ok(format!("{{\"ok\":true,\"label\":\"{}\"}}", label.replace('"', "'")))
    } else {
        Response::json_ok("{\"ok\":false,\"error\":\"Aucune session récente\"}")
    }
}

pub fn handle_handoff(req: &Request) -> Response {
    let mut url = req.body_str_lossy().trim().to_string();
    if url.is_empty() {
        url = req.query_param_decoded("url").unwrap_or_default();
    } else if url.starts_with('{') {
        if let Some(u) = url.split("\"url\"").nth(1).and_then(|v| v.split('"').nth(1)) {
            url = u.to_string();
        }
    }
    let ok = crate::http_server::is_safe_cast_url(&url);
    if ok {
        crate::ipc_ram::send_abstract_ipc(&format!("CAST_URL:{}", url));
        crate::notif_toast::push("[TV] Lien recu -> Lancement TV", crate::notif_toast::NotifKind::Success);
    }
    Response::json_ok(format!("{{\"ok\":{}}}", ok))
}

pub fn handle_iptv_set(req: &Request) -> Response {
    let body = req.body_str_lossy();
    let trimmed = body.trim();
    let p_path = crate::paths::host_or_android_file("iptv_custom.m3u");
    let ok = !trimmed.is_empty() && std::fs::write(p_path, trimmed).is_ok();
    let ch_cnt = trimmed
        .lines()
        .filter(|l| l.trim_start().starts_with("#EXTINF"))
        .count();
    Response::json_ok(format!("{{\"ok\":{},\"channels\":{}}}", ok, ch_cnt))
}

pub fn handle_subtitles_load(req: &Request) -> Response {
    let body = req.body_str_lossy();
    let cues = gaia_core::subtitles::load_global_subtitles(&body);
    Response::json_ok(format!("{{\"ok\":{},\"cues\":{}}}", cues > 0, cues))
}

pub fn handle_subtitles_offset(req: &Request) -> Response {
    let ms = req
        .query_param("ms")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);
    let applied = gaia_core::subtitles::set_global_subtitle_offset_ms(ms);
    Response::json_ok(format!("{{\"ok\":true,\"offset_ms\":{}}}", applied))
}

pub fn handle_subtitles_status() -> Response {
    Response::json_public_ro(gaia_core::subtitles::global_subtitles_status_json())
}

pub fn handle_subtitles_cue(req: &Request) -> Response {
    let ms = req
        .query_param("ms")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    let text = gaia_core::subtitles::active_global_subtitle_at(ms).unwrap_or_default();
    let esc = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\r', "")
        .replace('\n', "\\n");
    Response::json_public_ro(format!("{{\"ok\":true,\"ms\":{},\"text\":\"{}\"}}", ms, esc))
}

pub fn handle_retro_status() -> Response {
    Response::json_public_ro(gaia_retro::libretro_bridge::retro_runner_status_json())
}

pub fn handle_retro_rewind() -> Response {
    let req_id = gaia_retro::libretro_bridge::request_global_rewind();
    crate::notif_toast::push("[Retro] Rewind demandé", crate::notif_toast::NotifKind::Info);
    Response::json_ok(format!("{{\"ok\":true,\"rewind_requests\":{}}}", req_id))
}

/// Déclenche une incrustation PiP Caméra RTSP LAN uniquement (anti-SSRF RFC 1918, Lot 18.3).
pub fn handle_pip_camera(req: &Request) -> Response {
    let url = req
        .query_param_decoded("url")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| req.body_str_lossy().trim().to_string());
    if !gaia_companion::ha_ws::is_safe_lan_rtsp_url(&url) {
        return Response::json(
            "400 Bad Request",
            "{\"ok\":false,\"error\":\"lan_rtsp_only\"}",
        );
    }
    crate::ipc_ram::send_abstract_ipc(&format!("PIP_MEDIA:{}", url));
    crate::notif_toast::push("[CAM] Flux RTSP LAN PiP", crate::notif_toast::NotifKind::Info);
    Response::json_ok("{\"ok\":true,\"pip\":\"rtsp_lan\"}")
}

/// Lance Xbox Game Pass / Cloud Gaming (app native ou WebView plein écran embarquée).
pub fn handle_cloud_gamepass(req: &Request) -> Response {
    let provider = req.query_param("provider").unwrap_or("xbox");
    let clean = match provider {
        "geforce" | "gfn" => "geforce",
        "luna" => "luna",
        _ => "xbox",
    };
    crate::ipc_ram::send_abstract_ipc(&format!("CLOUD_GAME:{}", clean));
    crate::notif_toast::push("[CLOUD] Xbox Game Pass", crate::notif_toast::NotifKind::Success);
    Response::json_ok(format!("{{\"ok\":true,\"provider\":\"{}\"}}", clean))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn netstream_probe_rejects_public_ip_ssrf() {
        let raw = b"GET /api/netstream/probe?url=rtsp%3A%2F%2F8.8.8.8%3A554%2Flive HTTP/1.1\r\nHost: tv\r\n\r\n";
        let (req, _) = Request::parse_head(raw).expect("parse request head");
        let resp = handle_netstream_probe(&req);
        assert_eq!(resp.status, "400 Bad Request");
        assert!(String::from_utf8_lossy(&resp.body).contains("lan_rtsp_only"));
    }
}
