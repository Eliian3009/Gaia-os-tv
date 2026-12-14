//! GAIA-TV OS — Architecture HTTP `:8080` modulaire et typée (`src/http/`, Lot 9).
//! - `request`    : parsing orienté octets + lecture bornée `Content-Length`.
//! - `response`   : builder HTTP/1.1 (`ACAO: *` retiré des routes mutantes).
//! - `router`     : table `(Method, path)` + préfixes paramétrés (0 `contains`).
//! - `middleware` : Origin LAN, session 128 bits, rate-limit `429`, Mode Kiosque.
//! - `pool`       : pool borné de workers nommés réutilisés + arrêt propre.
//! - `handlers`   : handlers découpés par domaine + diffuseur SSE unique `gaia-sse`.

pub mod middleware;
pub mod pool;
pub mod request;
pub mod response;
pub mod router;

#[cfg(target_os = "android")]
pub mod handlers;

#[cfg(target_os = "android")]
mod server_android {
    use crate::http::handlers::{dispatch, DispatchOutcome};
    use crate::http::middleware::enforce_middlewares;
    use crate::http::pool::BoundedWorkerPool;
    use crate::http::request::Request;
    use crate::http::response::Response;
    use crate::http::router::global_router;
    use std::io::Write;
    use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream};
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::OnceLock;
    use std::time::Duration;

    const HTTP_WORKERS: usize = 6;
    const HTTP_QUEUE_CAP: usize = 18;
    static SERVER_RUNNING: AtomicBool = AtomicBool::new(false);
    static HTTP_POOL: OnceLock<BoundedWorkerPool<(TcpStream, String)>> = OnceLock::new();

    pub fn stop_http_server() {
        SERVER_RUNNING.store(false, Ordering::Release);
        if let Some(pool) = HTTP_POOL.get() {
            pool.shutdown();
        }
        gaia_companion::airplay::stop_airplay_server();
    }

    pub fn spawn_http_server(tv_ip: String) {
        if SERVER_RUNNING.swap(true, Ordering::AcqRel) {
            return;
        }
        // Migration automatique au démarrage d'un éventuel gaia_pin.txt en clair (Lot 8.2)
        let _ = gaia_core::auth_pin::load_or_migrate_pin_file(Path::new(crate::paths::PIN_FILE_PATH));

        crate::mdns_responder::spawn_mdns_responder(&tv_ip);
        let device_seed = std::fs::read_to_string(crate::paths::file_path("airplay_device_id.txt"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("gaia-tv-{}", tv_ip));
        let airplay_mac = gaia_companion::airplay::derive_airplay_mac(&device_seed);
        log::info!("GAIA-AIRPLAY: MAC dérivée d'ANDROID_ID = {}", airplay_mac);
        gaia_companion::airplay::spawn_airplay_server(airplay_mac, |ev| {
            match ev {
                gaia_companion::airplay::AirPlayEvent::Ready { port } => {
                    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                        q.push_back(format!("AIRPLAY_NSD:{}", port));
                    }
                }
                gaia_companion::airplay::AirPlayEvent::PlayVideo { url, .. } => {
                    crate::notif_toast::push("[TV] AirPlay : lecture video", crate::notif_toast::NotifKind::Info);
                    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                        q.push_back(format!("AIRPLAY_VIDEO:{}", url));
                    }
                }
                gaia_companion::airplay::AirPlayEvent::ShowPhoto { path } => {
                    crate::notif_toast::push("[OK] AirPlay : photo recue", crate::notif_toast::NotifKind::Info);
                    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                        q.push_back(format!("AIRPLAY_PHOTO:{}", path));
                    }
                }
                gaia_companion::airplay::AirPlayEvent::Rate(r) => {
                    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                        q.push_back(format!("AIRPLAY_RATE:{:.2}", r));
                    }
                }
                gaia_companion::airplay::AirPlayEvent::Seek(pos) => {
                    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                        q.push_back(format!("AIRPLAY_SEEK:{:.2}", pos));
                    }
                }
                gaia_companion::airplay::AirPlayEvent::Stop => {
                    if let Ok(mut q) = crate::PENDING_JAVA_CMDS.lock() {
                        q.push_back("AIRPLAY_STOP".to_string());
                    }
                }
                gaia_companion::airplay::AirPlayEvent::RaopPcm(bytes) => {
                    gaia_audio::raop_pcm::push_pcm16_be_stereo_44k1(&bytes);
                }
                gaia_companion::airplay::AirPlayEvent::RaopPcm16 {
                    samples,
                    sample_rate,
                    channels,
                } => {
                    gaia_audio::raop_pcm::push_pcm16_interleaved(&samples, sample_rate, channels);
                }
                gaia_companion::airplay::AirPlayEvent::RaopActive(live) => {
                    gaia_audio::raop_pcm::set_raop_stream_live(live);
                }
                gaia_companion::airplay::AirPlayEvent::RaopVolume(v) => {
                    gaia_audio::raop_pcm::set_raop_volume_linear(v);
                }
                gaia_companion::airplay::AirPlayEvent::RaopMeta { title, artist } => {
                    if !title.trim().is_empty() {
                        let msg = if artist.trim().is_empty() {
                            format!("[RAOP] {}", title.trim())
                        } else {
                            format!("[RAOP] {} - {}", artist.trim(), title.trim())
                        };
                        crate::notif_toast::push(&msg, crate::notif_toast::NotifKind::Info);
                    }
                }
                gaia_companion::airplay::AirPlayEvent::RaopFlush => {
                    gaia_audio::raop_pcm::clear_raop_buffer();
                }
            }
        });

        let pool = HTTP_POOL.get_or_init(|| {
            BoundedWorkerPool::new(
                "gaia-http",
                HTTP_WORKERS,
                HTTP_QUEUE_CAP,
                128 * 1024,
                |(stream, ip): (TcpStream, String)| {
                    handle_client_connection(stream, &ip);
                },
            )
        });

        let _ = std::thread::Builder::new()
            .name("gaia-http-accept".into())
            .stack_size(128 * 1024)
            .spawn(move || {
                let Ok(listener) = TcpListener::bind("0.0.0.0:8080") else {
                    SERVER_RUNNING.store(false, Ordering::Release);
                    return;
                };
                crate::vpn_tunnel::refresh_live_ip_async();
                for stream in listener.incoming().flatten() {
                    if !SERVER_RUNNING.load(Ordering::Acquire) {
                        break;
                    }
                    if let Err((mut busy_stream, _)) = pool.try_submit((stream, tv_ip.clone())) {
                        let _ = busy_stream.write_all(b"HTTP/1.1 503 Busy\r\nConnection: close\r\n\r\n");
                    }
                }
            });
    }

    fn handle_client_connection(mut s: TcpStream, tv_ip: &str) {
        let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
        let peer_ip = s
            .peer_addr()
            .map(|a| a.ip())
            .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));

        let router = global_router();
        let Some(req) = Request::read_from_stream(&mut s, |m, p| router.body_policy_for(m, p)) else {
            return;
        };

        crate::LAN_CLIENT_HITS.fetch_add(1, Ordering::Relaxed);
        crate::REAL_AUDIO_RMS_MILLI.store(650, Ordering::Relaxed);

        let Some(resolved) = router.resolve(req.method, &req.path) else {
            let _ = Response::json("404 Not Found", "{\"ok\":false,\"error\":\"not_found\"}")
                .write_to(&mut s);
            return;
        };

        let stored_pin = gaia_core::auth_pin::load_or_migrate_pin_file(Path::new(crate::paths::PIN_FILE_PATH));
        let kiosk_active = crate::convars::is_kiosk_mode();

        if let Err(denied_resp) = enforce_middlewares(
            &req,
            resolved.meta,
            peer_ip,
            stored_pin.as_deref(),
            kiosk_active,
        ) {
            let _ = denied_resp.write_to(&mut s);
            return;
        }

        let mut stream_opt = Some(s);
        match dispatch(
            resolved,
            &req,
            &mut stream_opt,
            peer_ip,
            tv_ip,
            stored_pin.as_deref(),
            kiosk_active,
        ) {
            DispatchOutcome::Respond(resp) => {
                if let Some(ref mut sock) = stream_opt {
                    let _ = resp.write_to(sock);
                }
            }
            DispatchOutcome::Hijacked => {}
        }
    }
}

#[cfg(target_os = "android")]
pub use server_android::{spawn_http_server, stop_http_server};
