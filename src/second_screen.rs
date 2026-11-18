//! GAIA-TV OS — Serveur second écran (smartphone) sur le port 8080.
//! HTTP minimal en Rust std PUR (zéro crate réseau, conforme TRUST=0).
//! - GET  /        → page radar HTML (auto-rafraîchissement 500 ms)
//! - GET  /radar   → JSON état joueur {x, z, yaw}
//! - POST /upload  → dépôt d'un .WAD (max 64 Mo, whitelist .wad/.WAD)
//! Bind 0.0.0.0:8080. Thread unique, non-bloquant pour la boucle de rendu.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub static SERVER_RUNNING: AtomicBool = AtomicBool::new(false);

/// Publie la position du joueur depuis la boucle de rendu (3 stores relaxés).
pub fn publish_player(x: f32, z: f32, yaw: f32) {
    crate::GAIA_PLAYER_X.store((x * 1000.0) as i32, Ordering::Relaxed);
    crate::GAIA_PLAYER_Z.store((z * 1000.0) as i32, Ordering::Relaxed);
    crate::GAIA_PLAYER_YAW.store((yaw * 1000.0) as i32, Ordering::Relaxed);
}

const MAX_WAD: usize = 64 * 1024 * 1024;
const WAD_DIR: &str = "/sdcard/Android/data/org.gaiatv.gaia/files/wads";

/// Démarre le serveur (à appeler au lancement, thread dédié).
pub fn start() -> std::io::Result<()> {
    let listener = TcpListener::bind("0.0.0.0:8080")?;
    listener.set_nonblocking(true)?;
    SERVER_RUNNING.store(true, Ordering::Release);
    log::info!("GAIA-SECOND-SCREEN : serveur actif sur 0.0.0.0:8080");

    let running = Arc::new(SERVER_RUNNING.load(Ordering::Acquire));
    while SERVER_RUNNING.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, addr)) => {
                log::info!("GAIA-SECOND-SCREEN : connexion {}", addr);
                if let Err(e) = handle_client(stream) {
                    log::warn!("GAIA-SECOND-SCREEN : erreur client : {}", e);
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(e) => { log::warn!("GAIA-SECOND-SCREEN : accept : {}", e); }
        }
    }
    let _ = running;
    Ok(())
}

pub fn stop() { SERVER_RUNNING.store(false, Ordering::Release); }

fn handle_client(mut stream: TcpStream) -> std::io::Result<()> {
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf)?;
    if n == 0 { return Ok(()); }
    let req = String::from_utf8_lossy(&buf[..n]);

    if req.starts_with("GET /radar") {
        let x = crate::GAIA_PLAYER_X.load(Ordering::Relaxed) as f32 / 1000.0;
        let z = crate::GAIA_PLAYER_Z.load(Ordering::Relaxed) as f32 / 1000.0;
        let yaw = crate::GAIA_PLAYER_YAW.load(Ordering::Relaxed) as f32 / 1000.0;
        let body = format!("{{\"x\":{:.2},\"z\":{:.2},\"yaw\":{:.3},\"fps\":35}}", x, z, yaw);
        respond(&mut stream, 200, "application/json", body.as_bytes())?;
    } else if req.starts_with("POST /upload") {
        handle_upload(&mut stream, &req, &buf[..n])?;
    } else {
        let html = RADAR_PAGE.as_bytes();
        respond(&mut stream, 200, "text/html; charset=utf-8", html)?;
    }
    Ok(())
}

