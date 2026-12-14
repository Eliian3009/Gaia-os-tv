//! Handlers typés : Système, SSE partagé (`gaia-sse`), WebSocket `/ws`, Domotique, VPN,
//! Préférences, Règles & Utilitaires (`src/http/handlers/system.rs`, Lot 9.5 & 9.8).

use crate::http::middleware::enforce_middlewares;
use crate::http::request::Request;
use crate::http::response::Response;
use crate::http::router::RouteMeta;
use crate::*;
use std::io::{Read, Write};
use std::net::{IpAddr, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

// --- Diffuseur SSE unique partagé (Lot 9.8 : 1 seul thread `gaia-sse` pour N clients) ---

const MAX_SSE_CLIENTS: usize = 16;

struct SseHub {
    clients: Mutex<Vec<TcpStream>>,
    cv: Condvar,
}

static SSE_HUB: OnceLock<SseHub> = OnceLock::new();

fn ensure_sse_hub() -> &'static SseHub {
    SSE_HUB.get_or_init(|| {
        let hub = SseHub {
            clients: Mutex::new(Vec::with_capacity(MAX_SSE_CLIENTS)),
            cv: Condvar::new(),
        };
        let _ = std::thread::Builder::new()
            .name("gaia-sse".into())
            .stack_size(128 * 1024)
            .spawn(|| {
                let hub_ref = SSE_HUB.get().expect("SSE_HUB init");
                loop {
                    {
                        let mut guard = hub_ref.clients.lock().unwrap_or_else(|e| e.into_inner());
                        while guard.is_empty() {
                            guard = hub_ref.cv.wait(guard).unwrap_or_else(|e| e.into_inner());
                        }
                    }

                    let (temp, ram) = crate::powervr_cache::read_tv_vitals();
                    let (_, _, _, _, sun_el) = get_quebec_hm_and_solar();
                    let st = std::fs::read_to_string(crate::paths::STORE_STATUS_PATH)
                        .unwrap_or_else(|_| "{\"id\":\"\",\"state\":\"idle\",\"pct\":0}".to_string());
                    let payload = format!(
                        "data: {{\"temp\":{:.1},\"ram\":{},\"sun\":{:.1},\"store\":{}}}\n\n",
                        temp,
                        ram,
                        sun_el,
                        st.trim()
                    );

                    {
                        let mut guard = hub_ref.clients.lock().unwrap_or_else(|e| e.into_inner());
                        guard.retain_mut(|sock| sock.write_all(payload.as_bytes()).is_ok());
                    }

                    std::thread::sleep(Duration::from_millis(1500));
                }
            });
        hub
    })
}

/// Enregistre un client SSE dans le diffuseur unique `gaia-sse` (aucun `thread::spawn` par client).
pub fn attach_sse_client(mut s: TcpStream) {
    let hdr = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nAccess-Control-Allow-Origin: *\r\nConnection: keep-alive\r\n\r\n";
    let _ = s.set_write_timeout(Some(Duration::from_millis(250)));
    if s.write_all(hdr.as_bytes()).is_err() {
        return;
    }
    let hub = ensure_sse_hub();
    let mut guard = hub.clients.lock().unwrap_or_else(|e| e.into_inner());
    if guard.len() >= MAX_SSE_CLIENTS {
        let _ = guard.remove(0);
    }
    guard.push(s);
    drop(guard);
    hub.cv.notify_one();
}

// --- WebSocket RFC 6455 (`/ws`) ---

