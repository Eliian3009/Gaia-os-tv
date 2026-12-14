//! GAIA-TV OS — Cache Binaire Shaders PowerVR (GL ES 3.2) & Mode RAM-Only Lock
//! Réduit le démarrage à froid sous 1 ms et protège la mémoire flash eMMC.

use glow::HasContext;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

static RAM_ONLY_LOCK: AtomicBool = AtomicBool::new(false);
static BINARY_CACHE_CAP: AtomicU8 = AtomicU8::new(0); // 0=inconnu, 1=supporte, 2=fallback standard

pub unsafe fn detect_binary_cache_support(gl: &glow::Context) -> bool {
    let cur = BINARY_CACHE_CAP.load(Ordering::Relaxed);
    if cur != 0 {
        return cur == 1;
    }
    let n = gl.get_parameter_i32(glow::NUM_PROGRAM_BINARY_FORMATS);
    let ok = n > 0;
    BINARY_CACHE_CAP.store(if ok { 1 } else { 2 }, Ordering::Relaxed);
    log::info!("GAIA-GPU-CAP : NUM_PROGRAM_BINARY_FORMATS={} (binary_cache={})", n, ok);
    ok
}

pub fn set_ram_only_lock(enabled: bool) {
    RAM_ONLY_LOCK.store(enabled, Ordering::SeqCst);
    log::info!("GAIA-FLASH : Mode RAM-Only Lock = {}", enabled);
}

#[inline]
pub fn is_ram_only_lock() -> bool {
    RAM_ONLY_LOCK.load(Ordering::Relaxed)
}

#[inline]
fn fnv1a_hash(a: &str, b: &str, renderer: &str, version: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &byte in a
        .as_bytes()
        .iter()
        .chain(b"|".iter())
        .chain(b.as_bytes().iter())
        .chain(b"|".iter())
        .chain(renderer.as_bytes().iter())
        .chain(b"|".iter())
        .chain(version.as_bytes().iter())
    {
        h = (h ^ (byte as u64)).wrapping_mul(0x100000001b3);
    }
    h
}

/// Charge un programme shader depuis son binaire PowerVR en cache, ou le compile et le met en cache.
pub unsafe fn load_or_compile_cached_program(
    gl: &glow::Context,
    cache_name: &str,
    vs_src: &str,
    fs_src: &str,
) -> glow::Program {
    let cache_dir = if cfg!(target_os = "android") {
        crate::paths::ANDROID_SHADER_CACHE_DIR
    } else {
        "shader_cache"
    };
    let gl_renderer = gl.get_parameter_string(glow::RENDERER);
    let gl_version = gl.get_parameter_string(glow::VERSION);
    let hash = fnv1a_hash(vs_src, fs_src, &gl_renderer, &gl_version);
    let cache_path = format!("{}/{}_{:016x}.bin", cache_dir, cache_name, hash);

    let bin_supported = detect_binary_cache_support(gl);

    // 1. Tentative de chargement direct du binaire GPU (< 1 ms) si supporte
    if bin_supported {
        if let Ok(raw) = fs::read(&cache_path) {
            if raw.len() > 4 {
                let format = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
                let buffer = raw[4..].to_vec();
                if let Ok(prog) = gl.create_program() {
                    let pb = glow::ProgramBinary { format, buffer };
                    gl.program_binary(prog, &pb);
                    if gl.get_program_link_status(prog) {
                        log::info!("GAIA-SHADER-CACHE : '{}' chargé depuis binaire ({} o)", cache_name, pb.buffer.len());
                        return prog;
                    }
                    gl.delete_program(prog);
                }
            }
        }
    }

    // 2. Compilation standard GLSL ES 3.2
    let try_compile = |src: &str, ty: u32, name: &str| -> glow::Shader {
        let s = gl.create_shader(ty).expect("shader");
        gl.shader_source(s, src);
        gl.compile_shader(s);
        if !gl.get_shader_compile_status(s) {
            let log_msg = gl.get_shader_info_log(s);
            log::error!("GAIA-SHADER-COMPILE-FAIL in '{}': {}", name, log_msg);
            if cfg!(not(target_os = "android")) {
                let fixed = src.replace("#version 300 es", "#version 330 core")
                               .replace("precision mediump float;", "")
                               .replace("precision highp float;", "");
                gl.shader_source(s, &fixed);
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    let log_msg2 = gl.get_shader_info_log(s);
                    log::error!("GAIA-SHADER-COMPILE-FAIL retry in '{}': {}", name, log_msg2);
                }
            }
        }
        s
    };

    let vs = try_compile(vs_src, glow::VERTEX_SHADER, cache_name);
    let fs = try_compile(fs_src, glow::FRAGMENT_SHADER, cache_name);

    let prog = gl.create_program().expect("prog");
    gl.attach_shader(prog, vs);
    gl.attach_shader(prog, fs);
    if bin_supported {
        gl.program_binary_retrievable_hint(prog, true);
    }
    gl.link_program(prog);
    gl.delete_shader(vs);
    gl.delete_shader(fs);

    if !gl.get_program_link_status(prog) {
        let link_log = gl.get_program_info_log(prog);
        log::error!("GAIA-SHADER-LINK-FAIL in '{}': {}", cache_name, link_log);
    }

    // 3. Sauvegarde du binaire GPU si supporte et mode RAM-Only non verrouillé
    if bin_supported && !is_ram_only_lock() && gl.get_program_link_status(prog) {
        if let Some(pb) = gl.get_program_binary(prog) {
            if !pb.buffer.is_empty() && fs::create_dir_all(cache_dir).is_ok() {
                let mut out = Vec::with_capacity(4 + pb.buffer.len());
                out.extend_from_slice(&pb.format.to_le_bytes());
                out.extend_from_slice(&pb.buffer);
                if Path::new(cache_dir).exists() {
                    let _ = fs::write(&cache_path, &out);
                    log::info!("GAIA-SHADER-CACHE : '{}' sauvegardé ({} o)", cache_name, out.len());
                }
            }
        }
    }

    prog
}

/// Construit le nom de fichier de cache binaire déterministe pour `(cache_name, vs, fs, renderer, version)`.
pub fn shader_cache_filename(
    cache_name: &str,
    vs_src: &str,
    fs_src: &str,
    gl_renderer: &str,
    gl_version: &str,
) -> String {
    let hash = fnv1a_hash(vs_src, fs_src, gl_renderer, gl_version);
    format!("{}_{:016x}.bin", cache_name, hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_cache_key_changes_with_driver_or_source_and_ram_lock_toggles() {
        let a = shader_cache_filename("bento", "vs", "fs", "PowerVR Rogue GE8300", "OpenGL ES 3.2");
        let b = shader_cache_filename("bento", "vs", "fs", "PowerVR BXE-4-32", "OpenGL ES 3.2");
        assert_ne!(a, b);
        assert!(a.starts_with("bento_") && a.ends_with(".bin"));

        set_ram_only_lock(true);
        assert!(is_ram_only_lock());
        set_ram_only_lock(false);
        assert!(!is_ram_only_lock());
    }
}
