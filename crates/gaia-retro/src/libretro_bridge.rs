//! GAIA-TV OS — Pont C-ABI Libretro dynamique via `dlsym` + `RetroRunner` Rewind 60 FPS (Lots 13.21 & 16.1–16.2)
//! Même modèle sûr que `libdoom1993.so` : aucun lien statique, aucun risque d'UnsatisfiedLinkError.
//! Valide strictement l'ABI (`RETRO_API_VERSION == 1` + symboles requis) avant exposition du handle.

use crate::rewind::RewindRingBuffer;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

pub const RETRO_API_VERSION: u32 = 1;

static GLOBAL_FRAMES_RUN: AtomicU64 = AtomicU64::new(0);
static GLOBAL_REWIND_SLOTS: AtomicUsize = AtomicUsize::new(0);
static GLOBAL_REWIND_BYTES: AtomicUsize = AtomicUsize::new(0);
static GLOBAL_REWIND_REQUESTS: AtomicU64 = AtomicU64::new(0);
static GLOBAL_CORE_LOADED: AtomicBool = AtomicBool::new(false);

pub fn request_global_rewind() -> u64 {
    GLOBAL_REWIND_REQUESTS.fetch_add(1, Ordering::Relaxed) + 1
}

pub fn retro_runner_status_json() -> String {
    format!(
        "{{\"ok\":true,\"core_loaded\":{},\"api_version\":{},\"frames_run\":{},\"rewind_slots\":{},\"rewind_used_bytes\":{},\"rewind_requests\":{}}}",
        GLOBAL_CORE_LOADED.load(Ordering::Relaxed),
        RETRO_API_VERSION,
        GLOBAL_FRAMES_RUN.load(Ordering::Relaxed),
        GLOBAL_REWIND_SLOTS.load(Ordering::Relaxed),
        GLOBAL_REWIND_BYTES.load(Ordering::Relaxed),
        GLOBAL_REWIND_REQUESTS.load(Ordering::Relaxed),
    )
}

pub trait RetroCoreBackend {
    fn step_run(&mut self);
    fn serialize_size(&self) -> usize;
    fn serialize(&mut self, buf: &mut [u8]) -> bool;
    fn unserialize(&mut self, buf: &[u8]) -> bool;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RetroRunnerStats {
    pub frames_run: u64,
    pub rewind_slots: usize,
    pub rewind_used_bytes: usize,
    pub rewinds_count: u64,
}

/// Exécuteur Libretro 60 FPS avec capture périodique RLE dans un tampon Rewind borné (Lots 16.1–16.2).
pub struct RetroRunner<B: RetroCoreBackend> {
    pub backend: B,
    rewind: RewindRingBuffer,
    capture_every_n_frames: u64,
    max_frame_bytes: usize,
    scratch: Vec<u8>,
    frames_run: u64,
    rewinds_count: u64,
}

impl<B: RetroCoreBackend> RetroRunner<B> {
    pub fn new(backend: B, budget_bytes: usize, max_frame_bytes: usize, capture_every_n_frames: u64) -> Self {
        Self {
            backend,
            rewind: RewindRingBuffer::new(budget_bytes, max_frame_bytes),
            capture_every_n_frames: capture_every_n_frames.max(1),
            max_frame_bytes: max_frame_bytes.max(1024),
            scratch: Vec::new(),
            frames_run: 0,
            rewinds_count: 0,
        }
    }

    /// Exécute une frame (`retro_run`) et capture un instantané RLE toutes les `N` frames.
    pub fn step_frame(&mut self) {
        self.backend.step_run();
        self.frames_run = self.frames_run.saturating_add(1);
        if self.frames_run.is_multiple_of(self.capture_every_n_frames) {
            let sz = self.backend.serialize_size();
            if sz > 0 && sz <= self.max_frame_bytes {
                if self.scratch.len() != sz {
                    self.scratch.resize(sz, 0);
                }
                if self.backend.serialize(&mut self.scratch) {
                    let _ = self.rewind.push_state(&self.scratch);
                }
            }
        }
        GLOBAL_FRAMES_RUN.store(self.frames_run, Ordering::Relaxed);
        GLOBAL_REWIND_SLOTS.store(self.rewind.len(), Ordering::Relaxed);
        GLOBAL_REWIND_BYTES.store(self.rewind.used_bytes(), Ordering::Relaxed);
    }