pub fn handle_websocket_upgrade(req: &Request, mut s: TcpStream) {
    let is_ws = req
        .header("upgrade")
        .map(|u| u.eq_ignore_ascii_case("websocket"))
        .unwrap_or(false);
    let ws_key = req.header("sec-websocket-key").unwrap_or("");
    if !is_ws || ws_key.is_empty() {
        let _ = Response::json("400 Bad Request", "{\"ok\":false,\"error\":\"ws_upgrade_required\"}")
            .write_to(&mut s);
        return;
    }
    let accept = gaia_companion::ws_rfc6455::compute_accept_key(ws_key);
    let hs = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
        accept
    );
    if s.write_all(hs.as_bytes()).is_err() {
        return;
    }
    let _ = s.set_read_timeout(Some(Duration::from_secs(
        gaia_companion::ws_rfc6455::WS_IDLE_TIMEOUT_SECS,
    )));
    let mut buf = [0u8; 1024];
    loop {
        match s.read(&mut buf) {
            Ok(0) => break,
            Err(_) => {
                // Timeout d'inactivité (30 s) ou erreur socket -> fermeture propre RFC 6455
                let close = gaia_companion::ws_rfc6455::encode_close_frame(1000, "idle_timeout");
                let _ = s.write_all(&close);
                break;
            }
            Ok(n) => {
                if let Some(frame) = gaia_companion::ws_rfc6455::classify_client_frame(&buf[..n]) {
                    match frame {
                        gaia_companion::ws_rfc6455::WsClientFrame::Close(code) => {
                            let close = gaia_companion::ws_rfc6455::encode_close_frame(code, "bye");
                            let _ = s.write_all(&close);
                            break;
                        }
                        gaia_companion::ws_rfc6455::WsClientFrame::Ping(payload) => {
                            let pong = gaia_companion::ws_rfc6455::encode_pong_frame(&payload);
                            if s.write_all(&pong).is_err() {
                                break;
                            }
                        }
                        gaia_companion::ws_rfc6455::WsClientFrame::Pong(_)
                        | gaia_companion::ws_rfc6455::WsClientFrame::Other(_, _) => {}
                        gaia_companion::ws_rfc6455::WsClientFrame::Text(txt) => {
                            let code_str = txt.trim().strip_prefix("c:").unwrap_or(txt.trim());
                            if let Ok(code) = code_str.parse::<u32>() {
                                let mapped = match code {
                                    19 => 3,
                                    20 => 4,
                                    21 => 1,
                                    22 => 2,
                                    23 | 96 | 99 => 5,
                                    97 | 4 => 9,
                                    100 => 24,
                                    x if x <= 33 => x,
                                    _ => 0,
                                };
                                if mapped > 0 {
                                    REMOTE_PENDING_CMD.store(mapped, Ordering::Relaxed);
                                }
                            }
                            let ack = gaia_companion::ws_rfc6455::encode_text_frame("{\"ok\":true}");
                            if s.write_all(&ack).is_err() {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
}

// --- Pages statiques & manifest ---

pub fn handle_manifest() -> Response {
    let mf = r##"{"name":"GAIA-TV Remote","short_name":"GAIA Remote","start_url":"/","display":"standalone","background_color":"#0b0f14","theme_color":"#0b0f14","share_target":{"action":"/api/cast","method":"GET","params":{"url":"url","text":"url"}}}"##;
    Response::binary(
        "200 OK",
        "application/manifest+json; charset=utf-8",
        mf.as_bytes().to_vec(),
    )
    .with_public_cors()
}

pub fn handle_gamepad_html() -> Response {
    let html = r##"<!doctype html><html><head><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1,user-scalable=no'><title>GAIA Gamepad</title><style>body{margin:0;background:#0e1217;color:#eef2f7;font-family:system-ui,sans-serif;display:flex;flex-direction:column;align-items:center;padding:16px;gap:14px}.pad{display:grid;grid-template-columns:repeat(3,64px);gap:8px}.btn{height:58px;border-radius:14px;border:1px solid #2b3545;background:#1b222c;color:#fff;font-weight:700;font-size:16px;touch-action:manipulation}.btn:active{background:#3b82f6}.abxy{display:grid;grid-template-columns:repeat(2,74px);gap:10px}.cast{display:flex;gap:8px;width:100%;max-width:340px}.cast input{flex:1;padding:10px;border-radius:10px;border:1px solid #2b3545;background:#141a22;color:#fff}.badge{font-size:12px;padding:4px 10px;border-radius:99px;background:#1f2937;color:#93c5fd}</style></head><body><h3>GAIA Second Écran &amp; Gamepad <span id='wsb' class='badge'>HTTP</span></h3><div class='pad'><div></div><button class='btn' onclick="k(19)">▲</button><div></div><button class='btn' onclick="k(21)">◀</button><button class='btn' onclick="k(23)">OK</button><button class='btn' onclick="k(22)">▶</button><div></div><button class='btn' onclick="k(20)">▼</button><div></div></div><div class='abxy'><button class='btn' onclick="k(96)">A / FIRE</button><button class='btn' onclick="k(97)">B / BACK</button><button class='btn' onclick="k(99)">X / USE</button><button class='btn' onclick="k(100)">Y / MAP</button></div><div class='cast'><input id='cu' placeholder='https://youtu.be/...'><button class='btn' style='width:80px;height:42px' onclick='castUrl()'>Cast</button></div><button class='btn' style='width:220px;height:44px' onclick='scanDlna()'>Scanner LAN DLNA</button><pre id='out' style='font-size:12px;max-width:340px;white-space:pre-wrap'></pre><script>let ws=null;function initWs(){try{ws=new WebSocket((location.protocol==='https:'?'wss://':'ws://')+location.host+'/ws');ws.onopen=()=>{const b=document.getElementById('wsb');b.textContent='WS <15ms';b.style.color='#34d399';};ws.onclose=()=>{document.getElementById('wsb').textContent='HTTP';setTimeout(initWs,2000);};}catch(_){}}initWs();function k(c){if(navigator.vibrate)navigator.vibrate(25);if(ws&&ws.readyState===1){ws.send('c:'+c);}else{fetch('/cmd?c='+c);}}function castUrl(){const u=document.getElementById('cu').value;if(!u)return;fetch('/api/cast?url='+encodeURIComponent(u)).then(r=>r.json()).then(d=>document.getElementById('out').textContent=JSON.stringify(d));}function scanDlna(){document.getElementById('out').textContent='Scan SSDP...';fetch('/api/dlna').then(r=>r.json()).then(d=>document.getElementById('out').textContent=JSON.stringify(d,null,2));}</script></body></html>"##;
    Response::html(html)
}

pub fn handle_diag_html() -> Response {
    let frame_ms = gaia_core::stutter_guard::LAST_FRAME_MS_X10.load(Ordering::Relaxed) as f32 / 10.0;
    let eco = gaia_core::stutter_guard::ECO_VRAM_AUTO.load(Ordering::Relaxed);
    let heals = gaia_core::stutter_guard::STUTTER_HEAL_COUNT.load(Ordering::Relaxed);
    let logs = crate::ring_log::export_logs_json();
    let html = format!(
        "<!doctype html><html><head><meta charset='utf-8'><title>GAIA-TV Boîte Noire</title><style>body{{background:#0b0f14;color:#e6edf3;font-family:monospace;padding:24px}}pre{{background:#161b22;padding:16px;border-radius:8px;overflow:auto}}button{{background:#238636;color:#fff;border:none;padding:10px 14px;border-radius:8px;cursor:pointer;margin-right:8px;font-weight:700}}button.sec{{background:#30363d}}</style></head><body><h2>GAIA-TV OS — Boîte Noire Diagnostic</h2><p>Frame: {:.1} ms | Eco-VRAM Auto: {} | Heals: {}</p><div style='margin:12px 0'><button onclick='copyMd()'>📋 Copier rapport GitHub (Markdown)</button><button class='sec' onclick=\"location.href='/api/diag/bundle'\">⬇ Bundle JSON (sans PII)</button><button class='sec' onclick='resetDiag()'>🔄 Reset Watchdog</button></div><pre id='logs'>{}</pre><script>function copyMd(){{const md='### GAIA-TV OS Diagnostic\\n- Frame: {:.1} ms\\n- Eco-VRAM Auto: {}\\n- Stutter Heals: {}\\n```json\\n'+document.getElementById('logs').textContent+'\\n```';if(navigator.clipboard)navigator.clipboard.writeText(md);alert('Rapport Markdown prêt pour GitHub Issue');}}function resetDiag(){{fetch('/api/diag/reset').then(()=>location.reload());}}</script></body></html>",
        frame_ms, eco, heals, logs, frame_ms, eco, heals
    );
    Response::html(html)
}

// --- Statut, Santé, Télémétrie & Diagnostic ---

pub fn handle_status(tv_ip: &str) -> Response {
    let (temp, free_ram) = crate::powervr_cache::read_tv_vitals();
    let (h, m, _, _, sun_el) = get_quebec_hm_and_solar();
    let globe_act = GLOBE_ACTIVE_ATOMIC.load(Ordering::Relaxed);
    let globe_cid = GLOBE_COUNTRY_ATOMIC.load(Ordering::Relaxed);
    let globe_iss = GLOBE_ISS_ATOMIC.load(Ordering::Relaxed);
    let c_name = if (globe_cid as usize) < crate::solar_globe::COUNTRIES.len() {
        crate::solar_globe::COUNTRIES[globe_cid as usize].name
    } else {
        "QUÉBEC"
    };
    Response::json_public_ro(format!(
        "{{\"status\":\"OK\",\"os\":\"GAIA-TV\",\"temp\":{:.1},\"temp_c\":{:.1},\"ram\":{},\"ram_mb\":{},\"time\":\"{:02}:{:02}\",\"sun\":{:.1},\"country_idx\":{},\"globe\":{{\"active\":{},\"country_id\":{},\"name\":\"{}\",\"iss\":{}}},\"ip\":\"{}\"}}",
        temp, temp, free_ram, free_ram, h, m, sun_el, globe_cid, globe_act, globe_cid, c_name, globe_iss, tv_ip
    ))
}

pub fn handle_health() -> Response {
    let theme = crate::bento_renderer::get_diurnal_theme();
    let ktx_dir = std::path::Path::new("/sdcard/Android/data/org.gaiatv.gaia/files/diurnal_dandadan").exists();
    let vmrss = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1).map(|v| v.to_string()))
        })
        .unwrap_or_else(|| "?".to_string());
    let last = crate::gaia_persist::load_last_target()
        .map(|(k, v)| format!("{}:{}", k, v).replace('"', "'"))
        .unwrap_or_else(|| "aucune".to_string());
    Response::json_public_ro(format!(
        "{{\"ok\":true,\"pid\":{},\"vmrss_kb\":\"{}\",\"theme_code\":{},\"theme\":\"{}\",\"ktx_dir\":{},\"last_target\":\"{}\"}}",
        std::process::id(),
        vmrss,
        theme as u32,
        theme.label(),
        ktx_dir,
        last
    ))
}

pub fn handle_telemetry() -> Response {
    let (temp_c, free_ram_mb) = crate::powervr_cache::read_tv_vitals();
    let vmrss_kb = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|st| {
            st.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse::<u32>().ok())
        })
        .unwrap_or(0);
    let (fps, p99_ms) = crate::convars::read_frame_telemetry();
    let target_fps = crate::convars::CVAR_TARGET_FPS.load(Ordering::Relaxed);
    let frame_ms = gaia_core::stutter_guard::LAST_FRAME_MS_X10.load(Ordering::Relaxed) as f32 / 10.0;
    let eco = gaia_core::stutter_guard::ECO_VRAM_AUTO.load(Ordering::Relaxed);
    let tier = if temp_c >= 72.0 {
        gaia_core::thermal_governor::ThermalTier::Emergency
    } else if temp_c >= 65.0 {
        gaia_core::thermal_governor::ThermalTier::EcoMode
    } else if temp_c >= 55.0 {
        gaia_core::thermal_governor::ThermalTier::Balanced
    } else {
        gaia_core::thermal_governor::ThermalTier::HighQuality
    };
    gaia_core::thermal_governor::record_global_telemetry(temp_c, frame_ms, tier, eco);
    let history = gaia_core::thermal_governor::global_telemetry_history_json(120);
    Response::json_public_ro(format!(
        "{{\"ok\":true,\"temp_c\":{:.1},\"free_ram_mb\":{},\"vmrss_kb\":{},\"fps\":{:.1},\"target_fps\":{},\"p99_ms\":{:.1},\"blackout\":{},\"wled_ip\":\"{}\",\"history\":{}}}",
        temp_c,
        free_ram_mb,
        vmrss_kb,
        fps,
        target_fps,
        p99_ms,
        crate::convars::is_audio_blackout(),
        crate::convars::get_wled_ip_str(),
        history
    ))
}

