//! GAIA-TV OS — Serveur Web Local :8080 (Télécommande Mobile & API JSON)
//! 100 % std::net (0 crate externe), lecture des commandes 0-alloc / lock-free à 60 FPS.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

/// Commandes encodées sur un u32 : [16 bits opcode | 16 bits argument]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteCommand {
    None,
    NavNext,
    NavPrev,
    NavSelect,
    NavBack,
    OpenSolarGlobe,
    OpenGameHub,
    LaunchDoom,
    SolarSetCountry(u16),
    SolarModeEarth,
    SolarModeSystem,
    SolarToggleIss,
    SolarTimeScale(u16),
    SetQualityFluid,
    SetQualityDetailed,
    ToggleNightMode,
    SetVolume(u16),
    NavUp,
    NavDown,
    NavLeft,
    NavRight,
    SolarCycle24h,
    OpenChalkboard,
    OpenModules90,
}

impl RemoteCommand {
    #[inline]
    pub fn encode(self) -> u32 {
        match self {
            Self::None => 0,
            Self::NavNext => 1 << 16,
            Self::NavPrev => 2 << 16,
            Self::NavSelect => 3 << 16,
            Self::NavBack => 4 << 16,
            Self::OpenSolarGlobe => 5 << 16,
            Self::OpenGameHub => 6 << 16,
            Self::LaunchDoom => 7 << 16,
            Self::SolarSetCountry(idx) => (8 << 16) | (idx as u32),
            Self::SolarModeEarth => 9 << 16,
            Self::SolarModeSystem => 10 << 16,
            Self::SolarToggleIss => 11 << 16,
            Self::SolarTimeScale(spd) => (12 << 16) | (spd as u32),
            Self::SetQualityFluid => 13 << 16,
            Self::SetQualityDetailed => 14 << 16,
            Self::ToggleNightMode => 15 << 16,
            Self::SetVolume(pct) => (16 << 16) | (pct.min(100) as u32),
            Self::NavUp => 17 << 16,
            Self::NavDown => 18 << 16,
            Self::NavLeft => 19 << 16,
            Self::NavRight => 20 << 16,
            Self::SolarCycle24h => 21 << 16,
            Self::OpenChalkboard => 22 << 16,
            Self::OpenModules90 => 23 << 16,
        }
    }

    #[inline]
    pub fn decode(raw: u32) -> Self {
        let op = raw >> 16;
        let arg = (raw & 0xFFFF) as u16;
        match op {
            1 => Self::NavNext,
            2 => Self::NavPrev,
            3 => Self::NavSelect,
            4 => Self::NavBack,
            5 => Self::OpenSolarGlobe,
            6 => Self::OpenGameHub,
            7 => Self::LaunchDoom,
            8 => Self::SolarSetCountry(arg),
            9 => Self::SolarModeEarth,
            10 => Self::SolarModeSystem,
            11 => Self::SolarToggleIss,
            12 => Self::SolarTimeScale(arg),
            13 => Self::SetQualityFluid,
            14 => Self::SetQualityDetailed,
            15 => Self::ToggleNightMode,
            16 => Self::SetVolume(arg),
            17 => Self::NavUp,
            18 => Self::NavDown,
            19 => Self::NavLeft,
            20 => Self::NavRight,
            21 => Self::SolarCycle24h,
            22 => Self::OpenChalkboard,
            23 => Self::OpenModules90,
            _ => Self::None,
        }
    }
}

pub struct WebRemoteState {
    pub port: u16,
    running: AtomicBool,
    pending_cmd: AtomicU32,
    soc_temp_mc: AtomicU32,
    ram_avail_mb: AtomicU32,
    active_country: AtomicU32,
}

impl WebRemoteState {
    pub fn new(port: u16) -> Arc<Self> {
        Arc::new(Self {
            port,
            running: AtomicBool::new(false),
            pending_cmd: AtomicU32::new(0),
            soc_temp_mc: AtomicU32::new(45_000),
            ram_avail_mb: AtomicU32::new(450),
            active_country: AtomicU32::new(0),
        })
    }

    /// Appelé dans le thread 60 FPS (0 allocation, 0 verrou)
    #[inline]
    pub fn take_command(&self) -> RemoteCommand {
        let raw = self.pending_cmd.swap(0, Ordering::AcqRel);
        RemoteCommand::decode(raw)
    }

