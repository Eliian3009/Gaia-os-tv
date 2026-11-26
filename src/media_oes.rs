//! GAIA-TV OS — Lecteur Vidéo Matériel MediaCodec / SurfaceTexture OES & IPTV .M3U (C1, #5, #58, #7)
//! - Parseur .M3U zéro-allocation sur la pile (jusqu'à 16 chaînes locales/LAN)
//! - Shader GLSL ES 3.0 `samplerExternalOES` (0 `discard`) pour décodage matériel 4K zéro-copie

#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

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
}