pub fn handle_states() -> Response {
    Response::json_public_ro(format!("{{\"ok\":true,\"convars\":{}}}", crate::convars::convars_json()))
}

pub fn handle_convars() -> Response {
    Response::json_public_ro(crate::convars::convars_json())
}

pub fn handle_logs() -> Response {
    Response::json_ok(crate::ring_log::export_logs_json())
}

pub fn handle_diag_json() -> Response {
    let frame_ms = gaia_core::stutter_guard::LAST_FRAME_MS_X10.load(Ordering::Relaxed) as f32 / 10.0;
    let eco = gaia_core::stutter_guard::ECO_VRAM_AUTO.load(Ordering::Relaxed);
    let heals = gaia_core::stutter_guard::STUTTER_HEAL_COUNT.load(Ordering::Relaxed);
    let trims = gaia_core::stutter_guard::TRIM_MEMORY_REQUESTS.load(Ordering::Relaxed);
    let dev_open = gaia_core::dev_console::is_open();
    let logs = crate::ring_log::export_logs_json();
    Response::json_ok(format!(
        "{{\"frame_ms\":{:.1},\"eco_vram_auto\":{},\"stutter_heal_count\":{},\"trim_memory_requests\":{},\"dev_console_open\":{},\"ring_log\":{}}}",
        frame_ms, eco, heals, trims, dev_open, logs
    ))
}

pub fn handle_diag_reset() -> Response {
    gaia_core::stutter_guard::ECO_VRAM_AUTO.store(false, Ordering::Relaxed);
    gaia_core::stutter_guard::STUTTER_HEAL_COUNT.store(0, Ordering::Relaxed);
    gaia_core::stutter_guard::TRIM_MEMORY_REQUESTS.store(0, Ordering::Relaxed);
    let _ = crate::gaia_persist::mark_boot_stable();
    crate::ring_log::push_log(crate::ring_log::LogLevel::Info, 210, "Diag reset & watchdog cleared");
    Response::json_ok("{\"ok\":true}")
}

pub fn handle_speedtest() -> Response {
    Response::binary("200 OK", "application/octet-stream", vec![b'G'; 262_144]).with_public_cors()
}

pub fn handle_toolbox_diag() -> Response {
    let (temp, free_ram) = crate::powervr_cache::read_tv_vitals();
    let roms_cnt = crate::app_grid::scan_tv_roms().len();
    let hits = LAN_CLIENT_HITS.load(Ordering::Relaxed);
    let wol_mac = std::fs::read_to_string(crate::paths::WOL_MAC_PATH)
        .unwrap_or_default()
        .trim()
        .to_string();
    Response::json_ok(format!(
        "{{\"ok\":true,\"temp_c\":{:.1},\"ram_mb\":{},\"roms\":{},\"hits\":{},\"persist\":true,\"wol_mac\":\"{}\"}}",
        temp, free_ram, roms_cnt, hits, wol_mac
    ))
}

pub fn handle_hdmi_list() -> Response {
    let raw = std::fs::read_to_string(crate::paths::HDMI_INPUTS_PATH).unwrap_or_default();
    let entries: Vec<String> = raw
        .lines()
        .filter_map(|l| {
            let (k, v) = l.split_once('|')?;
            Some(format!(
                "{{\"port\":\"{}\",\"label\":\"{}\"}}",
                k.trim(),
                v.trim().replace('"', "'")
            ))
        })
        .collect();
    Response::json_public_ro(format!("{{\"inputs\":[{}]}}", entries.join(",")))
}

// --- Home Assistant & VPN ---

pub fn handle_ha_status() -> Response {
    let cfg = std::fs::read_to_string(crate::paths::HA_CONFIG_PATH).unwrap_or_default();
    let configured = cfg.trim().contains('|');
    Response::json_ok(format!("{{\"ok\":true,\"configured\":{}}}", configured))
}

pub fn handle_ha_config(req: &Request) -> Response {
    let body = req.body_str_lossy();
    let trimmed = body.trim();
    let ok = trimmed.contains('|') && std::fs::write(crate::paths::HA_CONFIG_PATH, trimmed).is_ok();
    Response::json_ok(format!("{{\"ok\":{}}}", ok))
}

pub fn handle_ha_entities() -> Response {
    let cfg = std::fs::read_to_string(crate::paths::HA_CONFIG_PATH).unwrap_or_default();
    let json = if let Some((url, tok)) = cfg.trim().split_once('|') {
        match ha_http_call(url.trim(), tok.trim(), "GET", "/api/states", "") {
            Ok(raw) => format!(
                "{{\"ok\":true,\"entities\":[{}]}}",
                crate::http_server::extract_ha_entities_json(&raw).join(",")
            ),
            Err(e) => format!("{{\"ok\":false,\"error\":\"{}\",\"entities\":[]}}", e),
        }
    } else {
        "{\"ok\":false,\"error\":\"HA non configuré\",\"entities\":[]}".to_string()
    };
    Response::json_ok(json)
}

pub fn handle_ha_toggle(req: &Request) -> Response {
    let ent = req.query_param_decoded("entity").unwrap_or_default();
    let domain = ent.split('.').next().unwrap_or("homeassistant");
    let cfg = std::fs::read_to_string(crate::paths::HA_CONFIG_PATH).unwrap_or_default();
    let json = if let Some((url, tok)) = cfg.trim().split_once('|') {
        let path = format!("/api/services/{}/toggle", domain);
        let body = format!("{{\"entity_id\":\"{}\"}}", ent.replace('"', ""));
        match ha_http_call(url.trim(), tok.trim(), "POST", &path, &body) {
            Ok(_) => format!("{{\"ok\":true,\"entity\":\"{}\"}}", ent.replace('"', "")),
            Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", e),
        }
    } else {
        "{\"ok\":false,\"error\":\"HA non configuré\"}".to_string()
    };
    Response::json_ok(json)
}

pub fn handle_vpn_status() -> Response {
    Response::json_ok(crate::vpn_tunnel::status_json())
}

pub fn handle_vpn_switch(req: &Request) -> Response {
    let reg = crate::vpn_tunnel::VpnRegion::from_code(req.query_param("region").unwrap_or("off"));
    let _ = crate::vpn_tunnel::request_switch(reg);
    Response::json_ok(crate::vpn_tunnel::status_json())
}