    /// Rembobine vers le dernier instantané valide du tampon RLE (`retro_unserialize`).
    pub fn rewind_frame(&mut self) -> bool {
        let Some(state) = self.rewind.pop_rewind_state() else {
            return false;
        };
        if self.backend.unserialize(&state) {
            self.rewinds_count = self.rewinds_count.saturating_add(1);
            GLOBAL_REWIND_SLOTS.store(self.rewind.len(), Ordering::Relaxed);
            GLOBAL_REWIND_BYTES.store(self.rewind.used_bytes(), Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    pub fn stats(&self) -> RetroRunnerStats {
        RetroRunnerStats {
            frames_run: self.frames_run,
            rewind_slots: self.rewind.len(),
            rewind_used_bytes: self.rewind.used_bytes(),
            rewinds_count: self.rewinds_count,
        }
    }
}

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
    dl_handle: *mut core::ffi::c_void,
    #[cfg(target_os = "android")]
    fn_deinit: Option<unsafe extern "C" fn()>,
    #[cfg(target_os = "android")]
    fn_run: Option<unsafe extern "C" fn()>,
    #[cfg(target_os = "android")]
    fn_serialize_size: Option<unsafe extern "C" fn() -> usize>,
    #[cfg(target_os = "android")]
    fn_serialize: Option<unsafe extern "C" fn(*mut core::ffi::c_void, usize) -> bool>,
    #[cfg(target_os = "android")]
    fn_unserialize: Option<unsafe extern "C" fn(*const core::ffi::c_void, usize) -> bool>,
    pub stats: RetroCoreStats,
}

#[cfg(target_os = "android")]
impl Drop for LibretroCoreHandle {
    fn drop(&mut self) {
        // SAFETY: handle et fn_deinit proviennent d'un dlopen réussi et sont fermés une seule fois.
        unsafe {
            if let Some(deinit) = self.fn_deinit.take() {
                deinit();
            }
            if !self.dl_handle.is_null() {
                libc::dlclose(self.dl_handle);
                self.dl_handle = core::ptr::null_mut();
            }
        }
        GLOBAL_CORE_LOADED.store(false, Ordering::Relaxed);
    }
}

impl RetroCoreBackend for LibretroCoreHandle {
    fn step_run(&mut self) {
        #[cfg(target_os = "android")]
        if let Some(run) = self.fn_run {
            // SAFETY: symbole `retro_run` vérifié non-nul avant transmute FFI.
            unsafe {
                run();
            }
        }
        self.stats.frames_run = self.stats.frames_run.saturating_add(1);
    }

    fn serialize_size(&self) -> usize {
        #[cfg(target_os = "android")]
        if let Some(f) = self.fn_serialize_size {
            // SAFETY: symbole `retro_serialize_size` résolu depuis le cœur Libretro chargé.
            return unsafe { f() };
        }
        0
    }

    fn serialize(&mut self, buf: &mut [u8]) -> bool {
        #[cfg(target_os = "android")]
        if let Some(f) = self.fn_serialize {
            // SAFETY: buffer valide de longueur `buf.len()`.
            return unsafe { f(buf.as_mut_ptr() as *mut core::ffi::c_void, buf.len()) };
        }
        let _ = buf;
        false
    }

    fn unserialize(&mut self, buf: &[u8]) -> bool {
        #[cfg(target_os = "android")]
        if let Some(f) = self.fn_unserialize {
            // SAFETY: buffer valide de longueur `buf.len()`.
            return unsafe { f(buf.as_ptr() as *const core::ffi::c_void, buf.len()) };
        }
        let _ = buf;
        false
    }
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
            let h = libc::dlopen(c_name.as_ptr() as *const core::ffi::c_char, libc::RTLD_NOW);
            if h.is_null() {
                return Err(LibretroAbiError::LoadFailed);
            }
            let ver_sym = libc::dlsym(h, c"retro_api_version".as_ptr());
            if ver_sym.is_null() {
                libc::dlclose(h);
                return Err(LibretroAbiError::MissingSymbol("retro_api_version"));
            }
            let f: extern "C" fn() -> u32 = core::mem::transmute(ver_sym);
            let sym_init = libc::dlsym(h, c"retro_init".as_ptr());
            let sym_deinit = libc::dlsym(h, c"retro_deinit".as_ptr());
            let sym_run = libc::dlsym(h, c"retro_run".as_ptr());
            let sym_load = libc::dlsym(h, c"retro_load_game".as_ptr());
            let probe = RetroCoreAbiProbe {
                api_version: f(),
                has_init: !sym_init.is_null(),
                has_deinit: !sym_deinit.is_null(),
                has_run: !sym_run.is_null(),
                has_load_game: !sym_load.is_null(),
            };
            if let Err(err) = validate_core_abi(probe) {
                libc::dlclose(h);
                return Err(err);
            }
            let sym_ssz = libc::dlsym(h, c"retro_serialize_size".as_ptr());
            let sym_ser = libc::dlsym(h, c"retro_serialize".as_ptr());
            let sym_uns = libc::dlsym(h, c"retro_unserialize".as_ptr());
            let fn_init: unsafe extern "C" fn() = core::mem::transmute(sym_init);
            fn_init();
            GLOBAL_CORE_LOADED.store(true, Ordering::Relaxed);
            Ok(Self {
                dl_handle: h,
                fn_deinit: Some(core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn()>(sym_deinit)),
                fn_run: Some(core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn()>(sym_run)),
                fn_serialize_size: if sym_ssz.is_null() {
                    None
                } else {
                    Some(core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn() -> usize>(sym_ssz))
                },
                fn_serialize: if sym_ser.is_null() {
                    None
                } else {
                    Some(core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn(*mut core::ffi::c_void, usize) -> bool>(sym_ser))
                },
                fn_unserialize: if sym_uns.is_null() {
                    None
                } else {
                    Some(core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn(*const core::ffi::c_void, usize) -> bool>(sym_uns))
                },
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

    struct MockRetroBackend {
        tick: u32,
        enable_save: bool,
    }

    impl RetroCoreBackend for MockRetroBackend {
        fn step_run(&mut self) {
            self.tick = self.tick.wrapping_add(1);
        }
        fn serialize_size(&self) -> usize {
            if self.enable_save { 64 } else { 0 }
        }
        fn serialize(&mut self, buf: &mut [u8]) -> bool {
            if buf.len() < 4 {
                return false;
            }
            buf.fill(0);
            buf[..4].copy_from_slice(&self.tick.to_le_bytes());
            true
        }
        fn unserialize(&mut self, buf: &[u8]) -> bool {
            if buf.len() < 4 {
                return false;
            }
            self.tick = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
            true
        }
    }

    #[test]
    fn retro_runner_steps_60_frames_captures_rle_and_rewinds_exact() {
        let mut runner = RetroRunner::new(MockRetroBackend { tick: 0, enable_save: true }, 4096, 1024, 10);
        for _ in 0..60 {
            runner.step_frame();
        }
        assert_eq!(runner.backend.tick, 60);
        assert_eq!(runner.stats().frames_run, 60);
        assert_eq!(runner.stats().rewind_slots, 6);
        assert!(runner.stats().rewind_used_bytes <= 4096);
        assert!(runner.rewind_frame());
        assert_eq!(runner.backend.tick, 60);
        assert!(runner.rewind_frame());
        assert_eq!(runner.backend.tick, 50);
        assert_eq!(runner.stats().rewinds_count, 2);
        assert!(retro_runner_status_json().contains("\"ok\":true"));

        let mut no_save = RetroRunner::new(MockRetroBackend { tick: 0, enable_save: false }, 4096, 1024, 1);
        no_save.step_frame();
        assert_eq!(no_save.stats().rewind_slots, 0);
        assert!(!no_save.rewind_frame());
    }
}
