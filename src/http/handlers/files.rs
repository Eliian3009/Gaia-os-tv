//! Handlers typés : Local Drop, Upload streaming, ROMs, Saves, Store, Thèmes & Backup (`src/http/handlers/files.rs`).

use crate::http::request::Request;
use crate::http::response::Response;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

pub fn handle_drop(req: &Request) -> Response {
    let dec_name = req.query_param_decoded("name").unwrap_or_default();
    match gaia_companion::local_drop::classify_drop_filename(&dec_name) {
        Some((kind, clean_name))
            if kind != gaia_companion::local_drop::DropKind::Unsupported && !req.body.is_empty() =>
        {
            let lower = clean_name.to_ascii_lowercase();
            let is_jpeg = kind == gaia_companion::local_drop::DropKind::Image
                && (lower.ends_with(".jpg") || lower.ends_with(".jpeg"));
            let is_png = kind == gaia_companion::local_drop::DropKind::Image
                && lower.ends_with(".png");
            let exif_scrubbed = is_jpeg || is_png;
            let final_bytes = if is_jpeg {
                gaia_companion::local_drop::scrub_jpeg_exif(&req.body)
            } else if is_png {
                gaia_companion::local_drop::scrub_png_metadata(&req.body)
            } else {
                req.body.clone()
            };
            let dir = match kind {
                gaia_companion::local_drop::DropKind::WadOrRom => {
                    if lower.ends_with(".wad")
                        || lower.ends_with(".pk3")
                        || lower.ends_with(".deh")
                        || lower.ends_with(".bex")
                    {
                        crate::paths::ANDROID_WADS_DIR
                    } else {
                        "/sdcard/ROMs"
                    }
                }
                gaia_companion::local_drop::DropKind::Audio => "/sdcard/Music/GAIA",
                gaia_companion::local_drop::DropKind::Image => "/sdcard/Pictures/GAIA",
                gaia_companion::local_drop::DropKind::Apk => crate::paths::ANDROID_CACHE_APKS_DIR,
                gaia_companion::local_drop::DropKind::Unsupported => "/sdcard/Download",
            };
            let _ = std::fs::create_dir_all(dir);
            let dest = format!("{}/{}", dir, clean_name);
            match std::fs::write(&dest, &final_bytes) {
                Ok(()) => {
                    if kind == gaia_companion::local_drop::DropKind::Image {
                        if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                            q.push_back(format!("PREP_PHOTO:{}", dest));
                        }
                    }
                    Response::json_ok(format!(
                        "{{\"ok\":true,\"kind\":\"{:?}\",\"path\":\"{}\",\"exif_scrubbed\":{},\"bytes\":{}}}",
                        kind,
                        dest,
                        exif_scrubbed,
                        final_bytes.len()
                    ))
                }
                Err(e) => Response::json(
                    "500 Internal Server Error",
                    format!("{{\"ok\":false,\"error\":\"{}\"}}", e),
                ),
            }
        }
        _ => Response::json(
            "400 Bad Request",
            "{\"ok\":false,\"error\":\"invalid_or_unsupported\"}",
        ),
    }
}