pub fn handle_vpn_config(req: &Request) -> Response {
    let reg = crate::vpn_tunnel::VpnRegion::from_code(req.query_param("region").unwrap_or("qc"));
    let body = req.body_str_lossy();
    let json = match crate::vpn_tunnel::save_config(reg, &body) {
        Ok(()) => {
            crate::notif_toast::push(
                &format!("Config VPN {} enregistrée", reg.label()),
                crate::notif_toast::NotifKind::Success,
            );
            "{\"ok\":true}".to_string()
        }
        Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", e),
    };
    Response::json_ok(json)
}

// --- Veille, Comptes, Tuiles, Boot Direct, Listes, Post-It & Presse-papiers ---

pub fn handle_sleep_status() -> Response {
    Response::json_public_ro(crate::sleep_timer::status_json())
}

pub fn handle_sleep_set(req: &Request) -> Response {
    let mins = req
        .query_param("min")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    crate::sleep_timer::set_minutes(mins);
    Response::json_ok(crate::sleep_timer::status_json())
}

pub fn handle_accounts_list() -> Response {
    Response::json_ok(crate::accounts::accounts_json())
}

pub fn handle_accounts_add(req: &Request) -> Response {
    let label = req.query_param_decoded("label").unwrap_or_default();
    let email = req.query_param_decoded("email").unwrap_or_default();
    let kind = crate::accounts::AccountKind::from_str(&req.query_param_decoded("kind").unwrap_or_default());
    let url = req.query_param_decoded("url").unwrap_or_default();
    let json = match crate::accounts::add_account(&label, &email, kind, &url) {
        Ok(id) => {
            crate::notif_toast::push(&format!("Compte {} ajouté", email), crate::notif_toast::NotifKind::Success);
            format!("{{\"ok\":true,\"id\":{}}}", id)
        }
        Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", e),
    };
    Response::json_ok(json)
}

pub fn handle_accounts_remove(req: &Request) -> Response {
    let id = req
        .query_param("id")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    let ok = crate::accounts::remove_account(id);
    if ok {
        crate::notif_toast::push("Compte supprimé", crate::notif_toast::NotifKind::Info);
    }
    Response::json_ok(format!("{{\"ok\":{}}}", ok))
}

pub fn handle_tiles_list() -> Response {
    Response::json_public_ro(crate::tile_config::to_json())
}

pub fn handle_tiles_set(req: &Request) -> Response {
    let id = req
        .query_param("id")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(99);
    let title = req.query_param_decoded("title").unwrap_or_default();
    let ok = crate::tile_config::set_tile_title(id, &title);
    if ok {
        crate::notif_toast::push(&format!("Tuile {} renommée", id), crate::notif_toast::NotifKind::Success);
    }
    Response::json_ok(format!("{{\"ok\":{}}}", ok))
}

pub fn handle_tiles_hide(req: &Request) -> Response {
    let id = req
        .query_param("id")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(99);
    let hid = req.query_param("hidden") == Some("1");
    let ok = crate::tile_config::set_tile_hidden(id, hid);
    if ok {
        crate::notif_toast::push(
            if hid { "Tuile masquée" } else { "Tuile affichée" },
            crate::notif_toast::NotifKind::Info,
        );
    }
    Response::json_ok(format!("{{\"ok\":{}}}", ok))
}

pub fn handle_tiles_move(req: &Request) -> Response {
    let id = req
        .query_param("id")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(99);
    let dir = req
        .query_param("dir")
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(0);
    let ok = crate::tile_config::move_dock_tile(id, dir);
    if ok {
        crate::notif_toast::push("Ordre du dock mis à jour", crate::notif_toast::NotifKind::Success);
    }
    Response::json_ok(format!("{{\"ok\":{}}}", ok))
}

pub fn handle_tiles_reset() -> Response {
    crate::tile_config::reset_all();
    crate::notif_toast::push("Tuiles réinitialisées", crate::notif_toast::NotifKind::Info);
    Response::json_ok("{\"ok\":true}")
}

pub fn handle_boot_status() -> Response {
    let bt_path = crate::paths::host_or_android_file("boot_target.txt");
    let cur = std::fs::read_to_string(bt_path)
        .unwrap_or_default()
        .trim()
        .to_string();
    Response::json_public_ro(format!(
        "{{\"boot_target\":\"{}\"}}",
        if cur.is_empty() { "off" } else { cur.as_str() }
    ))
}

pub fn handle_boot_set(req: &Request) -> Response {
    let dec = req.query_param_decoded("target").unwrap_or_default();
    let bt_path = crate::paths::host_or_android_file("boot_target.txt");
    if dec.is_empty() || dec.eq_ignore_ascii_case("off") {
        let _ = std::fs::remove_file(bt_path);
        crate::notif_toast::push("Boot Direct désactivé", crate::notif_toast::NotifKind::Info);
    } else {
        let _ = std::fs::write(bt_path, dec.trim());
        crate::notif_toast::push(
            &format!("Boot Direct : {}", dec.trim()),
            crate::notif_toast::NotifKind::Success,
        );
    }
    Response::json_ok(format!(
        "{{\"ok\":true,\"boot_target\":\"{}\"}}",
        dec.trim().replace('"', "'")
    ))
}

fn family_list_path(req: &Request) -> String {
    let is_chores = req.query_param("kind") == Some("chores");
    crate::paths::host_or_android_file(if is_chores { "chores_list.txt" } else { "shop_list.txt" })
}

fn render_family_list_json(raw: &str) -> Response {
    let items_json: Vec<String> = raw
        .lines()
        .filter(|l| !l.trim().is_empty())
        .enumerate()
        .map(|(i, l)| {
            let (done, txt) = if let Some(r) = l.strip_prefix("[x] ") {
                (true, r)
            } else if let Some(r) = l.strip_prefix("[ ] ") {
                (false, r)
            } else {
                (false, l)
            };
            format!("{{\"idx\":{},\"done\":{},\"text\":\"{}\"}}", i, done, txt.replace('"', "'"))
        })
        .collect();
    Response::json_ok(format!("{{\"ok\":true,\"items\":[{}]}}", items_json.join(",")))
}

pub fn handle_list_get(req: &Request) -> Response {
    let raw = std::fs::read_to_string(family_list_path(req)).unwrap_or_default();
    render_family_list_json(&raw)
}

pub fn handle_list_add(req: &Request) -> Response {
    let path = family_list_path(req);
    let mut raw = std::fs::read_to_string(&path).unwrap_or_default();
    let dec = req.query_param_decoded("text").unwrap_or_default();
    let clean = dec.trim().replace('\n', " ");
    if !clean.is_empty() {
        if !raw.is_empty() && !raw.ends_with('\n') {
            raw.push('\n');
        }
        raw.push_str(&format!("[ ] {}\n", clean));
        let _ = std::fs::write(&path, &raw);
    }
    render_family_list_json(&raw)
}

pub fn handle_list_toggle(req: &Request) -> Response {
    let path = family_list_path(req);
    let mut raw = std::fs::read_to_string(&path).unwrap_or_default();
    if let Some(target_i) = req.query_param("idx").and_then(|s| s.parse::<usize>().ok()) {
        let mut lines: Vec<String> = raw.lines().map(|l| l.to_string()).collect();
        if let Some(line) = lines.get_mut(target_i) {
            if let Some(rest) = line.strip_prefix("[ ] ") {
                *line = format!("[x] {}", rest);
            } else if let Some(rest) = line.strip_prefix("[x] ") {
                *line = format!("[ ] {}", rest);
            }
            raw = lines.join("\n") + "\n";
            let _ = std::fs::write(&path, &raw);
        }
    }
    render_family_list_json(&raw)
}

