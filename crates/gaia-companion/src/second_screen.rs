use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread;

pub const QR_GRID_SIZE: usize = 21; // Version 1 QR Code (21x21 modules)

/// État partagé sans verrou lourd entre le thread rendu/UI et le serveur second écran
pub struct SecondScreenState {
    pub running: AtomicBool,
    pub port: u16,
    pub soc_temp_mc: AtomicU32,      // Température en milli-degrés °C
    pub audio_energy_bits: AtomicU32, // Énergie audio f32::to_bits()
    pub last_command: AtomicU32,      // Dernière action reçue (0 = aucune, 1 = next, 2 = prev, 3 = select, 4 = back)
    pub qr_modules: [u8; QR_GRID_SIZE * QR_GRID_SIZE], // 1 = module sombre, 0 = clair
}

impl SecondScreenState {
    pub fn new(port: u16, host_hint: &str) -> Self {
        let mut qr_modules = [0u8; QR_GRID_SIZE * QR_GRID_SIZE];
        Self::populate_finder_and_payload_pattern(&mut qr_modules, host_hint, port);
        Self {
            running: AtomicBool::new(false),
            port,
            soc_temp_mc: AtomicU32::new(46_000),
            audio_energy_bits: AtomicU32::new(0),
            last_command: AtomicU32::new(0),
            qr_modules,
        }
    }

    /// Dessine les 3 motifs de positionnement standard (7x7) + trame déterministe liée à l'adresse/port
    fn populate_finder_and_payload_pattern(grid: &mut [u8; QR_GRID_SIZE * QR_GRID_SIZE], hint: &str, port: u16) {
        let draw_finder = |g: &mut [u8], ox: usize, oy: usize| {
            for dy in 0..7 {
                for dx in 0..7 {
                    let is_border = dx == 0 || dx == 6 || dy == 0 || dy == 6;
                    let is_center = (2..=4).contains(&dx) && (2..=4).contains(&dy);
                    let x = ox + dx;
                    let y = oy + dy;
                    if x < QR_GRID_SIZE && y < QR_GRID_SIZE {
                        g[y * QR_GRID_SIZE + x] = if is_border || is_center { 1 } else { 0 };
                    }
                }
            }
        };

        draw_finder(grid, 0, 0);
        draw_finder(grid, QR_GRID_SIZE - 7, 0);
        draw_finder(grid, 0, QR_GRID_SIZE - 7);

        // Hash FNV-1a léger pour remplir la zone de données de manière déterministe
        let mut h: u32 = 0x811c_9dc5 ^ (port as u32);
        for &b in hint.as_bytes() {
            h ^= b as u32;
            h = h.wrapping_mul(0x0100_0193);
        }

        for y in 0..QR_GRID_SIZE {
            for x in 0..QR_GRID_SIZE {
                let in_tl = x < 8 && y < 8;
                let in_tr = x >= QR_GRID_SIZE - 8 && y < 8;
                let in_bl = x < 8 && y >= QR_GRID_SIZE - 8;
                if in_tl || in_tr || in_bl {
                    continue;
                }
                let bit_idx = (y * QR_GRID_SIZE + x) % 31;
                let bit = ((h.rotate_left(bit_idx as u32)) ^ ((x * 7 + y * 13) as u32)) & 1;
                grid[y * QR_GRID_SIZE + x] = bit as u8;
            }
        }
    }

    pub fn update_telemetry(&self, temp_c: f32, audio_energy: f32) {
        let mc = (temp_c.clamp(0.0, 125.0) * 1000.0) as u32;
        self.soc_temp_mc.store(mc, Ordering::Relaxed);
        self.audio_energy_bits.store(audio_energy.max(0.0).to_bits(), Ordering::Relaxed);
    }

    pub fn take_command(&self) -> u32 {
        self.last_command.swap(0, Ordering::AcqRel)
    }

    pub fn get_temp_celsius(&self) -> f32 {
        self.soc_temp_mc.load(Ordering::Relaxed) as f32 * 0.001
    }
}

/// Démarre un serveur HTTP minimal (état JSON + commandes /cmd?action=...) en arrière-plan
pub fn spawn_second_screen_server(state: Arc<SecondScreenState>) {
    if state.running.swap(true, Ordering::SeqCst) {
        return;
    }

    let bind_addr: SocketAddr = SocketAddr::from(([0, 0, 0, 0], state.port));
    thread::spawn(move || {
        let Ok(listener) = TcpListener::bind(bind_addr) else {
            state.running.store(false, Ordering::SeqCst);
            log::warn!("GAIA-2ND-SCREEN: Impossible d'écouter sur {}", bind_addr);
            return;
        };
        let _ = listener.set_nonblocking(false);
        log::info!("GAIA-2ND-SCREEN: Serveur actif sur http://0.0.0.0:{}", state.port);

        for stream in listener.incoming() {
            if !state.running.load(Ordering::Relaxed) {
                break;
            }
            let Ok(mut sock) = stream else { continue };
            let mut req_buf = [0u8; 512];
            let Ok(n) = sock.read(&mut req_buf) else { continue };
            let req_str = String::from_utf8_lossy(&req_buf[..n]);

            if req_str.contains("/cmd?action=next") {
                state.last_command.store(1, Ordering::Release);
            } else if req_str.contains("/cmd?action=prev") {
                state.last_command.store(2, Ordering::Release);
            } else if req_str.contains("/cmd?action=select") {
                state.last_command.store(3, Ordering::Release);
            } else if req_str.contains("/cmd?action=back") {
                state.last_command.store(4, Ordering::Release);
            }

            let temp_c = state.get_temp_celsius();
            let audio_e = f32::from_bits(state.audio_energy_bits.load(Ordering::Relaxed));
            let body = format!(
                "{{\"os\":\"GAIA-TV\",\"temp_c\":{:.1},\"audio_energy\":{:.3},\"port\":{}}}",
                temp_c, audio_e, state.port
            );
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = sock.write_all(resp.as_bytes());
        }
    });
}

/// Envoi UDP léger (< 64 octets) zéro-allocation vers un pair local / WLED / second écran
pub fn send_telemetry_udp(socket: &UdpSocket, target: SocketAddr, temp_c: f32, audio_energy: f32, seq: u8) {
    let mut pkt = [0u8; 16];
    pkt[0] = b'G';
    pkt[1] = b'2';
    pkt[2] = seq;
    let temp_u16 = (temp_c.clamp(0.0, 120.0) * 10.0) as u16;
    let audio_u8 = (audio_energy.clamp(0.0, 1.0) * 255.0) as u8;
    pkt[3..5].copy_from_slice(&temp_u16.to_le_bytes());
    pkt[5] = audio_u8;
    let _ = socket.send_to(&pkt, target);
}