/// Streaming direct vers disque par blocs de 32 Kio (zéro OOM sur TV 1 Go RAM).
pub fn handle_upload_streaming(req: &Request, s: &mut TcpStream) -> Response {
    let raw_name = req
        .query_param_decoded("name")
        .unwrap_or_else(|| "upload.bin".to_string())
        .replace(' ', "_");
    let safe_name: String = raw_name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("upload.bin")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
        .collect();

    let content_len = req
        .content_length()
        .max(req.body.len())
        .min(32 * 1024 * 1024);
    let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
    let ext = std::path::Path::new(&safe_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_photo = matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp");
    let allowed = is_photo
        || matches!(
            ext.as_str(),
            "wad" | "pk3" | "deh" | "bex" | "nes" | "sfc" | "smc" | "gba" | "gb" | "gbc" | "md" | "gen" | "zip" | "7z" | "m3u"
        );

    if !allowed || safe_name.is_empty() || content_len == 0 {
        return Response::json("400 Bad Request", "{\"ok\":false,\"err\":\"invalid_file\"}");
    }

    if req.body.len() < content_len && req.expects_100_continue() {
        let _ = s.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
    }

    let target_dir = if matches!(ext.as_str(), "wad" | "pk3" | "deh" | "bex") {
        crate::paths::ANDROID_WADS_DIR
    } else if is_photo {
        "/sdcard/Pictures/GAIA"
    } else {
        "/sdcard/ROMs"
    };
    let _ = std::fs::create_dir_all(target_dir);
    let dest = if is_photo {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        format!("{}/photo_{}.{}", target_dir, ts, ext)
    } else {
        format!("{}/{}", target_dir, safe_name)
    };

    let json = match std::fs::File::create(&dest) {
        Ok(f) => {
            let mut writer = std::io::BufWriter::with_capacity(32 * 1024, f);
            let first_len = req.body.len().min(content_len);
            let mut written = 0usize;
            let mut write_err = false;
            if first_len > 0 {
                if writer.write_all(&req.body[..first_len]).is_err() {
                    write_err = true;
                } else {
                    written += first_len;
                }
            }
            let mut chunk = [0u8; 32 * 1024];
            while !write_err && written < content_len {
                match s.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(k) => {
                        let need = (content_len - written).min(k);
                        if writer.write_all(&chunk[..need]).is_err() {
                            write_err = true;
                            break;
                        }
                        written += need;
                    }
                }
            }
            if !write_err && writer.flush().is_ok() && written > 0 {
                if is_photo {
                    if let Ok(rd) = std::fs::read_dir("/sdcard/Pictures/GAIA") {
                        let mut photos: Vec<_> = rd.flatten().filter(|e| e.path().is_file()).collect();
                        if photos.len() > 10 {
                            photos.sort_by_key(|e| e.metadata().and_then(|m| m.modified()).ok());
                            for old in photos.iter().take(photos.len() - 10) {
                                let _ = std::fs::remove_file(old.path());
                            }
                        }
                    }
                    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                        q.push_back(format!("PREP_PHOTO:{}", dest));
                    }
                    crate::notif_toast::push("[OK] Photo recue -> Cadre Photo", crate::notif_toast::NotifKind::Success);
                    crate::ipc_ram::send_abstract_ipc(&format!("PHOTO_FRAME:{}", dest));
                }
                format!("{{\"ok\":true,\"path\":\"{}\",\"bytes\":{}}}", dest, written)
            } else {
                let _ = std::fs::remove_file(&dest);
                "{\"ok\":false,\"err\":\"write_failed\"}".to_string()
            }
        }
        Err(_) => "{\"ok\":false,\"err\":\"write_failed\"}".to_string(),
    };

    Response::json_ok(json)
}

pub fn handle_roms() -> Response {
    Response::json_public_ro(crate::app_grid::roms_json())
}

/// Vérification OTA cryptographique (ZIP + AndroidManifest + SHA-256 + certificat) avant install (Lot 14.3).
pub fn handle_ota_verify(req: &Request) -> Response {
    let fname = req.query_param_decoded("name").unwrap_or_default();
    let expected = req
        .query_param("sha256")
        .map(|s| s.to_string())
        .unwrap_or_else(|| req.body_str_lossy().trim().to_string());
    let cert = req.query_param("cert");
    let base = std::path::Path::new(crate::paths::ANDROID_CACHE_APKS_DIR);
    let Ok(safe_path) = gaia_retro::save_states::resolve_safe_child_path(base, &fname) else {
        return Response::json("400 Bad Request", "{\"ok\":false,\"error\":\"invalid_filename\"}");
    };
    match gaia_core::ota_verify::verify_apk_file(&safe_path, &expected, cert) {
        Ok(digest) => Response::json_ok(format!(
            "{{\"ok\":true,\"verified\":true,\"sha256\":\"{}\"}}",
            digest
        )),
        Err(err) => Response::json(
            "400 Bad Request",
            format!("{{\"ok\":false,\"verified\":false,\"error\":\"{:?}\"}}", err),
        ),
    }
}