pub fn handle_list_clear(req: &Request) -> Response {
    let path = family_list_path(req);
    let _ = std::fs::remove_file(path);
    render_family_list_json("")
}

pub fn handle_postit_get() -> Response {
    let p_path = crate::paths::host_or_android_file("postit.txt");
    let cur = std::fs::read_to_string(p_path).unwrap_or_default();
    Response::json_public_ro(format!(
        "{{\"text\":\"{}\"}}",
        cur.trim().replace('"', "'").replace('\n', " ")
    ))
}

pub fn handle_postit_set(req: &Request) -> Response {
    let dec = req.query_param_decoded("text").unwrap_or_default();
    let p_path = crate::paths::host_or_android_file("postit.txt");
    if dec.trim().is_empty() {
        let _ = std::fs::remove_file(p_path);
        crate::notif_toast::push("Post-It effacé", crate::notif_toast::NotifKind::Info);
    } else {
        let _ = std::fs::write(p_path, dec.trim());
        crate::notif_toast::push(&format!("Post-It : {}", dec.trim()), crate::notif_toast::NotifKind::Success);
    }
    Response::json_ok(format!("{{\"ok\":true,\"text\":\"{}\"}}", dec.trim().replace('"', "'")))
}

pub fn handle_clipboard_get() -> Response {
    let mem = gaia_companion::local_drop::get_lan_clipboard();
    let txt = if mem.is_empty() {
        std::fs::read_to_string(crate::paths::CLIPBOARD_PATH).unwrap_or_default()
    } else {
        mem
    };
    let esc = txt
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "");
    Response::json_ok(format!("{{\"ok\":true,\"text\":\"{}\"}}", esc))
}

pub fn handle_clipboard_set_get(req: &Request) -> Response {
    let dec = req.query_param_decoded("text").unwrap_or_default();
    gaia_companion::local_drop::set_lan_clipboard(&dec);
    let _ = std::fs::write(crate::paths::CLIPBOARD_PATH, &dec);
    Response::json_ok("{\"ok\":true}")
}

pub fn handle_clipboard_post(req: &Request) -> Response {
    let mut body = req.body_str_lossy().trim().to_string();
    if body.starts_with('{') {
        if let Some(t) = body.split("\"text\"").nth(1).and_then(|v| v.split('"').nth(1)) {
            body = t.to_string();
        }
    }
    let ok = !body.is_empty();
    if ok {
        gaia_companion::local_drop::set_lan_clipboard(&body);
        let _ = std::fs::write(crate::paths::CLIPBOARD_PATH, &body);
        crate::ipc_ram::send_abstract_ipc(&format!("KBD_TEXT:{}", body));
        crate::notif_toast::push("[OK] Presse-papiers TV mis a jour", crate::notif_toast::NotifKind::Info);
    }
    Response::json_ok(format!("{{\"ok\":{}}}", ok))
}

// --- Règles, Rituels, Intent, Alarme, Patine, Shader, Calibration, Modules90 & Outils ---

pub fn handle_rules_list() -> Response {
    Response::json_public_ro(gaia_core::rituals::rules_json())
}

pub fn handle_rules_add(req: &Request) -> Response {
    let cond = req.query_param_decoded("cond").unwrap_or_default();
    let val = req.query_param_decoded("val").unwrap_or_default();
    let action = req.query_param_decoded("action").unwrap_or_default();
    let json = if let Some(rule) = gaia_core::rituals::parse_rule_spec(&cond, &val, &action) {
        let count = gaia_core::rituals::add_custom_rule(rule);
        format!("{{\"ok\":true,\"custom_count\":{}}}", count)
    } else {
        "{\"ok\":false,\"error\":\"invalid_rule\"}".to_string()
    };
    Response::json_ok(json)
}

pub fn handle_rules_clear() -> Response {
    gaia_core::rituals::clear_custom_rules();
    Response::json_ok("{\"ok\":true,\"custom_count\":0}")
}

pub fn handle_rules_eval(
    req: &Request,
    peer_ip: IpAddr,
    stored_pin: Option<&str>,
    kiosk: bool,
) -> Response {
    let off = crate::city_config::get().utc_offset_hours();
    let atmo = crate::day_cycle::compute_real_day_atmosphere(off, 0.0);
    let mut hour = (atmo.hour_f.floor() as u8).min(23);
    let mut temp_c = crate::hardware::read_soc_temp_celsius();
    let mut playing = crate::renderer::has_now_playing();
    let apply = req.query_param("apply") != Some("0");
    if apply {
        if let Err(denied) = enforce_middlewares(req, RouteMeta::mutating_get(), peer_ip, stored_pin, kiosk) {
            return denied;
        }
    }
    if let Some(v) = req.query_param("hour").and_then(|s| s.parse::<u8>().ok()) {
        hour = v.min(23);
    }
    if let Some(v) = req.query_param("temp").and_then(|s| s.parse::<f32>().ok()) {
        temp_c = v;
    }
    if let Some(v) = req.query_param("playing") {
        playing = v == "1" || v == "true";
    }
    let rules = gaia_core::rituals::all_local_rules();
    let actions = gaia_core::rituals::eval_rules(&rules, hour, temp_c, playing);
    let mut names = Vec::new();
    for act in &actions {
        match act {
            gaia_core::rituals::RuleAction::EnableNightDrc => {
                if apply {
                    crate::convars::apply_convar("gaia_drc", "1");
                }
                names.push("\"EnableNightDrc\"");
            }
            gaia_core::rituals::RuleAction::SetTargetFps30 => {
                if apply {
                    crate::convars::apply_convar("gaia_target_fps", "30");
                }
                names.push("\"SetTargetFps30\"");
            }
            gaia_core::rituals::RuleAction::SetTheme(t) => {
                if apply {
                    crate::convars::apply_convar("gaia_theme", t);
                }
                names.push("\"SetTheme\"");
            }
        }
    }
    Response::json_ok(format!(
        "{{\"hour\":{},\"temp_c\":{:.1},\"playing\":{},\"applied\":{},\"triggered\":[{}]}}",
        hour,
        temp_c,
        playing,
        apply,
        names.join(",")
    ))
}

pub fn handle_ritual_info() -> Response {
    let pred = crate::app_shell::PREDICTED_TILE.load(Ordering::Relaxed);
    Response::json_public_ro(format!(
        "{{\"predicted_tile\":{},\"rituals\":[\"cinema\",\"night\",\"gaming\"]}}",
        pred
    ))
}

pub fn handle_ritual_run(req: &Request) -> Response {
    let name = req.query_param("name").unwrap_or("cinema");
    match name {
        "gaming" => {
            crate::wol::wake_target_pc();
            crate::convars::apply_convar("gaia_target_fps", "60");
            crate::convars::apply_convar("gaia_drc", "0");
            crate::notif_toast::push("Rituel Gaming active", crate::notif_toast::NotifKind::Success);
        }
        "night" => {
            crate::convars::apply_convar("gaia_drc", "1");
            crate::convars::apply_convar("gaia_music", "1");
            crate::convars::apply_convar("gaia_target_fps", "30");
            crate::notif_toast::push("[NUIT] Rituel Nuit active", crate::notif_toast::NotifKind::Info);
        }
        _ => {
            crate::wol::wake_target_pc();
            crate::convars::apply_convar("gaia_eq", "2");
            crate::convars::apply_convar("gaia_virtual_bass", "1");
            crate::convars::apply_convar("gaia_ambilight", "1");
            crate::notif_toast::push("Rituel Cinema active", crate::notif_toast::NotifKind::Success);
        }
    }
    crate::ring_log::push_log(crate::ring_log::LogLevel::Info, 301, "Ritual executed");
    Response::json_ok(format!("{{\"ok\":true,\"ritual\":\"{}\"}}", name.replace('"', "")))
}