fn handle_upload(stream: &mut TcpStream, req: &str, first: &[u8]) -> std::io::Result<()> {
    // Parse Content-Length (entête insensible à la casse, robuste aux CRLF).
    let len = req.lines().find_map(|l| {
        let lower = l.to_ascii_lowercase();
        if lower.starts_with("content-length:") {
            l.split(':').nth(1).and_then(|v| v.trim().parse::<usize>().ok())
        } else { None }
    }).unwrap_or(0);

    if len == 0 || len > MAX_WAD {
        let msg = if len > MAX_WAD { "WAD trop volumineux (max 64 Mo)" } else { "Content-Length manquant" };
        respond(stream, 400, "text/plain", msg.as_bytes())?;
        return Ok(());
    }

    // Whitelist extension .wad (TRUST=0 : pas d'écriture arbitraire).
    let name_hint = req.lines().find(|l| l.to_ascii_lowercase().contains("x-filename:"))
        .and_then(|l| l.split(':').nth(1)).map(|s| s.trim()).unwrap_or("upload.wad");
    if !name_hint.to_ascii_lowercase().ends_with(".wad") {
        respond(stream, 400, "text/plain", b"Extension .wad requise")?;
        return Ok(());
    }
    let safe_name: String = name_hint.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
        .collect();
    if safe_name.is_empty() || safe_name.contains("..") {
        respond(stream, 400, "text/plain", b"Nom invalide")?;
        return Ok(());
    }

    // Corps : déjà reçu en partie dans `first`, suite via stream.
    let header_end = find_subsequence(first, b"\r\n\r\n").map(|p| p + 4).unwrap_or(0);
    let mut payload = Vec::with_capacity(len.min(MAX_WAD));
    if header_end < first.len() { payload.extend_from_slice(&first[header_end..]); }
    while payload.len() < len {
        let mut chunk = [0u8; 8192];
        let got = stream.read(&mut chunk)?;
        if got == 0 { break; }
        payload.extend_from_slice(&chunk[..got]);
    }
    if payload.len() != len {
        respond(stream, 400, "text/plain", b"Corps incomplet")?;
        return Ok(());
    }

    #[cfg(target_os = "android")]
    {
        let path = format!("{}/{}", WAD_DIR, safe_name);
        match std::fs::write(&path, &payload) {
            Ok(_) => respond(stream, 200, "text/plain", format!("OK {}\n{} octets", safe_name, payload.len()).as_bytes())?,
            Err(e) => respond(stream, 500, "text/plain", format!("Ecriture refusee: {}", e).as_bytes())?,
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        // Sur PC : on ne écrit pas (test uniquement).
        respond(stream, 200, "text/plain", format!("MODE TEST - {} octets recus (nom: {})", payload.len(), safe_name).as_bytes())?;
    }
    Ok(())
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn respond(stream: &mut TcpStream, code: u16, content_type: &str, body: &[u8]) -> std::io::Result<()> {
    let reason = if code == 200 { "OK" } else if code == 400 { "Bad Request" } else { "Internal Server Error" };
    let header = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
        code, reason, content_type, body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

const RADAR_PAGE: &str = r#"<!DOCTYPE html><html lang="fr"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>GAIA-TV — Second Écran</title>
<style>
body{background:#0d0d0d;color:#e8c98a;font-family:monospace;margin:0;padding:16px}
h1{font-size:18px;color:#ff8c42}
#radar{width:100%;height:340px;background:#141414;border:2px solid #8a6a3a;border-radius:8px}
pre{color:#c9b48a;font-size:12px}
input,button{background:#1a1a1a;color:#e8c98a;border:1px solid #8a6a3a;padding:8px}
</style></head><body>
<h1>🛰️ GAIA-TV — Radar</h1>
<canvas id="radar" width="600" height="340"></canvas>
<pre id="status">Connexion…</pre>
<hr>
<b>Déposer un WAD</b><br>
<input type="file" id="wad" accept=".wad"> <button onclick="upload()">Envoyer</button>
<pre id="up"> </pre>
<script>
const cv=document.getElementById('radar'),ctx=cv.getContext('2d');
async function tick(){
  try{
    const r=await fetch('/radar'); const d=await r.json();
    document.getElementById('status').textContent='x='+d.x+' z='+d.z+' yaw='+d.yaw+' fps='+d.fps;
    ctx.clearRect(0,0,cv.width,cv.height);
    // Corridor: x∈[-1.3,1.3], z∈[-14,5]
    const sx=x=>cv.width/2+x*90, sy=z=>cv.height/2-z*11;
    ctx.strokeStyle='#8a6a3a';ctx.lineWidth=2;
    ctx.strokeRect(sx(-1.3),sy(5),sx(1.3)-sx(-1.3),sy(-14)-sy(5));
    // Portes 101-106
    ctx.fillStyle='#5a4a2a';
    [1.5,-3.5,-8.5].forEach(z=>{ctx.fillRect(sx(-1.3),sy(z)-3,8,6);ctx.fillRect(sx(1.3)-8,sy(z)-3,8,6)});
    // Ascenseur
    ctx.fillStyle='#b8863a';ctx.fillRect(sx(-0.92),sy(6.8),sx(0.92)-sx(-0.92),8);
    // Joueur + direction
    ctx.fillStyle='#ff4422';ctx.beginPath();ctx.arc(sx(d.x),sy(d.z),5,0,7);ctx.fill();
    ctx.strokeStyle='#ff4422';ctx.beginPath();ctx.moveTo(sx(d.x),sy(d.z));
    ctx.lineTo(sx(d.x)+Math.sin(d.yaw)*28,sy(d.z)-Math.cos(d.yaw)*28);ctx.stroke();
  }catch(e){document.getElementById('status').textContent='Erreur: '+e}
  setTimeout(tick,500);
}
async function upload(){
  const f=document.getElementById('wad').files[0]; if(!f)return;
  const r=await fetch('/upload',{method:'POST',headers:{'X-Filename':f.name},body:f});
  document.getElementById('up').textContent=await r.text();
}
tick();
</script></body></html>"#;