/// Studio Créateur WebRemote (`:8080/studio`, Lot 20.2) : bac à sable GLSL PowerVR + validateur `.gaiatheme`.
pub fn handle_studio_html() -> Response {
    let html = r##"<!doctype html><html><head><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1'><title>GAIA Studio Créateur</title><style>body{margin:0;background:#0b1018;color:#f1f5f9;font-family:system-ui,sans-serif;padding:18px;max-width:780px;margin-inline:auto}textarea{width:100%;min-height:130px;background:#111827;color:#e2e8f0;border:1px solid #334155;border-radius:10px;padding:10px;font-family:monospace;font-size:12px}button{background:#2563eb;color:#fff;border:none;padding:10px 14px;border-radius:10px;font-weight:700;cursor:pointer;margin:8px 8px 8px 0}pre{background:#0f172a;padding:12px;border-radius:10px;border:1px solid #1e293b;white-space:pre-wrap}</style></head><body><h2>🎨 GAIA-TV Studio Créateur (`.gaiatheme` &amp; GLSL SGX)</h2><p>Validez un manifeste de thème ou un shader fragment PowerVR (`0 discard`, `mediump`, `&lt;= 8 samplers`) en direct.</p><h4>Manifeste `.gaiatheme` JSON</h4><textarea id='mf'>{"id":"kyoto-zen","name":"Kyoto Zen","author":"GAIA","version":"1.0","accent_hex":"#38bdf8","bg_asset":"textures/bg.ktx2"}</textarea><button onclick='valTheme()'>✅ Valider Manifeste</button><h4>Shader Fragment GLSL ES 3.00</h4><textarea id='glsl'>#version 300 es
precision mediump float;
in vec2 v_uv;
out vec4 o_col;
void main(){ o_col = vec4(v_uv, 0.4, 1.0); }</textarea><button onclick='valShader()'>🧪 Valider Shader SGX</button><pre id='out'>Prêt.</pre><script>function valTheme(){fetch('/api/theme/validate',{method:'POST',body:document.getElementById('mf').value}).then(r=>r.json()).then(d=>document.getElementById('out').textContent=JSON.stringify(d,null,2));}function valShader(){fetch('/api/shader/validate',{method:'POST',body:document.getElementById('glsl').value}).then(r=>r.json()).then(d=>document.getElementById('out').textContent=JSON.stringify(d,null,2));}</script></body></html>"##;
    Response::html(html)
}

pub fn handle_theme_validate(req: &Request) -> Response {
    let body = req.body_str_lossy();
    match gaia_core::theme_pack::validate_theme_pack(&body, None) {
        Ok(m) => Response::json_ok(format!(
            "{{\"ok\":true,\"id\":\"{}\",\"name\":\"{}\",\"bg_asset\":\"{}\"}}",
            m.id.replace('"', ""),
            m.name.replace('"', ""),
            m.bg_asset.replace('"', "")
        )),
        Err(e) => Response::json(
            "400 Bad Request",
            format!("{{\"ok\":false,\"error\":\"{:?}\"}}", e),
        ),
    }
}

pub fn handle_vault_seal(req: &Request) -> Response {
    let pass = req.query_param("pass").unwrap_or("gaia-local");
    let body = req.body_str_lossy();
    if body.trim().is_empty() {
        return Response::json("400 Bad Request", "{\"ok\":false,\"error\":\"empty_payload\"}");
    }
    let sealed = gaia_core::vault_backup::seal_vault(&body, pass);
    Response::json_ok(format!("{{\"ok\":true,\"vault\":\"{}\"}}", sealed))
}

pub fn handle_saves() -> Response {
    let saves = gaia_retro::save_states::scan_default_retroarch_saves();
    Response::json_public_ro(gaia_retro::save_states::save_states_json(&saves))
}

pub fn handle_saves_thumb(req: &Request) -> Response {
    let dec_name = req.query_param_decoded("name").unwrap_or_default();
    if let Some(bytes) = gaia_retro::save_states::resolve_default_save_thumbnail(&dec_name)
        .and_then(|p| std::fs::read(p).ok())
    {
        Response::binary("200 OK", "image/png", bytes)
    } else {
        Response::json("404 Not Found", "{\"ok\":false,\"error\":\"thumbnail not found\"}")
    }
}