pub fn handle_intent(req: &Request) -> Response {
    let dec = req.query_param_decoded("q").unwrap_or_default();
    let intent = gaia_companion::intent::parse_local_intent(&dec);
    let (ok, action) = match intent {
        gaia_companion::intent::LocalIntent::Ritual(r) => {
            match r {
                "gaming" => {
                    crate::convars::apply_convar("gaia_target_fps", "60");
                    crate::convars::apply_convar("gaia_drc", "0");
                }
                "night" => {
                    crate::convars::apply_convar("gaia_drc", "1");
                    crate::convars::apply_convar("gaia_target_fps", "30");
                }
                _ => {
                    crate::convars::apply_convar("gaia_eq", "2");
                    crate::convars::apply_convar("gaia_virtual_bass", "1");
                    crate::convars::apply_convar("gaia_ambilight", "1");
                }
            }
            (true, format!("ritual:{}", r))
        }
        gaia_companion::intent::LocalIntent::LaunchDoom => {
            REMOTE_PENDING_CMD.store(10, Ordering::Relaxed);
            (true, "launch:doom1".to_string())
        }
        gaia_companion::intent::LocalIntent::SleepMinutes(m) => {
            crate::sleep_timer::set_minutes(m as u32);
            (true, format!("sleep:{}m", m))
        }
        gaia_companion::intent::LocalIntent::StopAirPlay => {
            gaia_companion::airplay::set_stopped();
            if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                q.push_back("AIRPLAY_STOP".to_string());
            }
            (true, "airplay:stop".to_string())
        }
        gaia_companion::intent::LocalIntent::Kiosk(on) => {
            crate::convars::set_kiosk_mode(on);
            (true, format!("kiosk:{}", on))
        }
        gaia_companion::intent::LocalIntent::VolumePct(pct) => {
            if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                q.push_back(format!("VOL:{}", pct));
            }
            (true, format!("volume:{}", pct))
        }
        gaia_companion::intent::LocalIntent::SetTheme(t) => {
            let theme = match t {
                1 => crate::bento_renderer::DiurnalTheme::DanDaDan,
                2 => crate::bento_renderer::DiurnalTheme::DanDaDanV2,
                _ => crate::bento_renderer::DiurnalTheme::MontFuji,
            };
            crate::bento_renderer::set_diurnal_theme(theme);
            let _ = crate::gaia_persist::save_live_to_disk();
            (true, format!("theme:{}", t))
        }
        gaia_companion::intent::LocalIntent::SwitchHdmi(n) => {
            crate::ipc_ram::send_abstract_ipc(&format!("HDMI:HDMI{}", n));
            (true, format!("hdmi:{}", n))
        }
        gaia_companion::intent::LocalIntent::ResumeLast => {
            let recents = crate::gaia_persist::load_recent_targets();
            if let Some((label, target)) = recents.first() {
                if target.starts_with("HDMI:") || target.starts_with("APP:") || target.starts_with("WAD:") {
                    crate::ipc_ram::send_abstract_ipc(target);
                } else {
                    crate::ipc_ram::send_abstract_ipc(&format!("APP:{}", target));
                }
                (true, format!("resume:{}", label.replace('"', "'")))
            } else {
                (false, "resume:empty".to_string())
            }
        }
        gaia_companion::intent::LocalIntent::LaunchApp(pkg) => {
            crate::ipc_ram::send_abstract_ipc(&format!("APP:{}", pkg));
            (true, format!("app:{}", pkg))
        }
        gaia_companion::intent::LocalIntent::LaunchCloudGaming(prov) => {
            crate::ipc_ram::send_abstract_ipc(&format!("CLOUD_GAME:{}", prov));
            crate::notif_toast::push("[CLOUD] Xbox Game Pass", crate::notif_toast::NotifKind::Success);
            (true, format!("cloud:{}", prov))
        }
        gaia_companion::intent::LocalIntent::Unknown => (false, "unknown".to_string()),
    };
    Response::json_ok(format!("{{\"ok\":{},\"action\":\"{}\"}}", ok, action))
}

pub fn handle_alarm(req: &Request) -> Response {
    let dec = req
        .query_param_decoded("time")
        .unwrap_or_else(|| "off".to_string());
    let ok = if dec.eq_ignore_ascii_case("off") {
        if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
            q.push_back("ALARM:OFF".to_string());
        }
        crate::notif_toast::push("Reveil annule", crate::notif_toast::NotifKind::Info);
        true
    } else if let Some((hh, mm)) = dec.split_once(':') {
        match (hh.parse::<u8>(), mm.parse::<u8>()) {
            (Ok(h), Ok(m)) if h < 24 && m < 60 => {
                if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                    q.push_back(format!("ALARM:{:02}:{:02}", h, m));
                }
                crate::notif_toast::push(
                    &format!("Reveil programme {:02}:{:02}", h, m),
                    crate::notif_toast::NotifKind::Success,
                );
                true
            }
            _ => false,
        }
    } else {
        false
    };
    Response::json_ok(format!("{{\"ok\":{},\"time\":\"{}\"}}", ok, dec.replace('"', "")))
}

pub fn handle_patina(
    req: &Request,
    peer_ip: IpAddr,
    stored_pin: Option<&str>,
    kiosk: bool,
) -> Response {
    let has_mut = req.query_param("open").is_some() || req.query_param("decay").is_some();
    if has_mut {
        if let Err(denied) = enforce_middlewares(req, RouteMeta::mutating_get(), peer_ip, stored_pin, kiosk) {
            return denied;
        }
        if let Some(idx) = req.query_param("open").and_then(|s| s.parse::<usize>().ok()) {
            crate::convars::record_patina_open(idx);
        } else if req.query_param("decay") == Some("1") {
            crate::convars::decay_patina_day();
        }
    }
    let w = crate::convars::patina_warmth_snapshot();
    let json = format!(
        "{{\"warmth\":[{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}]}}",
        w[0], w[1], w[2], w[3], w[4], w[5], w[6], w[7]
    );
    if has_mut {
        Response::json_ok(json)
    } else {
        Response::json_public_ro(json)
    }
}

pub fn handle_shader_validate(req: &Request) -> Response {
    let body = req.body_str_lossy();
    let stage = if req.query_param("stage") == Some("vertex") {
        gaia_core::shader_guard::ShaderStage::Vertex
    } else {
        gaia_core::shader_guard::ShaderStage::Fragment
    };
    match gaia_core::shader_guard::validate_shader_for_stage(&body, stage) {
        Ok(()) => Response::json_ok("{\"ok\":true}"),
        Err(reason) => Response::json(
            "400 Bad Request",
            format!("{{\"ok\":false,\"reason\":\"{:?}\"}}", reason),
        ),
    }
}

pub fn handle_display_calibration(
    req: &Request,
    peer_ip: IpAddr,
    stored_pin: Option<&str>,
    kiosk: bool,
) -> Response {
    let ov = req.query_param("overscan").and_then(|s| s.parse::<f32>().ok());
    let fs = req.query_param("font_scale").and_then(|s| s.parse::<f32>().ok());
    let mutating = ov.is_some() || fs.is_some();
    if mutating {
        if let Err(denied) = enforce_middlewares(req, RouteMeta::mutating_get(), peer_ip, stored_pin, kiosk) {
            return denied;
        }
        crate::convars::set_display_calibration(ov, fs);
    }
    let cal = crate::convars::get_display_calibration();
    let json = format!(
        "{{\"overscan_pct\":{:.2},\"font_scale\":{:.2},\"safe_inset\":{:.4}}}",
        cal.overscan_pct,
        cal.font_scale,
        crate::convars::get_overscan_inset()
    );
    if mutating {
        Response::json_ok(json)
    } else {
        Response::json_public_ro(json)
    }
}

