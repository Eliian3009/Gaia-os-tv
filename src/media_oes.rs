//! GAIA-TV OS — Lecteur Vidéo Matériel MediaCodec / SurfaceTexture OES & IPTV .M3U (C1, #5, #58, #7)
//! - Parseur .M3U zéro-allocation sur la pile (jusqu'à 16 chaînes locales/LAN)
//! - Shader GLSL ES 3.0 `samplerExternalOES` (0 `discard`) pour décodage matériel 4K zéro-copie


use std::sync::atomic::{AtomicBool, AtomicUsize};

pub static OES_VIDEO_ACTIVE: AtomicBool = AtomicBool::new(false);
pub static OES_CHANNEL_IDX: AtomicUsize = AtomicUsize::new(0);

pub const OES_EXTERNAL_FRAG: &str = r#"#version 300 es
#extension GL_OES_EGL_image_external_essl3 : require
precision mediump float;
uniform samplerExternalOES u_video_oes;
uniform float u_alpha;
in vec2 v_uv;
out vec4 o_col;
void main() {
    vec3 rgb = texture(u_video_oes, v_uv).rgb;
    o_col = vec4(rgb * u_alpha, u_alpha);
}
"#;

#[derive(Clone, Copy, Debug)]
pub struct IptvChannel {
    pub name: [u8; 32],
    pub name_len: u8,
    pub url: [u8; 96],
    pub url_len: u8,
}

impl Default for IptvChannel {
    fn default() -> Self {
        Self {
            name: [0; 32],
            name_len: 0,
            url: [0; 96],
            url_len: 0,
        }
    }
}

impl IptvChannel {
    pub fn name_str(&self) -> &str {
        core::str::from_utf8(&self.name[..self.name_len as usize]).unwrap_or("")
    }
    pub fn url_str(&self) -> &str {
        core::str::from_utf8(&self.url[..self.url_len as usize]).unwrap_or("")
    }
}

fn copy_trunc<const N: usize>(src: &str, dst: &mut [u8; N]) -> u8 {
    let b = src.as_bytes();
    let n = b.len().min(N);
    dst[..n].copy_from_slice(&b[..n]);
    n as u8
}

/// Parse une playlist `.M3U` sans allocation dans un tableau fixe de 16 chaînes.
pub fn parse_m3u_playlist(m3u: &str) -> ([IptvChannel; 16], usize) {
    let mut out = [IptvChannel::default(); 16];
    let mut count = 0usize;
    let mut pending_name: Option<&str> = None;

    for raw_line in m3u.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            pending_name = rest.split(',').nth(1).map(|s| s.trim());
        } else if !line.starts_with('#') {
            if count >= 16 {
                break;
            }
            let mut ch = IptvChannel::default();
            ch.name_len = copy_trunc(pending_name.unwrap_or("Chaîne LAN"), &mut ch.name);
            ch.url_len = copy_trunc(line, &mut ch.url);
            out[count] = ch;
            count += 1;
            pending_name = None;
        }
    }
    (out, count)
}

/// État de lecture du lecteur vidéo/IPTV OES intégré dans le canvas OpenGL (Lot 15.1).
#[derive(Clone, Debug)]
pub struct OesPlaybackState {
    pub active: bool,
    pub paused: bool,
    pub title: String,
    pub url: String,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub hud_visible_secs: f32,
    pub pip_mode: bool,
}

impl Default for OesPlaybackState {
    fn default() -> Self {
        Self {
            active: false,
            paused: false,
            title: String::new(),
            url: String::new(),
            position_ms: 0,
            duration_ms: 0,
            hud_visible_secs: 0.0,
            pip_mode: false,
        }
    }
}

impl OesPlaybackState {
    pub fn start(&mut self, title: &str, url: &str, duration_ms: u64, pip_mode: bool) {
        self.active = true;
        self.paused = false;
        self.title = title.to_string();
        self.url = url.to_string();
        self.position_ms = 0;
        self.duration_ms = duration_ms;
        self.hud_visible_secs = 4.0;
        self.pip_mode = pip_mode;
        OES_VIDEO_ACTIVE.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.paused = false;
        self.hud_visible_secs = 0.0;
        OES_VIDEO_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn toggle_pause(&mut self) {
        if self.active {
            self.paused = !self.paused;
            self.hud_visible_secs = 4.0;
        }
    }

    pub fn seek_relative_ms(&mut self, delta_ms: i64) {
        if !self.active {
            return;
        }
        let next = (self.position_ms as i128 + delta_ms as i128).max(0) as u64;
        self.position_ms = if self.duration_ms > 0 {
            next.min(self.duration_ms)
        } else {
            next
        };
        self.hud_visible_secs = 4.0;
    }

    pub fn tick(&mut self, dt_secs: f32) {
        if !self.active {
            return;
        }
        if !self.paused {
            let add_ms = (dt_secs.clamp(0.0, 0.25) * 1000.0) as u64;
            self.position_ms = self.position_ms.saturating_add(add_ms);
            if self.duration_ms > 0 && self.position_ms > self.duration_ms {
                self.position_ms = self.duration_ms;
            }
        }
        if self.hud_visible_secs > 0.0 {
            self.hud_visible_secs = (self.hud_visible_secs - dt_secs.max(0.0)).max(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_m3u_zero_alloc_parse_and_oes_shader() {
        let m3u = "#EXTM3U\n#EXTINF:-1,Radio-Canada HD\nhttp://192.168.2.10:8081/rc.ts\n#EXTINF:-1,Caméra Entrée\nrtsp://192.168.2.20/stream1\n";
        let (chs, n) = parse_m3u_playlist(m3u);
        assert_eq!(n, 2);
        assert_eq!(chs[0].name_str(), "Radio-Canada HD");
        assert_eq!(chs[0].url_str(), "http://192.168.2.10:8081/rc.ts");
        assert_eq!(chs[1].name_str(), "Caméra Entrée");
        assert!(OES_EXTERNAL_FRAG.contains("samplerExternalOES"));
        assert!(!OES_EXTERNAL_FRAG.contains("discard"));
    }

    #[test]
    fn test_oes_playback_state_seek_pause_and_hud_autohide() {
        let mut st = OesPlaybackState::default();
        st.start("Film 4K", "http://192.168.2.50/film.mp4", 60_000, false);
        assert!(st.active && !st.paused && st.hud_visible_secs > 3.5);
        st.seek_relative_ms(10_000);
        assert_eq!(st.position_ms, 10_000);
        st.seek_relative_ms(-15_000);
        assert_eq!(st.position_ms, 0);
        st.toggle_pause();
        assert!(st.paused);
        st.tick(5.0);
        assert_eq!(st.position_ms, 0);
        assert_eq!(st.hud_visible_secs, 0.0);
        st.stop();
        assert!(!st.active);
    }
}