pub fn handle_freedoom() -> Response {
    let wad_dir = std::path::Path::new(crate::paths::ANDROID_WADS_DIR);
    Response::json_public_ro(gaia_retro::freedoom_pack::manifest_json_with_dir(wad_dir))
}

pub fn handle_freedoom_install(req: &Request) -> Response {
    let id = req.query_param("id").unwrap_or("freedoom1");
    let asset = gaia_retro::freedoom_pack::FREEDOOM_ASSETS
        .iter()
        .find(|a| a.id == id);
    let ok = if let Some(a) = asset {
        if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
            q.push_back(format!("DL_WAD:{}|{}", a.url, a.filename));
        }
        crate::notif_toast::push("Telechargement Freedoom...", crate::notif_toast::NotifKind::Info);
        true
    } else {
        false
    };
    Response::json_ok(format!("{{\"ok\":{}}}", ok))
}

pub fn handle_store_list() -> Response {
    let installed_txt = std::fs::read_to_string(crate::paths::INSTALLED_APPS_PATH).unwrap_or_default();
    let freedoom_ok = std::path::Path::new(crate::paths::WAD_FREEDOOM1).exists();
    let apps = [
        (
            "betterxcloud",
            "Better xCloud (Game Pass)",
            "CLOUD GAMING · OPEN",
            "Client Xbox Cloud Gaming 1080p60 Android TV",
            installed_txt.contains("betterxcloud"),
        ),
        (
            "smarttube",
            "SmartTube",
            "VIDÉO · OPEN SOURCE",
            "YouTube sans pub pour Android TV",
            installed_txt.contains("smarttube"),
        ),
        (
            "kodi",
            "Kodi 21 ARMv7",
            "MEDIA · OPEN SOURCE",
            "Media Center SMB/DLNA/IPTV",
            installed_txt.contains("xbmc.kodi"),
        ),
        (
            "vlc",
            "VLC Android",
            "LECTEUR · OPEN",
            "Lecteur vidéo universel 4K",
            installed_txt.contains("videolan.vlc"),
        ),
        (
            "moonlight",
            "Moonlight TV",
            "STREAM · OPEN",
            "Stream PC 4K 120Hz (Sunshine)",
            installed_txt.contains("limelight"),
        ),
        (
            "retroarch",
            "RetroArch 32-bit",
            "ÉMULATEUR · OPEN",
            "Multi-consoles Libretro ARMv7",
            installed_txt.contains("retroarch"),
        ),
        (
            "fdroid",
            "F-Droid Store",
            "STORE · OPEN SOURCE",
            "Catalogue complet d'apps libres",
            installed_txt.contains("fdroid"),
        ),
        (
            "freedoom",
            "Freedoom 1+2 WAD",
            "JEU · LIBRE (.WAD)",
            "FPS libre prêt dans GAIA DOOM",
            freedoom_ok,
        ),
    ];
    let mut json = String::with_capacity(1024);
    json.push('[');
    for (i, (id, name, cat, desc, inst)) in apps.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        json.push_str(&format!(
            "{{\"id\":\"{}\",\"name\":\"{}\",\"cat\":\"{}\",\"desc\":\"{}\",\"installed\":{}}}",
            id, name, cat, desc, inst
        ));
    }
    json.push(']');
    Response::json_public_ro(json)
}

pub fn handle_store_status() -> Response {
    let json = std::fs::read_to_string(crate::paths::STORE_STATUS_PATH)
        .unwrap_or_else(|_| "{\"id\":\"\",\"state\":\"idle\",\"pct\":0,\"msg\":\"\"}".to_string());
    Response::json_public_ro(json)
}