pub fn handle_modules90_list() -> Response {
    Response::json_public_ro(crate::modules_90::modules_90_json())
}

pub fn handle_modules90_toggle(req: &Request) -> Response {
    let mut new_active = false;
    if let Some(id) = req.query_param("id").and_then(|v| v.parse::<u8>().ok()) {
        if (1..=90).contains(&id) {
            new_active = crate::modules_90::toggle_global_bit(id);
            crate::modules_90::REMOTE_MOD90_TOGGLE.store(id, Ordering::Relaxed);
        }
    }
    Response::json_ok(format!("{{\"ok\":true,\"active\":{}}}", new_active))
}

pub fn handle_wol(req: &Request) -> Response {
    let mac_path = crate::paths::WOL_MAC_PATH;
    let mut mac_str = std::fs::read_to_string(mac_path).unwrap_or_default();
    if let Some(raw) = req.query_param_decoded("mac") {
        let clean = raw.replace('-', ":");
        if clean.len() >= 11 {
            let _ = std::fs::write(mac_path, &clean);
            mac_str = clean;
        }
    }
    let parts: Vec<&str> = mac_str.trim().split(':').collect();
    let mut mac = [0xFFu8; 6];
    let mut valid = mac_str.trim().len() >= 11 && parts.len() == 6;
    if valid {
        for (slot, part) in mac.iter_mut().zip(parts.iter()) {
            match u8::from_str_radix(part, 16) {
                Ok(b) => *slot = b,
                Err(_) => {
                    valid = false;
                    break;
                }
            }
        }
    }
    let (ok, msg) = if valid {
        (
            crate::modules_90::send_wol_magic_packet(mac),
            format!("WOL envoyé ({})", mac_str.trim()),
        )
    } else {
        (false, "MAC manquant ou invalide (AA:BB:CC:DD:EE:FF)".to_string())
    };
    Response::json_ok(format!(
        "{{\"ok\":{},\"mac\":\"{}\",\"msg\":\"{}\"}}",
        ok,
        mac_str.trim(),
        msg
    ))
}

pub fn handle_wled_ip(
    req: &Request,
    peer_ip: IpAddr,
    stored_pin: Option<&str>,
    kiosk: bool,
) -> Response {
    let mut ok = true;
    let mut mutating = false;
    if let Some(raw) = req.query_param_decoded("ip") {
        mutating = true;
        if let Err(denied) = enforce_middlewares(req, RouteMeta::mutating_get(), peer_ip, stored_pin, kiosk) {
            return denied;
        }
        ok = crate::convars::set_wled_ip_str(&raw);
        if ok {
            crate::notif_toast::push(
                &format!("WLED IP : {}", crate::convars::get_wled_ip_str()),
                crate::notif_toast::NotifKind::Info,
            );
        }
    }
    let json = format!("{{\"ok\":{},\"ip\":\"{}\"}}", ok, crate::convars::get_wled_ip_str());
    if mutating {
        Response::json_ok(json)
    } else {
        Response::json_public_ro(json)
    }
}

pub fn handle_kbd(req: &Request) -> Response {
    let txt = req.query_param_decoded("text").unwrap_or_default();
    if !txt.is_empty() {
        crate::ipc_ram::send_abstract_ipc(&format!("KBD_TEXT:{}", txt));
    }
    Response::json_ok("{\"ok\":true,\"verified\":false,\"msg\":\"Texte transmis au clavier (non verifie)\"}")
}

pub fn handle_text_post(req: &Request) -> Response {
    let mut body = req.body_str_lossy().trim().to_string();
    if body.starts_with('{') {
        if let Some(t) = body.split("\"text\"").nth(1).and_then(|v| v.split('"').nth(1)) {
            body = t.to_string();
        }
    }
    let ok = !body.is_empty();
    if ok {
        crate::ipc_ram::send_abstract_ipc(&format!("KBD_TEXT:{}", body));
        crate::notif_toast::push("Texte recu depuis compagnon", crate::notif_toast::NotifKind::Info);
    }
    Response::json_ok(format!("{{\"ok\":{}}}", ok))
}

pub fn handle_touch_post(req: &Request) -> Response {
    let body = req.body_str_lossy();
    let src = if !body.is_empty() {
        body.as_ref()
    } else {
        req.query.as_str()
    };
    let parse_num = |key: &str| -> i32 {
        src.split(key)
            .nth(1)
            .and_then(|v| {
                v.trim_start_matches([':', '=', ' '])
                    .split(|c: char| !c.is_ascii_digit() && c != '-')
                    .next()
            })
            .and_then(|n| n.parse::<i32>().ok())
            .unwrap_or(0)
    };
    let dx = parse_num("dx");
    let dy = parse_num("dy");
    let click = parse_num("click");
    if click > 0 {
        REMOTE_PENDING_CMD.store(5, Ordering::Relaxed);
    } else {
        let ax = TOUCH_DX_ACCUM.fetch_add(dx, Ordering::Relaxed) + dx;
        let ay = TOUCH_DY_ACCUM.fetch_add(dy, Ordering::Relaxed) + dy;
        if ax.abs() >= 24 {
            TOUCH_DX_ACCUM.store(0, Ordering::Relaxed);
            REMOTE_PENDING_CMD.store(if ax < 0 { 1 } else { 2 }, Ordering::Relaxed);
        } else if ay.abs() >= 24 {
            TOUCH_DY_ACCUM.store(0, Ordering::Relaxed);
            REMOTE_PENDING_CMD.store(if ay < 0 { 3 } else { 4 }, Ordering::Relaxed);
        }
    }
    Response::json_ok("{\"ok\":true}")
}

pub fn handle_notify(req: &Request) -> Response {
    let msg = req.query_param_decoded("msg").unwrap_or_default();
    crate::notif_toast::push(&msg, crate::notif_toast::NotifKind::Info);
    Response::json_ok("{\"ok\":true}")
}

pub fn handle_recent() -> Response {
    Response::json_public_ro(crate::recent_targets::to_json())
}

pub fn handle_apps_installed() -> Response {
    Response::json_public_ro(crate::app_grid::installed_apps_json())
}

pub fn handle_watch_next() -> Response {
    let raw = std::fs::read_to_string(crate::paths::WATCH_NEXT_PATH).unwrap_or_default();
    let entries: Vec<String> = raw
        .lines()
        .take(6)
        .filter_map(|l| {
            let (t, u) = l.split_once('|')?;
            Some(format!(
                "{{\"title\":\"{}\",\"uri\":\"{}\"}}",
                t.trim().replace('"', "'"),
                u.trim().replace('"', "'")
            ))
        })
        .collect();
    Response::json_public_ro(format!("{{\"items\":[{}]}}", entries.join(",")))
}

pub fn handle_solar_sky() -> Response {
    Response::json_public_ro(crate::solar_globe::quebec_sky_json())
}

pub fn handle_city_get() -> Response {
    Response::json_public_ro(crate::city_config::city_json())
}

pub fn handle_city_set(req: &Request) -> Response {
    let name_d = req.query_param_decoded("name").unwrap_or_default();
    let lat = req.query_param("lat").unwrap_or("");
    let lon = req.query_param("lon").unwrap_or("");
    let tz_d = req.query_param_decoded("tz").unwrap_or_default();
    let email_d = req.query_param_decoded("email").unwrap_or_default();
    let status = match (lat.parse::<f32>(), lon.parse::<f32>()) {
        (Ok(a), Ok(b)) => crate::city_config::apply_city(&name_d, a, b, &tz_d, &email_d),
        _ => " coordonnees invalides",
    };
    Response::json_ok(format!("{{\"ok\":true,\"msg\":\"{}\"}}", status))
}

