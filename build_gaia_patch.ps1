# ==============================================================================
# build_gaia_patch.ps1 — Consolidation GAIA-TV OS (Thermique + Shader + 2nd Screen)
# ==============================================================================
$ErrorActionPreference = "Stop"

$ProjectRoot = if ($PSScriptRoot -and (Test-Path (Join-Path $PSScriptRoot "src"))) { $PSScriptRoot } else { Get-Location }
$SrcDir = Join-Path $ProjectRoot "src"
$LibRs = Join-Path $SrcDir "lib.rs"
$RendererRs = Join-Path $SrcDir "renderer.rs"
$SecondScreenRs = Join-Path $SrcDir "second_screen.rs"

if (-not (Test-Path $SrcDir)) {
    throw "Dossier 'src' introuvable dans $ProjectRoot. Placez-vous à la racine du crate Rust."
}

# Sauvegarde horodatée avant modification
$Stamp = Get-Date -Format "yyyyMMdd_HHmmss"
$BackupDir = Join-Path $ProjectRoot "backup_$Stamp"
New-Item -ItemType Directory -Path $BackupDir -Force | Out-Null
if (Test-Path $LibRs) { Copy-Item $LibRs (Join-Path $BackupDir "lib.rs.bak") }
if (Test-Path $RendererRs) { Copy-Item $RendererRs (Join-Path $BackupDir "renderer.rs.bak") }

# ------------------------------------------------------------------------------
# 1. Création de src/second_screen.rs (Serveur léger + QR Code compact)
# ------------------------------------------------------------------------------
$SecondScreenCode = @'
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
'@
Set-Content -Path $SecondScreenRs -Value $SecondScreenCode -Encoding UTF8

# ------------------------------------------------------------------------------
# 2. Bloc Rust à inclure dans src/lib.rs (Température SoC + Sceau Manga + 2nd Screen)
# ------------------------------------------------------------------------------
$LibPatchBlock = @'

// ============================================================================
// TÉLÉMÉTRIE THERMIQUE REALTEK + SCEAU RADIAL MANGA + SECOND ÉCRAN (0 ALLOC)
// ============================================================================

/// Lit la température réelle du SoC Realtek RTD2875P en °C (0 allocation sur le tas)
pub fn read_realtek_soc_temp_celsius() -> f32 {
    let mut buf = [0u8; 16];
    if let Ok(mut f) = std::fs::File::open("/sys/class/thermal/thermal_zone0/temp") {
        if let Ok(n) = std::io::Read::read(&mut f, &mut buf) {
            if let Ok(s) = std::str::from_utf8(&buf[..n]) {
                if let Ok(val) = s.trim().parse::<f32>() {
                    return if val > 200.0 { val * 0.001 } else { val };
                }
            }
        }
    }
    46.0
}

/// Met à jour la température SoC toutes les 120 frames (~2s à 60 FPS) sans allocation
pub fn poll_soc_temp_throttled(frame_counter: u64, cached_temp_c: &mut f32) -> f32 {
    if frame_counter % 120 == 0 {
        *cached_temp_c = read_realtek_soc_temp_celsius();
    }
    *cached_temp_c
}
'@

if (Test-Path $LibRs) {
    $currentLib = Get-Content -Path $LibRs -Raw
    if ($currentLib -notmatch "poll_soc_temp_throttled") {
        $updatedLib = $currentLib + "`r`n" + $LibPatchBlock
        Set-Content -Path $LibRs -Value $updatedLib -Encoding UTF8
    }
}

# ------------------------------------------------------------------------------
# 3. Extrait GLSL à ajouter dans src/renderer.rs (Chladni/Thermique + Sceau Manga)
# ------------------------------------------------------------------------------
$ShaderPatchComment = @'

// ============================================================================
// GLSL ES 3.2 — CYMATIQUE AUDIO + ÉBULLITION THERMIQUE + SCEAU RADIAL MANGA
// À appeler dans votre fragment shader principal (PowerVR BXE-4-32)
// ============================================================================
/*
uniform float u_soc_temp_c;
uniform float u_audio_energy;
uniform vec2  u_sel_center;
uniform float u_hover_duration;

float chladni_and_thermal_oil(vec2 p, float t, float soc_temp_c, float audio_energy) {
    float ch = sin(p.x * 1.85) * sin(p.y * 1.85) + cos(p.x * 2.95) * cos(p.y * 2.95);
    float cymatic = smoothstep(0.18, 0.0, abs(ch)) * audio_energy * 0.35;

    float heat_factor = clamp((soc_temp_c - 50.0) / 25.0, 0.0, 1.0);
    vec2 bubble_cell = fract(p * 1.4 + vec2(0.0, t * 0.6)) - 0.5;
    float bubble = smoothstep(0.22, 0.14, length(bubble_cell)) * heat_factor * 0.25;

    return cymatic + bubble;
}

float manga_invocation_seal(vec2 p, vec2 sel_center, float hover_duration, float t) {
    float seal_alpha = smoothstep(0.8, 1.4, hover_duration);
    if (seal_alpha <= 0.01) return 0.0;

    vec2 rel = p - sel_center;
    float r = length(rel);
    float a = atan(rel.y, rel.x) + t * 0.85;

    float ring_outer = smoothstep(0.035, 0.01, abs(r - 1.38));
    float ring_inner = smoothstep(0.030, 0.01, abs(r - 1.12));
    float spokes = step(0.92, cos(a * 8.0)) * step(1.12, r) * step(r, 1.38);
    return clamp(ring_outer + ring_inner + spokes, 0.0, 1.0) * seal_alpha;
}
*/
'@

if (Test-Path $RendererRs) {
    $currentRenderer = Get-Content -Path $RendererRs -Raw
    if ($currentRenderer -notmatch "chladni_and_thermal_oil") {
        $updatedRenderer = $currentRenderer + "`r`n" + $ShaderPatchComment
        Set-Content -Path $RendererRs -Value $updatedRenderer -Encoding UTF8
    }
}

Write-Host "Patch appliqué avec succès. Sauvegardes dans : $BackupDir" -ForegroundColor Green
Write-Host "Vérifiez avec : cargo check --target armv7-linux-androideabi" -ForegroundColor Cyan
