//! GAIA-TV OS — Pont C-ABI Libretro dynamique via `dlsym` (C4, #44 / Hub Jeux, Lot 13.21)
//! Même modèle sûr que `libdoom1993.so` : aucun lien statique, aucun risque d'UnsatisfiedLinkError.
//! Valide strictement l'ABI (`RETRO_API_VERSION == 1` + symboles requis) avant exposition du handle.

pub const RETRO_API_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibretroAbiError {
    UnsupportedPlatform,
    InvalidLibraryName,
    LoadFailed,
    MissingSymbol(&'static str),
    UnsupportedApiVersion(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetroCoreAbiProbe {
    pub api_version: u32,
    pub has_init: bool,
    pub has_deinit: bool,
    pub has_run: bool,
    pub has_load_game: bool,
}

/// Vérifie la conformité ABI d'un cœur Libretro avant toute exécution (Lot 13.21).
pub fn validate_core_abi(probe: RetroCoreAbiProbe) -> Result<(), LibretroAbiError> {
    if probe.api_version != RETRO_API_VERSION {
        return Err(LibretroAbiError::UnsupportedApiVersion(probe.api_version));
    }
    if !probe.has_init {
        return Err(LibretroAbiError::MissingSymbol("retro_init"));
    }
    if !probe.has_deinit {
        return Err(LibretroAbiError::MissingSymbol("retro_deinit"));
    }
    if !probe.has_run {
        return Err(LibretroAbiError::MissingSymbol("retro_run"));
    }
    if !probe.has_load_game {
        return Err(LibretroAbiError::MissingSymbol("retro_load_game"));
    }
    Ok(())
}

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

#[derive(Default)]
pub struct LibretroCoreHandle {
    #[cfg(target_os = "android")]
    #[allow(dead_code)] // Justification: conserve le handle dlopen chargé pendant la durée de vie du core
    dl_handle: *mut core::ffi::c_void,
    pub stats: RetroCoreStats,
}

impl LibretroCoreHandle {
    /// Sonde dynamique avec validation stricte de l'ABI Libretro (`dlclose` si incompatible).
    #[cfg(target_os = "android")]
    pub fn probe_open_checked(so_name: &str) -> Result<Self, LibretroAbiError> {
        let b = so_name.as_bytes();
        if b.is_empty() || b.len() >= 128 || b.contains(&0) {
            return Err(LibretroAbiError::InvalidLibraryName);
        }
        let mut c_name = [0u8; 128];
        c_name[..b.len()].copy_from_slice(b);
        // SAFETY: nom de bibliothèque nul-terminé et symboles vérifiés non-nuls avant transmute FFI.
        unsafe {
            let h = libc::dlopen(c_name.as_ptr() as *const libc::c_char, libc::RTLD_NOW);
            if h.is_null() {
                return Err(LibretroAbiError::LoadFailed);
            }
            let ver_sym = libc::dlsym(h, c"retro_api_version".as_ptr());
            if ver_sym.is_null() {
                libc::dlclose(h);
                return Err(LibretroAbiError::MissingSymbol("retro_api_version"));
            }
            let f: extern "C" fn() -> u32 = core::mem::transmute(ver_sym);
            let probe = RetroCoreAbiProbe {
                api_version: f(),
                has_init: !libc::dlsym(h, c"retro_init".as_ptr()).is_null(),
                has_deinit: !libc::dlsym(h, c"retro_deinit".as_ptr()).is_null(),
                has_run: !libc::dlsym(h, c"retro_run".as_ptr()).is_null(),
                has_load_game: !libc::dlsym(h, c"retro_load_game".as_ptr()).is_null(),
            };
            if let Err(err) = validate_core_abi(probe) {
                libc::dlclose(h);
                return Err(err);
            }
            Ok(Self {
                dl_handle: h,
                stats: RetroCoreStats {
                    loaded: true,
                    api_version: probe.api_version,
                    frames_run: 0,
                },
            })
        }
    }

    #[cfg(not(target_os = "android"))]
    pub fn probe_open_checked(so_name: &str) -> Result<Self, LibretroAbiError> {
        let b = so_name.as_bytes();
        if b.is_empty() || b.len() >= 128 || b.contains(&0) {
            return Err(LibretroAbiError::InvalidLibraryName);
        }
        Err(LibretroAbiError::UnsupportedPlatform)
    }

    pub fn probe_open(so_name: &str) -> Self {
        Self::probe_open_checked(so_name).unwrap_or_default()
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

    #[test]
    fn incompatible_core_abi_is_rejected_cleanly() {
        assert_eq!(
            validate_core_abi(RetroCoreAbiProbe {
                api_version: 2,
                has_init: true,
                has_deinit: true,
                has_run: true,
                has_load_game: true,
            }),
            Err(LibretroAbiError::UnsupportedApiVersion(2))
        );
        assert_eq!(
            validate_core_abi(RetroCoreAbiProbe {
                api_version: 1,
                has_init: true,
                has_deinit: true,
                has_run: false,
                has_load_game: true,
            }),
            Err(LibretroAbiError::MissingSymbol("retro_run"))
        );
        assert!(validate_core_abi(RetroCoreAbiProbe {
            api_version: 1,
            has_init: true,
            has_deinit: true,
            has_run: true,
            has_load_game: true,
        })
        .is_ok());
        assert_eq!(
            LibretroCoreHandle::probe_open_checked("").err(),
            Some(LibretroAbiError::InvalidLibraryName)
        );
    }
}