pub fn handle_store_dl(req: &Request) -> Response {
    let id = req.query_param("id").unwrap_or("");
    let spec = match id {
        "betterxcloud" => Some((
            "betterxcloud",
            "https://github.com/redphx/better-xcloud-android/releases/latest/download/better-xcloud-android.apk",
            "BetterXCloud.apk",
            "0",
        )),
        "smarttube" => Some((
            "smarttube",
            "https://github.com/yuliskov/SmartTube/releases/latest/download/SmartTube_stable.apk",
            "SmartTube.apk",
            "0",
        )),
        "kodi" => Some((
            "kodi",
            "https://mirrors.kodi.tv/releases/android/arm/kodi-21.1-Omega-armeabi-v7a.apk",
            "Kodi-ARMv7.apk",
            "0",
        )),
        "vlc" => Some((
            "vlc",
            "https://get.videolan.org/vlc-android/3.5.4/VLC-Android-3.5.4-armeabi-v7a.apk",
            "VLC-ARMv7.apk",
            "0",
        )),
        "moonlight" => Some((
            "moonlight",
            "https://github.com/moonlight-stream/moonlight-android/releases/latest/download/app-nonRoot-release.apk",
            "Moonlight.apk",
            "0",
        )),
        "retroarch" => Some((
            "retroarch",
            "https://buildbot.libretro.com/stable/1.19.1/android/RetroArch_ra32.apk",
            "RetroArch_ra32.apk",
            "0",
        )),
        "fdroid" => Some(("fdroid", "https://f-droid.org/F-Droid.apk", "F-Droid.apk", "0")),
        "freedoom" => Some((
            "freedoom",
            "https://github.com/freedoom/freedoom/releases/download/v0.13.0/freedoom-0.13.0.zip",
            "freedoom.zip",
            "1",
        )),
        _ => None,
    };
    if let Some((sid, url, fname, is_wad)) = spec {
        crate::ipc_ram::send_abstract_ipc(&format!("STORE_DL:{}|{}|{}|{}", sid, url, fname, is_wad));
        Response::json_ok(format!(
            "{{\"ok\":true,\"id\":\"{}\",\"msg\":\"Téléchargement démarré\"}}",
            sid
        ))
    } else {
        Response::json_ok("{\"ok\":false,\"msg\":\"App inconnue\"}")
    }
}

pub fn handle_launch_path(req: &Request) -> Response {
    let decoded = req.query_param_decoded("path").unwrap_or_default();
    let safe_prefix = decoded.starts_with("/sdcard/")
        || decoded.starts_with("/mnt/")
        || decoded.starts_with("/storage/")
        || decoded.starts_with(crate::paths::ANDROID_APP_ROOT_SLASH);
    let exists = safe_prefix
        && !decoded.contains("..")
        && !decoded.contains('\0')
        && std::fs::metadata(&decoded).map(|m| m.is_file()).unwrap_or(false);
    if !exists {
        return Response::json("404 Not Found", "{\"ok\":false,\"err\":\"not_found\"}");
    }
    if let Ok(mut guard) = crate::REMOTE_CUSTOM_ROM_PATH.lock() {
        *guard = Some(decoded);
    }
    Response::json_ok("{\"ok\":true}")
}

pub fn handle_screensaver_photos() -> Response {
    let mut photos: Vec<String> = Vec::new();
    for dir in ["/sdcard/Pictures/GAIA", crate::paths::ANDROID_PHOTOS_DIR] {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for ent in rd.flatten() {
                if photos.len() >= 32 {
                    break;
                }
                let name = ent.file_name().to_string_lossy().to_string();
                let low = name.to_ascii_lowercase();
                if (low.ends_with(".jpg") || low.ends_with(".jpeg") || low.ends_with(".png"))
                    && ent.path().is_file()
                {
                    photos.push(format!("\"{}\"", name.replace('"', "'")));
                }
            }
        }
    }
    Response::json_public_ro(format!("[{}]", photos.join(",")))
}