    /// Met à jour la télémétrie exposée sur /status (sans allocation)
    #[inline]
    pub fn publish_vitals(&self, temp_c: f32, ram_mb: u32, country_idx: usize) {
        self.soc_temp_mc.store((temp_c.clamp(0.0, 125.0) * 1000.0) as u32, Ordering::Relaxed);
        self.ram_avail_mb.store(ram_mb, Ordering::Relaxed);
        self.active_country.store(country_idx as u32, Ordering::Relaxed);
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn start_server(self: &Arc<Self>) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let st = Arc::clone(self);
        std::thread::Builder::new()
            .name("gaia-web-remote".into())
            .spawn(move || {
                use std::io::{Read, Write};
                let listener = match std::net::TcpListener::bind(("0.0.0.0", st.port)) {
                    Ok(l) => l,
                    Err(e) => {
                        log::warn!("GAIA-WEB-REMOTE: Impossible de lier le port {} ({})", st.port, e);
                        st.running.store(false, Ordering::SeqCst);
                        return;
                    }
                };
                let _ = listener.set_nonblocking(false);
                log::info!("GAIA-WEB-REMOTE: Télécommande HTTP active sur http://0.0.0.0:{}", st.port);
                while st.running.load(Ordering::Relaxed) {
                    if let Ok((mut stream, _)) = listener.accept() {
                        let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(500)));
                        let mut buf = [0u8; 1024];
                        let n = stream.read(&mut buf).unwrap_or(0);
                        let req = core::str::from_utf8(&buf[..n]).unwrap_or("");
                        if req.starts_with("GET /status") {
                            let temp = st.soc_temp_mc.load(Ordering::Relaxed) as f32 / 1000.0;
                            let ram = st.ram_avail_mb.load(Ordering::Relaxed);
                            let body = format!("{{\"ok\":true,\"temp_c\":{:.1},\"ram_mb\":{}}}", temp, ram);
                            let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
                            let _ = stream.write_all(resp.as_bytes());
                        } else if req.starts_with("GET /cmd?") {
                            let cmd = if req.contains("op=up") { RemoteCommand::NavUp }
                                else if req.contains("op=down") { RemoteCommand::NavDown }
                                else if req.contains("op=left") { RemoteCommand::NavLeft }
                                else if req.contains("op=right") { RemoteCommand::NavRight }
                                else if req.contains("op=next") { RemoteCommand::NavNext }
                                else if req.contains("op=prev") { RemoteCommand::NavPrev }
                                else if req.contains("op=select") { RemoteCommand::NavSelect }
                                else if req.contains("op=back") { RemoteCommand::NavBack }
                                else if req.contains("op=cycle") { RemoteCommand::SolarCycle24h }
                                else if req.contains("op=chalk") { RemoteCommand::OpenChalkboard }
                                else if req.contains("op=m90") { RemoteCommand::OpenModules90 }
                                else if req.contains("op=globe") { RemoteCommand::OpenSolarGlobe }
                                else if req.contains("op=games") { RemoteCommand::OpenGameHub }
                                else { RemoteCommand::None };
                            if cmd != RemoteCommand::None {
                                st.pending_cmd.store(cmd.encode(), Ordering::Release);
                            }
                            let body = "{\"ok\":true}";
                            let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
                            let _ = stream.write_all(resp.as_bytes());
                        } else {
                            let html = "<!doctype html><html><head><meta name='viewport' content='width=device-width,initial-scale=1,maximum-scale=1,user-scalable=no'><title>GAIA-TV Remote</title><style>body{margin:0;background:#080c14;color:#eef4ff;font-family:system-ui,sans-serif;display:flex;flex-direction:column;align-items:center;justify-content:center;min-height:100vh;gap:14px}h2{margin:0 0 6px;font-weight:600;letter-spacing:1px}.pad{display:grid;grid-template-columns:repeat(3,78px);gap:10px}.b{height:64px;border-radius:16px;border:1px solid rgba(255,255,255,.16);background:rgba(255,255,255,.08);color:#fff;font-size:20px;font-weight:600;cursor:pointer}.b:active{background:rgba(90,170,255,.35)}.ok{background:rgba(60,145,255,.32);border-color:rgba(120,190,255,.55)}.row{display:flex;gap:10px;flex-wrap:wrap;justify-content:center;max-width:290px}.pill{padding:12px 16px;border-radius:14px;border:1px solid rgba(255,255,255,.14);background:rgba(255,255,255,.07);color:#dce8ff;font-size:14px;font-weight:600}</style></head><body><h2>GAIA-TV OS</h2><div class='pad'><div></div><button class='b' onclick=\"c('up')\">▲</button><div></div><button class='b' onclick=\"c('left')\">◄</button><button class='b ok' onclick=\"c('select')\">OK</button><button class='b' onclick=\"c('right')\">►</button><div></div><button class='b' onclick=\"c('down')\">▼</button><div></div></div><div class='row'><button class='pill' onclick=\"c('back')\">↩ Retour</button><button class='pill' onclick=\"c('cycle')\">☀ Cycle 24h</button><button class='pill' onclick=\"c('chalk')\">📰 Télémétrie</button><button class='pill' onclick=\"c('globe')\">🌍 Globe 3D</button><button class='pill' onclick=\"c('m90')\">🧩 90 Modules</button></div><script>function c(op){fetch('/cmd?op='+op)}</script></body></html>";
                            let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", html.len(), html);
                            let _ = stream.write_all(resp.as_bytes());
                        }
                    }
                }
            })
            .ok();
    }
}
