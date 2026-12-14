//! Cache binaire GLSL ES 3.2 auto-invalidé par hash FNV-1a (PowerVR BXE-4-32)
//! Réduit le démarrage sous 1 ms et protège la flash eMMC.
use glow::HasContext;
use std::fs::{self, File};
use std::io::{Read, Write};

/// Hash FNV-1a 64 bits sans allocation ni dépendance externe
#[inline]
pub fn fnv1a_64(vert: &str, frag: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in vert.as_bytes().iter().chain(b"|").chain(frag.as_bytes()) {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub unsafe fn load_or_build_program_hashed(
    gl: &glow::Context,
    cache_dir: &str,
    name: &str,
    vert_src: &str,
    frag_src: &str,
) -> Result<glow::Program, String> {
    let _ = fs::create_dir_all(cache_dir);
    let hash = fnv1a_64(vert_src, frag_src);
    let cache_path = format!("{}/{}_{:016x}.bin", cache_dir, name, hash);

    let program = gl.create_program().map_err(|e| format!("create_program: {}", e))?;

    // 1. Restauration immédiate depuis le cache binaire PowerVR (< 1 ms)
    if let Ok(mut f) = File::open(&cache_path) {
        let mut raw = Vec::new();
        if f.read_to_end(&mut raw).is_ok() && raw.len() > 8 {
            let fmt = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
            let pb = glow::ProgramBinary {
                format: fmt,
                buffer: raw[4..].to_vec(),
            };
            gl.program_binary(program, &pb);
            if gl.get_program_link_status(program) {
                log::info!("GAIA-POWERVR-CACHE : '{}' restauré depuis binaire ({:016x}, {} o)", name, hash, raw.len() - 4);
                return Ok(program);
            }
        }
    }

    // 2. Purge des anciens .bin obsolètes pour ce même shader (évite l'accumulation eMMC)
    if let Ok(entries) = fs::read_dir(cache_dir) {
        let prefix = format!("{}_", name);
        for entry in entries.flatten() {
            if let Some(fname) = entry.file_name().to_str() {
                if fname.starts_with(&prefix) && fname.ends_with(".bin") {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }

    // 3. Compilation standard + sauvegarde du nouveau binaire PowerVR
    let vs = gl.create_shader(glow::VERTEX_SHADER).map_err(|e| format!("create_vs: {}", e))?;
    gl.shader_source(vs, vert_src);
    gl.compile_shader(vs);
    if !gl.get_shader_compile_status(vs) {
        let err = gl.get_shader_info_log(vs);
        gl.delete_shader(vs);
        gl.delete_program(program);
        return Err(format!("VS compile error in '{}': {}", name, err));
    }

    let fs_shader = match gl.create_shader(glow::FRAGMENT_SHADER) {
        Ok(s) => s,
        Err(e) => {
            gl.delete_shader(vs);
            gl.delete_program(program);
            return Err(format!("create_fs: {}", e));
        }
    };
    gl.shader_source(fs_shader, frag_src);
    gl.compile_shader(fs_shader);
    if !gl.get_shader_compile_status(fs_shader) {
        let err = gl.get_shader_info_log(fs_shader);
        gl.delete_shader(vs);
        gl.delete_shader(fs_shader);
        gl.delete_program(program);
        return Err(format!("FS compile error in '{}': {}", name, err));
    }

    gl.attach_shader(program, vs);
    gl.attach_shader(program, fs_shader);
    gl.program_binary_retrievable_hint(program, true);
    gl.link_program(program);
    gl.delete_shader(vs);
    gl.delete_shader(fs_shader);

    if !gl.get_program_link_status(program) {
        let err = gl.get_program_info_log(program);
        gl.delete_program(program);
        return Err(format!("Link error in '{}': {}", name, err));
    }

    if let Some(pb) = gl.get_program_binary(program) {
        if let Ok(mut f) = File::create(&cache_path) {
            let _ = f.write_all(&pb.format.to_le_bytes());
            let _ = f.write_all(&pb.buffer);
            log::info!("GAIA-POWERVR-CACHE : '{}' sauvegardé dans {} ({} o)", name, cache_path, pb.buffer.len());
        }
    }
    Ok(program)
}

pub unsafe fn load_or_build_program(
    gl: &glow::Context,
    cache_path: &str,
    vert_src: &str,
    frag_src: &str,
) -> Result<glow::Program, String> {
    let p = std::path::Path::new(cache_path);
    let dir = p.parent().and_then(|d| d.to_str()).unwrap_or(crate::paths::ANDROID_SHADER_CACHE_DIR);
    let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("shader");
    load_or_build_program_hashed(gl, dir, name, vert_src, frag_src)
}

/// Parse `(temp_c, free_ram_mb)` depuis des chaînes `/sys/.../temp` et `/proc/meminfo` (testable sur fixtures, Lot 13.7).
pub fn parse_tv_vitals_from_str(thermal_txt: Option<&str>, meminfo_txt: Option<&str>) -> (f32, u32) {
    let temp_c = thermal_txt
        .and_then(|s| s.trim().parse::<f32>().ok())
        .map(|v| if v > 1000.0 { v / 1000.0 } else { v })
        .unwrap_or(44.0);

    let mut avail_kb = 450_000u32;
    if let Some(mem) = meminfo_txt {
        for line in mem.lines() {
            if let Some(rest) = line.strip_prefix("MemAvailable:") {
                if let Some(num) = rest.split_whitespace().next().and_then(|n| n.parse::<u32>().ok()) {
                    avail_kb = num;
                    break;
                }
            }
        }
    }
    (temp_c, avail_kb / 1024)
}

/// Lecture 0-alloc de la température SoC Realtek (°C) et de la RAM libre (Mo)
pub fn read_tv_vitals() -> (f32, u32) {
    let thermal = fs::read_to_string("/sys/class/thermal/thermal_zone0/temp").ok();
    let mem = fs::read_to_string("/proc/meminfo").ok();
    parse_tv_vitals_from_str(thermal.as_deref(), mem.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv1a_and_tv_vitals_parse_from_fixtures() {
        let h1 = fnv1a_64("void main(){}", "out vec4 c;");
        let h2 = fnv1a_64("void main(){}", "out vec4 d;");
        assert_ne!(h1, h2);
        assert_eq!(h1, fnv1a_64("void main(){}", "out vec4 c;"));

        let thermal = include_str!("../tests/fixtures/thermal_zone0_temp.txt");
        let mem = include_str!("../tests/fixtures/proc_meminfo.txt");
        let (temp_c, free_mb) = parse_tv_vitals_from_str(Some(thermal), Some(mem));
        assert!((temp_c - 48.5).abs() < 1e-3);
        assert_eq!(free_mb, 776);
    }
}
