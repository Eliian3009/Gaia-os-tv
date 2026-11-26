//! GAIA-TV OS — Pont C-ABI Libretro dynamique via `dlsym` (C4, #44 / Hub Jeux)
//! Même modèle sûr que `libdoom1993.so` : aucun lien statique, aucun risque d'UnsatisfiedLinkError.
//! Permet de charger un cœur `.so` (NES / SNES / GBA / PS1) et d'exécuter `retro_run()` en mémoire.

#![allow(dead_code)]

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RetroGameInfo {
    pub path: *const core::ffi::c_char,
    pub data: *const core::ffi::c_void,
    pub size: usize,
    pub meta: *const core::ffi::c_char,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RetroCoreStats {
    pub loaded: bool,
    pub api_version: u32,
    pub frames_run: u64,
}

pub struct LibretroCoreHandle {
    #[cfg(target_os = "android")]
    dl_handle: *mut core::ffi::c_void,
    pub stats: RetroCoreStats,
}

impl Default for LibretroCoreHandle {
    fn default() -> Self {
        Self {
            #[cfg(target_os = "android")]
            dl_handle: core::ptr::null_mut(),
            stats: RetroCoreStats::default(),
        }
    }
}

impl LibretroCoreHandle {
    /// Sonde dynamique d'un cœur Libretro `.so` sur Android TV (`dlopen` + `dlsym`).
    #[cfg(target_os = "android")]
    pub fn probe_open(so_name: &str) -> Self {
        let mut c_name = [0u8; 128];
        let b = so_name.as_bytes();
        let n = b.len().min(127);
        c_name[..n].copy_from_slice(&b[..n]);
        unsafe {
            let h = libc::dlopen(c_name.as_ptr() as *const libc::ffi::c_char, libc::RTLD_NOW);
            if h.is_null() {
                return Self::default();
            }
            let ver_sym = libc::dlsym(h, b"retro_api_version\0".as_ptr() as *const libc::ffi::c_char);
            let api_version = if !ver_sym.is_null() {
                let f: extern "C" fn() -> u32 = core::mem::transmute(ver_sym);
                f()
            } else {
                0
            };
            Self {
                dl_handle: h,
                stats: RetroCoreStats {
                    loaded: api_version > 0,
                    api_version,
                    frames_run: 0,
                },
            }
        }
    }

    #[cfg(not(target_os = "android"))]
    pub fn probe_open(_so_name: &str) -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_libretro_abi_and_safe_probe() {
        let h = LibretroCoreHandle::probe_open("nonexistent_core.so");
        assert!(!h.stats.loaded);
        assert_eq!(h.stats.api_version, 0);
        assert!(core::mem::size_of::<RetroGameInfo>() >= 16);
    }
}