pub fn handle_prefs_get() -> Response {
    Response::json_public_ro(crate::prefs::prefs_json())
}

pub fn handle_module_prefs_get() -> Response {
    Response::json_public_ro(gaia_core::module_prefs::to_json())
}

pub fn handle_module_prefs_set(req: &Request) -> Response {
    gaia_core::module_prefs::update(|p| {
        if let Some(v) = req.query_param("unit") {
            p.temp_fahrenheit = v.eq_ignore_ascii_case("f");
        }
        if let Some(v) = req.query_param("wfx") {
            p.weather_fx_enabled = v != "0";
        }
        if let Some(v) = req.query_param("cal_mon") {
            p.week_starts_monday = v == "1";
        }
        if let Some(v) = req.query_param("cal_priv") {
            p.calendar_private_mode = v == "1";
        }
        if let Some(v) = req.query_param("clock24") {
            p.clock_24h = v != "0";
        }
        if let Some(n) = req.query_param("solar").and_then(|v| v.parse::<u8>().ok()) {
            p.solar_mode = gaia_core::module_prefs::SolarCycleMode::from_u8(n);
        }
        if let Some(v) = req.query_param("tz_off") {
            if v == "auto" {
                p.utc_offset_override = 127;
            } else if let Ok(n) = v.parse::<i8>() {
                if (-12..=14).contains(&n) {
                    p.utc_offset_override = n;
                }
            }
        }
        if let Some(n) = req
            .query_param("ss")
            .or_else(|| req.query_param("screensaver"))
            .and_then(|v| v.parse::<u8>().ok())
        {
            p.screensaver_mode = gaia_core::module_prefs::ScreensaverMode::from_u8(n);
        }
    });
    Response::json_ok(gaia_core::module_prefs::to_json())
}

pub fn handle_prefs_lang(req: &Request) -> Response {
    let lang = gaia_core::i18n::Lang::from_code(req.query_param("v").unwrap_or("fr"));
    crate::prefs::set_lang(lang);
    Response::json_ok(crate::prefs::prefs_json())
}

pub fn handle_prefs_hdmi(req: &Request) -> Response {
    let b = req.query_param("brand").unwrap_or("auto");
    crate::prefs::set_hdmi_brand(gaia_core::onboarding::HdmiBrand::from_code(b));
    Response::json_ok(crate::prefs::prefs_json())
}

pub fn handle_prefs_onboarding(req: &Request) -> Response {
    let act = req.query_param("action").unwrap_or("next");
    let _ = crate::prefs::handle_onboarding_action(act);
    Response::json_ok(crate::prefs::prefs_json())
}

pub fn handle_gemini_status() -> Response {
    let p = crate::paths::host_or_android_file("gemini_key.txt");
    let has_key = std::fs::read_to_string(p).is_ok_and(|s| !s.trim().is_empty());
    Response::json_ok(format!("{{\"ok\":true,\"cloud_key_configured\":{}}}", has_key))
}

pub fn handle_gemini_key(req: &Request) -> Response {
    let body = req.body_str_lossy();
    let trimmed = body.trim();
    let p = crate::paths::host_or_android_file("gemini_key.txt");
    let ok = if trimmed.is_empty() {
        let _ = std::fs::remove_file(p);
        true
    } else {
        std::fs::write(p, trimmed).is_ok()
    };
    Response::json_ok(format!("{{\"ok\":{}}}", ok))
}

pub fn handle_gemini_cmd(req: &Request) -> Response {
    let dec = req.query_param_decoded("q").unwrap_or_default();
    let msg = crate::automation_links::exec_gemini_voice_command(&dec);
    crate::notif_toast::push(&format!("Gemini : {}", msg), crate::notif_toast::NotifKind::Info);
    Response::json_ok(format!("{{\"ok\":true,\"msg\":\"{}\"}}", msg.replace('"', "'")))
}

pub fn handle_debloat_scan() -> Response {
    let apps = crate::jni_bridge::get_installed_apps_snapshot();
    let bloat: Vec<String> = apps
        .iter()
        .filter(|(_, p)| {
            let pl = p.to_ascii_lowercase();
            pl.contains("tcl.bi")
                || pl.contains("tcl.analytics")
                || pl.contains("partnercustomizer")
                || pl.contains("tcl.usercenter")
                || pl.contains("tcl.browser")
                || pl.contains("tcl.gamecenter")
        })
        .map(|(t, p)| {
            format!(
                "{{\"title\":\"{}\",\"pkg\":\"{}\"}}",
                t.replace('"', "'"),
                p.replace('"', "'")
            )
        })
        .collect();
    Response::json_ok(format!(
        "{{\"ok\":true,\"total_apps\":{},\"bloat_count\":{},\"bloat\":[{}]}}",
        apps.len(),
        bloat.len(),
        bloat.join(",")
    ))
}

pub fn handle_links_list() -> Response {
    Response::json_ok(crate::automation_links::links_json())
}

pub fn handle_links_set(req: &Request) -> Response {
    let trig = req
        .query_param("trigger")
        .and_then(|s| s.parse::<u8>().ok())
        .unwrap_or(0);
    let targets: Vec<u8> = req
        .query_param_decoded("targets")
        .unwrap_or_default()
        .split(',')
        .filter_map(|s| s.trim().parse::<u8>().ok())
        .collect();
    let ok = crate::automation_links::save_link_rule(trig, &targets);
    Response::json_ok(format!("{{\"ok\":{}}}", ok))
}

pub fn handle_scene_macro(req: &Request) -> Response {
    let sname = req.query_param("name").unwrap_or("standard");
    let msg = crate::automation_links::apply_scene_macro(sname);
    crate::notif_toast::push(msg, crate::notif_toast::NotifKind::Success);
    Response::json_ok(format!("{{\"ok\":true,\"msg\":\"{}\"}}", msg))
}

pub fn handle_i18n(req: &Request) -> Response {
    let lang = req
        .query_param("lang")
        .map(gaia_core::i18n::Lang::from_code)
        .unwrap_or_else(gaia_core::i18n::get_lang);
    Response::json_public_ro(gaia_core::i18n::web_dictionary_json(lang))
}

pub fn handle_diag_bundle() -> Response {
    let (temp_c, free_ram_mb) = crate::powervr_cache::read_tv_vitals();
    let vmrss_kb = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|st| crate::hardware::parse_proc_status_vmrss_kb(&st))
        .unwrap_or(0);
    let (fps, p99_ms) = crate::convars::read_frame_telemetry();
    let eco = gaia_core::stutter_guard::ECO_VRAM_AUTO.load(Ordering::Relaxed);
    let heals = gaia_core::stutter_guard::STUTTER_HEAL_COUNT.load(Ordering::Relaxed);
    let logs = crate::ring_log::export_logs_json();
    let hist = gaia_core::thermal_governor::global_telemetry_history_json(600);
    let abi = if cfg!(target_arch = "aarch64") { "arm64-v8a" } else { "armeabi-v7a" };
    Response::json_public_ro(gaia_core::diag_bundle::build_diag_bundle_json(
        env!("CARGO_PKG_VERSION"),
        abi,
        temp_c,
        free_ram_mb,
        vmrss_kb,
        fps,
        p99_ms,
        eco,
        heals,
        &logs,
        &hist,
    ))
}