pub fn handle_themes_packs() -> Response {
    let active = crate::bento_renderer::get_diurnal_theme() as u32;
    let slate_ok = [
        "/sdcard/Android/data/org.gaiatv.gaia/files/assets/slate_v1_1280x720.raw_rgba",
        crate::paths::ASSET_SLATE_RAW,
    ]
    .iter()
    .any(|p| std::path::Path::new(p).is_file());
    let defs = [
        (0u32, "Mont Fuji", "diurnal"),
        (1u32, "Dan Da Dan", "diurnal_dandadan"),
        (2u32, "Dan Da Dan V2", "diurnal_dandadan_v2"),
    ];
    let mut packs = String::from("[");
    for (i, (id, name, dir_name)) in defs.iter().enumerate() {
        if i > 0 {
            packs.push(',');
        }
        let ext_dir = format!("/sdcard/Android/data/org.gaiatv.gaia/files/{}", dir_name);
        let int_dir = format!("{}/{}", crate::paths::files_dir(), dir_name);
        let (mut ktx, mut bytes) =
            crate::http_server::scan_theme_pack_count(std::path::Path::new(&ext_dir));
        if ktx == 0 {
            (ktx, bytes) = crate::http_server::scan_theme_pack_count(std::path::Path::new(&int_dir));
        }
        let mb = (bytes as f64) / (1024.0 * 1024.0);
        packs.push_str(&format!(
            "{{\"id\":{},\"name\":\"{}\",\"ktx\":{},\"mb\":{:.1}}}",
            id, name, ktx, mb
        ));
    }
    packs.push(']');
    Response::json_public_ro(format!(
        "{{\"active\":{},\"slate_ok\":{},\"packs\":{}}}",
        active, slate_ok, packs
    ))
}

pub fn handle_backup_export() -> Response {
    let cal = crate::convars::get_display_calibration();
    let kiosk = crate::convars::is_kiosk_mode();
    let theme = crate::bento_renderer::get_diurnal_theme() as u32;
    let city = crate::city_config::city_json();
    let prefs = crate::prefs::prefs_json();
    let tiles = crate::tile_config::to_json();
    let convars = crate::convars::convars_json();
    let json = format!(
        "{{\"ok\":true,\"version\":\"2.2.0\",\"theme\":{},\"kiosk\":{},\"calibration\":{{\"overscan_pct\":{:.2},\"font_scale\":{:.2},\"safe_inset\":{:.4}}},\"city\":{},\"prefs\":{},\"tiles\":{},\"convars\":{}}}",
        theme,
        kiosk,
        cal.overscan_pct,
        cal.font_scale,
        crate::convars::get_overscan_inset(),
        city,
        prefs,
        tiles,
        convars
    );
    Response::json_ok(json).with_header(
        "Content-Disposition",
        "attachment; filename=\"gaia_backup.json\"",
    )
}

pub fn handle_backup_import(req: &Request) -> Response {
    let body = req.body_str_lossy();
    let patch = crate::http_server::parse_backup_import_json(&body);
    let has_any = patch.theme.is_some()
        || patch.kiosk.is_some()
        || patch.overscan_pct.is_some()
        || patch.font_scale.is_some();
    if has_any {
        if let Some(t) = patch.theme {
            let dt = match t {
                1 => crate::bento_renderer::DiurnalTheme::DanDaDan,
                2 => crate::bento_renderer::DiurnalTheme::DanDaDanV2,
                _ => crate::bento_renderer::DiurnalTheme::MontFuji,
            };
            crate::bento_renderer::set_diurnal_theme(dt);
        }
        if patch.overscan_pct.is_some() || patch.font_scale.is_some() {
            crate::convars::set_display_calibration_internal(
                patch.overscan_pct,
                patch.font_scale,
                false,
            );
        }
        if let Some(k) = patch.kiosk {
            crate::convars::set_kiosk_mode_internal(k, false);
        }
        let _ = crate::gaia_persist::save_live_to_disk();
        crate::notif_toast::push("[OK] Configuration importée", crate::notif_toast::NotifKind::Success);
    }
    let json = if has_any {
        "{\"ok\":true,\"applied\":true}"
    } else {
        "{\"ok\":false,\"error\":\"aucun champ valide\"}"
    };
    Response::json_ok(json)
}

pub fn handle_usb_status() -> Response {
    let free_gb = crate::modules_90::free_storage_gb();
    let usb = crate::modules_90::detect_usb_mounts_summary();
    Response::json_public_ro(format!(
        "{{\"ok\":true,\"free_gb\":{:.2},\"usb\":\"{}\"}}",
        free_gb,
        usb.replace('"', "'")
    ))
}
