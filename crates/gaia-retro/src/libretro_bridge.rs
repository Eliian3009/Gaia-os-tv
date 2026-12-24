//! GAIA-TV OS — Pont C-ABI Libretro dynamique via `dlsym` + `RetroRunner` Rewind 60 FPS (Lots 13.21 & 16.1–16.2)
//! Même modèle sûr que `libdoom1993.so` : aucun lien statique, aucun risque d'UnsatisfiedLinkError.
//! Valide strictement l'ABI (`RETRO_API_VERSION == 1` + symboles requis) avant exposition du handle.
//! Inclut :
//! - Conversion vidéo `RGB565` / `XRGB8888` / `0RGB1555` -> `RGBA8888` avec gestion exacte du `pitch`
//! - Anneau audio stéréo lock-free / zéro-allocation (`RetroAudioRing`)
//! - Persistance SRAM atomique anti-traversal (`RetroSramStore`)
//! - Trampolines C-ABI (`dlsym`) pour `retro_set_*`, `retro_load_game`, `retro_get_memory_*`

use crate::rewind::RewindRingBuffer;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::path::{Path, PathBuf};

pub const RETRO_API_VERSION: u32 = 1;
pub const RETRO_ENVIRONMENT_SET_PIXEL_FORMAT: u32 = 10;
pub const RETRO_MEMORY_SAVE_RAM: u32 = 0;
pub const MAX_SRAM_BYTES: usize = 2 * 1024 * 1024;

static GLOBAL_FRAMES_RUN: AtomicU64 = AtomicU64::new(0);
static GLOBAL_REWIND_SLOTS: AtomicUsize = AtomicUsize::new(0);
static GLOBAL_REWIND_BYTES: AtomicUsize = AtomicUsize::new(0);
static GLOBAL_REWIND_REQUESTS: AtomicU64 = AtomicU64::new(0);
static GLOBAL_CORE_LOADED: AtomicBool = AtomicBool::new(false);
static GLOBAL_VIDEO_W: AtomicU32 = AtomicU32::new(0);
static GLOBAL_VIDEO_H: AtomicU32 = AtomicU32::new(0);
static GLOBAL_PIXEL_FMT: AtomicU32 = AtomicU32::new(RetroPixelFormat::Rgb565 as u32);
static GLOBAL_AUDIO_FRAMES: AtomicU64 = AtomicU64::new(0);
static GLOBAL_SRAM_BYTES: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum RetroPixelFormat {
    Rgb1555 = 0,
    Xrgb8888 = 1,
    Rgb565 = 2,
}

impl RetroPixelFormat {
    pub fn from_u32(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::Rgb1555),
            1 => Some(Self::Xrgb8888),
            2 => Some(Self::Rgb565),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Rgb1555 => "0RGB1555",
            Self::Xrgb8888 => "XRGB8888",
            Self::Rgb565 => "RGB565",
        }
    }

    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Xrgb8888 => 4,
            Self::Rgb1555 | Self::Rgb565 => 2,
        }
    }
}

/// Convertit une frame brute Libretro (`0RGB1555`, `XRGB8888`, `RGB565`) en `RGBA8888`
/// en respectant le `pitch` (alignement lignes) et sans réallouer `dst` si la taille est identique.
pub fn convert_video_frame_to_rgba8888(
    src: &[u8],
    width: usize,
    height: usize,
    pitch: usize,
    fmt: RetroPixelFormat,
    dst: &mut Vec<u8>,
) -> bool {
    let bpp = fmt.bytes_per_pixel();
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return false;
    }
    let row_bytes = width.saturating_mul(bpp);
    if pitch < row_bytes {
        return false;
    }
    let needed_src = (height - 1).saturating_mul(pitch).saturating_add(row_bytes);
    if src.len() < needed_src {
        return false;
    }
    let out_len = width.saturating_mul(height).saturating_mul(4);
    if dst.len() != out_len {
        dst.resize(out_len, 0);
    }

    for y in 0..height {
        let src_row = &src[y * pitch..y * pitch + row_bytes];
        let dst_row = &mut dst[y * width * 4..(y + 1) * width * 4];
        match fmt {
            RetroPixelFormat::Rgb565 => {
                for x in 0..width {
                    let p = u16::from_le_bytes([src_row[x * 2], src_row[x * 2 + 1]]);
                    let r = ((p >> 11) & 0x1F) as u8;
                    let g = ((p >> 5) & 0x3F) as u8;
                    let b = (p & 0x1F) as u8;
                    let di = x * 4;
                    dst_row[di] = (r << 3) | (r >> 2);
                    dst_row[di + 1] = (g << 2) | (g >> 4);
                    dst_row[di + 2] = (b << 3) | (b >> 2);
                    dst_row[di + 3] = 255;
                }
            }
            RetroPixelFormat::Xrgb8888 => {
                for x in 0..width {
                    let si = x * 4;
                    let di = x * 4;
                    dst_row[di] = src_row[si + 2];
                    dst_row[di + 1] = src_row[si + 1];
                    dst_row[di + 2] = src_row[si];
                    dst_row[di + 3] = 255;
                }
            }
            RetroPixelFormat::Rgb1555 => {
                for x in 0..width {
                    let p = u16::from_le_bytes([src_row[x * 2], src_row[x * 2 + 1]]);
                    let r = ((p >> 10) & 0x1F) as u8;
                    let g = ((p >> 5) & 0x1F) as u8;
                    let b = (p & 0x1F) as u8;
                    let di = x * 4;
                    dst_row[di] = (r << 3) | (r >> 2);
                    dst_row[di + 1] = (g << 3) | (g >> 2);
                    dst_row[di + 2] = (b << 3) | (b >> 2);
                    dst_row[di + 3] = 255;
                }
            }
        }
    }
    true
}

/// Tampon circulaire audio stéréo PCM16 borné et pré-alloué (zéro allocation en lecture/écriture).
pub struct RetroAudioRing {
    buf: Vec<i16>,
    head: usize,
    tail: usize,
    len: usize,
    dropped_samples: u64,
}

impl RetroAudioRing {
    pub fn new(capacity_samples: usize) -> Self {
        let cap = capacity_samples.max(2);
        Self {
            buf: vec![0; cap],
            head: 0,
            tail: 0,
            len: 0,
            dropped_samples: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn capacity(&self) -> usize {
        self.buf.len()
    }

    pub fn dropped_samples(&self) -> u64 {
        self.dropped_samples
    }

    pub fn push_batch(&mut self, samples: &[i16]) -> usize {
        let cap = self.buf.len();
        let mut written = 0usize;
        for &s in samples {
            if self.len == cap {
                self.dropped_samples = self.dropped_samples.saturating_add(1);
                break;
            }
            self.buf[self.head] = s;
            self.head = (self.head + 1) % cap;
            self.len += 1;
            written += 1;
        }
        written
    }

    pub fn pop_samples(&mut self, out: &mut [i16]) -> usize {
        let cap = self.buf.len();
        let n = out.len().min(self.len);
        for slot in out.iter_mut().take(n) {
            *slot = self.buf[self.tail];
            self.tail = (self.tail + 1) % cap;
            self.len -= 1;
        }
        n
    }
}

/// Gestionnaire de persistance SRAM atomique anti-traversal (`<stem>.srm`).
pub struct RetroSramStore;

impl RetroSramStore {
    pub fn sanitize_rom_stem(name: &str) -> Result<String, &'static str> {
        let t = name.trim();
        if t.is_empty() || t.len() > 64 {
            return Err("Nom ROM invalide");
        }
        if t.contains("..") || t.contains('/') || t.contains('\\') {
            return Err("Chemin traversal interdit");
        }
        if !t
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err("Caractères non autorisés");
        }
        Ok(t.to_string())
    }

    pub fn save_sram_atomic(dir: &Path, rom_stem: &str, data: &[u8]) -> Result<PathBuf, String> {
        if data.len() > MAX_SRAM_BYTES {
            return Err("SRAM supérieure à 2 Mo".to_string());
        }
        let stem = Self::sanitize_rom_stem(rom_stem).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let tmp = dir.join(format!("{}.srm.tmp", stem));
        let final_path = dir.join(format!("{}.srm", stem));
        std::fs::write(&tmp, data).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &final_path).map_err(|e| e.to_string())?;
        GLOBAL_SRAM_BYTES.store(data.len(), Ordering::Relaxed);
        Ok(final_path)
    }

    pub fn load_sram(dir: &Path, rom_stem: &str) -> Result<Option<Vec<u8>>, String> {
        let stem = Self::sanitize_rom_stem(rom_stem).map_err(|e| e.to_string())?;
        let path = dir.join(format!("{}.srm", stem));
        if !path.exists() {
            return Ok(None);
        }
        let data = std::fs::read(&path).map_err(|e| e.to_string())?;
        if data.len() > MAX_SRAM_BYTES {
            return Err("SRAM corrompue (> 2 Mo)".to_string());
        }
        GLOBAL_SRAM_BYTES.store(data.len(), Ordering::Relaxed);
        Ok(Some(data))
    }
}

pub fn request_global_rewind() -> u64 {
    GLOBAL_REWIND_REQUESTS.fetch_add(1, Ordering::Relaxed) + 1
}

pub fn retro_runner_status_json() -> String {
    let fmt = RetroPixelFormat::from_u32(GLOBAL_PIXEL_FMT.load(Ordering::Relaxed))
        .unwrap_or(RetroPixelFormat::Rgb565);
    format!(
        "{{\"ok\":true,\"core_loaded\":{},\"api_version\":{},\"frames_run\":{},\"rewind_slots\":{},\"rewind_used_bytes\":{},\"rewind_requests\":{},\"pixel_format\":\"{}\",\"video_w\":{},\"video_h\":{},\"audio_frames\":{},\"sram_bytes\":{}}}",
        GLOBAL_CORE_LOADED.load(Ordering::Relaxed),
        RETRO_API_VERSION,
        GLOBAL_FRAMES_RUN.load(Ordering::Relaxed),
        GLOBAL_REWIND_SLOTS.load(Ordering::Relaxed),
        GLOBAL_REWIND_BYTES.load(Ordering::Relaxed),
        GLOBAL_REWIND_REQUESTS.load(Ordering::Relaxed),
        fmt.as_str(),
        GLOBAL_VIDEO_W.load(Ordering::Relaxed),
        GLOBAL_VIDEO_H.load(Ordering::Relaxed),
        GLOBAL_AUDIO_FRAMES.load(Ordering::Relaxed),
        GLOBAL_SRAM_BYTES.load(Ordering::Relaxed),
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

#[cfg(target_os = "android")]
unsafe extern "C" fn cb_environment(cmd: u32, data: *mut core::ffi::c_void) -> bool {
    if cmd == RETRO_ENVIRONMENT_SET_PIXEL_FORMAT && !data.is_null() {
        // SAFETY: le contrat Libretro garantit un pointeur vers `u32` (enum retro_pixel_format).
        let raw_fmt = unsafe { *(data as *const u32) };
        if let Some(fmt) = RetroPixelFormat::from_u32(raw_fmt) {
            GLOBAL_PIXEL_FMT.store(fmt as u32, Ordering::Relaxed);
            return true;
        }
    }
    false
}

#[cfg(target_os = "android")]
unsafe extern "C" fn cb_video_refresh(
    _data: *const core::ffi::c_void,
    width: u32,
    height: u32,
    _pitch: usize,
) {
    GLOBAL_VIDEO_W.store(width, Ordering::Relaxed);
    GLOBAL_VIDEO_H.store(height, Ordering::Relaxed);
}

#[cfg(target_os = "android")]
unsafe extern "C" fn cb_audio_sample(_left: i16, _right: i16) {
    GLOBAL_AUDIO_FRAMES.fetch_add(1, Ordering::Relaxed);
}

#[cfg(target_os = "android")]
unsafe extern "C" fn cb_audio_sample_batch(_data: *const i16, frames: usize) -> usize {
    GLOBAL_AUDIO_FRAMES.fetch_add(frames as u64, Ordering::Relaxed);
    frames
}

#[cfg(target_os = "android")]
unsafe extern "C" fn cb_input_poll() {}

#[cfg(target_os = "android")]
unsafe extern "C" fn cb_input_state(_port: u32, _device: u32, _index: u32, _id: u32) -> i16 {
    0
}

#[cfg(target_os = "android")]
type EnvCb = unsafe extern "C" fn(u32, *mut core::ffi::c_void) -> bool;
#[cfg(target_os = "android")]
type VideoCb = unsafe extern "C" fn(*const core::ffi::c_void, u32, u32, usize);
#[cfg(target_os = "android")]
type AudioSampleCb = unsafe extern "C" fn(i16, i16);
#[cfg(target_os = "android")]
type AudioBatchCb = unsafe extern "C" fn(*const i16, usize) -> usize;
#[cfg(target_os = "android")]
type InputPollCb = unsafe extern "C" fn();
#[cfg(target_os = "android")]
type InputStateCb = unsafe extern "C" fn(u32, u32, u32, u32) -> i16;

#[derive(Default)]
pub struct LibretroCoreHandle {
    #[cfg(target_os = "android")]
    dl_handle: *mut core::ffi::c_void,
    #[cfg(target_os = "android")]
    fn_deinit: Option<unsafe extern "C" fn()>,
    #[cfg(target_os = "android")]
    fn_run: Option<unsafe extern "C" fn()>,
    #[cfg(target_os = "android")]
    fn_load_game: Option<unsafe extern "C" fn(*const RetroGameInfo) -> bool>,
    #[cfg(target_os = "android")]
    fn_unload_game: Option<unsafe extern "C" fn()>,
    #[cfg(target_os = "android")]
    fn_set_env: Option<unsafe extern "C" fn(EnvCb)>,
    #[cfg(target_os = "android")]
    fn_set_video: Option<unsafe extern "C" fn(VideoCb)>,
    #[cfg(target_os = "android")]
    fn_set_audio_sample: Option<unsafe extern "C" fn(AudioSampleCb)>,
    #[cfg(target_os = "android")]
    fn_set_audio_batch: Option<unsafe extern "C" fn(AudioBatchCb)>,
    #[cfg(target_os = "android")]
    fn_set_input_poll: Option<unsafe extern "C" fn(InputPollCb)>,
    #[cfg(target_os = "android")]
    fn_set_input_state: Option<unsafe extern "C" fn(InputStateCb)>,
    #[cfg(target_os = "android")]
    fn_get_mem_data: Option<unsafe extern "C" fn(u32) -> *mut core::ffi::c_void>,
    #[cfg(target_os = "android")]
    fn_get_mem_size: Option<unsafe extern "C" fn(u32) -> usize>,
    #[cfg(target_os = "android")]
    fn_serialize_size: Option<unsafe extern "C" fn() -> usize>,
    #[cfg(target_os = "android")]
    fn_serialize: Option<unsafe extern "C" fn(*mut core::ffi::c_void, usize) -> bool>,
    #[cfg(target_os = "android")]
    fn_unserialize: Option<unsafe extern "C" fn(*const core::ffi::c_void, usize) -> bool>,
    #[cfg(target_os = "android")]
    game_loaded: bool,
    pub stats: RetroCoreStats,
}

#[cfg(target_os = "android")]
impl Drop for LibretroCoreHandle {
    fn drop(&mut self) {
        // SAFETY: handle, fn_unload_game et fn_deinit proviennent d'un dlopen réussi et sont fermés une seule fois.
        unsafe {
            if self.game_loaded {
                if let Some(unload) = self.fn_unload_game.take() {
                    unload();
                }
                self.game_loaded = false;
            }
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
            let f: extern "C" fn() -> u32 = core::mem::transmute::<*mut core::ffi::c_void, extern "C" fn() -> u32>(ver_sym);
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
            let sym_unload = libc::dlsym(h, c"retro_unload_game".as_ptr());
            let sym_env = libc::dlsym(h, c"retro_set_environment".as_ptr());
            let sym_vid = libc::dlsym(h, c"retro_set_video_refresh".as_ptr());
            let sym_as = libc::dlsym(h, c"retro_set_audio_sample".as_ptr());
            let sym_ab = libc::dlsym(h, c"retro_set_audio_sample_batch".as_ptr());
            let sym_ip = libc::dlsym(h, c"retro_set_input_poll".as_ptr());
            let sym_is = libc::dlsym(h, c"retro_set_input_state".as_ptr());
            let sym_md = libc::dlsym(h, c"retro_get_memory_data".as_ptr());
            let sym_ms = libc::dlsym(h, c"retro_get_memory_size".as_ptr());
            let sym_ssz = libc::dlsym(h, c"retro_serialize_size".as_ptr());
            let sym_ser = libc::dlsym(h, c"retro_serialize".as_ptr());
            let sym_uns = libc::dlsym(h, c"retro_unserialize".as_ptr());

            let fn_init = core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn()>(sym_init);
            fn_init();
            GLOBAL_CORE_LOADED.store(true, Ordering::Relaxed);
            let handle = Self {
                dl_handle: h,
                fn_deinit: Some(core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn()>(sym_deinit)),
                fn_run: Some(core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn()>(sym_run)),
                fn_load_game: Some(core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn(*const RetroGameInfo) -> bool>(sym_load)),
                fn_unload_game: (!sym_unload.is_null()).then(|| core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn()>(sym_unload)),
                fn_set_env: (!sym_env.is_null()).then(|| core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn(EnvCb)>(sym_env)),
                fn_set_video: (!sym_vid.is_null()).then(|| core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn(VideoCb)>(sym_vid)),
                fn_set_audio_sample: (!sym_as.is_null()).then(|| core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn(AudioSampleCb)>(sym_as)),
                fn_set_audio_batch: (!sym_ab.is_null()).then(|| core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn(AudioBatchCb)>(sym_ab)),
                fn_set_input_poll: (!sym_ip.is_null()).then(|| core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn(InputPollCb)>(sym_ip)),
                fn_set_input_state: (!sym_is.is_null()).then(|| core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn(InputStateCb)>(sym_is)),
                fn_get_mem_data: (!sym_md.is_null()).then(|| core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn(u32) -> *mut core::ffi::c_void>(sym_md)),
                fn_get_mem_size: (!sym_ms.is_null()).then(|| core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn(u32) -> usize>(sym_ms)),
                fn_serialize_size: (!sym_ssz.is_null()).then(|| core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn() -> usize>(sym_ssz)),
                fn_serialize: (!sym_ser.is_null()).then(|| core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn(*mut core::ffi::c_void, usize) -> bool>(sym_ser)),
                fn_unserialize: (!sym_uns.is_null()).then(|| core::mem::transmute::<*mut core::ffi::c_void, unsafe extern "C" fn(*const core::ffi::c_void, usize) -> bool>(sym_uns)),
                game_loaded: false,
                stats: RetroCoreStats {
                    loaded: true,
                    api_version: probe.api_version,
                    frames_run: 0,
                },
            };
            handle.register_default_callbacks();
            Ok(handle)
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

    /// Enregistre les trampolines C-ABI GAIA (env, vidéo, audio, manette).
    pub fn register_default_callbacks(&self) {
        #[cfg(target_os = "android")]
        // SAFETY: pointeurs de fonctions `extern "C"` statiques valides pour toute la durée du processus.
        unsafe {
            if let Some(f) = self.fn_set_env {
                f(cb_environment);
            }
            if let Some(f) = self.fn_set_video {
                f(cb_video_refresh);
            }
            if let Some(f) = self.fn_set_audio_sample {
                f(cb_audio_sample);
            }
            if let Some(f) = self.fn_set_audio_batch {
                f(cb_audio_sample_batch);
            }
            if let Some(f) = self.fn_set_input_poll {
                f(cb_input_poll);
            }
            if let Some(f) = self.fn_set_input_state {
                f(cb_input_state);
            }
        }
    }

    /// Charge une ROM en mémoire via `retro_load_game`.
    pub fn load_rom_bytes(&mut self, rom: &[u8]) -> bool {
        #[cfg(target_os = "android")]
        if let Some(load) = self.fn_load_game {
            let info = RetroGameInfo {
                path: core::ptr::null(),
                data: rom.as_ptr() as *const core::ffi::c_void,
                size: rom.len(),
                meta: core::ptr::null(),
            };
            // SAFETY: `info` et `rom` restent vivants pendant toute la durée de l'appel FFI.
            let ok = unsafe { load(&info) };
            self.game_loaded = ok;
            return ok;
        }
        let _ = rom;
        false
    }

    /// Lit la SRAM (`RETRO_MEMORY_SAVE_RAM`) exposée par le cœur Libretro.
    pub fn read_sram(&self) -> Option<&[u8]> {
        #[cfg(target_os = "android")]
        {
            let f_data = self.fn_get_mem_data?;
            let f_size = self.fn_get_mem_size?;
            // SAFETY: vérifie non-nullité et taille bornée avant de créer une slice immuable.
            unsafe {
                let sz = f_size(RETRO_MEMORY_SAVE_RAM);
                let ptr = f_data(RETRO_MEMORY_SAVE_RAM);
                if ptr.is_null() || sz == 0 || sz > MAX_SRAM_BYTES {
                    return None;
                }
                GLOBAL_SRAM_BYTES.store(sz, Ordering::Relaxed);
                Some(core::slice::from_raw_parts(ptr as *const u8, sz))
            }
        }
        #[cfg(not(target_os = "android"))]
        None
    }

    /// Restaure la SRAM dans le cœur Libretro (`RETRO_MEMORY_SAVE_RAM`).
    pub fn write_sram(&mut self, data: &[u8]) -> bool {
        #[cfg(target_os = "android")]
        {
            let (Some(f_data), Some(f_size)) = (self.fn_get_mem_data, self.fn_get_mem_size) else {
                return false;
            };
            // SAFETY: vérifie pointeur non-nul et copie au maximum `min(sz, data.len())`.
            unsafe {
                let sz = f_size(RETRO_MEMORY_SAVE_RAM);
                let ptr = f_data(RETRO_MEMORY_SAVE_RAM);
                if ptr.is_null() || sz == 0 || data.len() > sz {
                    return false;
                }
                core::ptr::copy_nonoverlapping(data.as_ptr(), ptr as *mut u8, data.len());
                GLOBAL_SRAM_BYTES.store(data.len(), Ordering::Relaxed);
                true
            }
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = data;
            false
        }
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
        let status = retro_runner_status_json();
        assert!(status.contains("\"ok\":true"));
        assert!(status.contains("\"pixel_format\""));
        assert!(status.contains("\"audio_frames\""));
        assert!(status.contains("\"sram_bytes\""));

        let mut no_save = RetroRunner::new(MockRetroBackend { tick: 0, enable_save: false }, 4096, 1024, 1);
        no_save.step_frame();
        assert_eq!(no_save.stats().rewind_slots, 0);
        assert!(!no_save.rewind_frame());
    }

    #[test]
    fn converts_rgb565_xrgb8888_and_rgb1555_with_padded_pitch() {
        let mut dst = Vec::new();
        // RGB565: 2x2 avec pitch 6 (2 octets de padding par ligne), pixel rouge pur 0xF800 et vert pur 0x07E0
        let src_565 = [
            0x00, 0xF8, 0xE0, 0x07, 0xAA, 0xBB,
            0x1F, 0x00, 0xFF, 0xFF, 0xCC, 0xDD,
        ];
        assert!(convert_video_frame_to_rgba8888(&src_565, 2, 2, 6, RetroPixelFormat::Rgb565, &mut dst));
        assert_eq!(&dst[0..4], &[255, 0, 0, 255]);
        assert_eq!(&dst[4..8], &[0, 255, 0, 255]);
        assert_eq!(&dst[8..12], &[0, 0, 255, 255]);
        assert_eq!(&dst[12..16], &[255, 255, 255, 255]);

        // XRGB8888: [B, G, R, X] -> [R, G, B, 255]
        let src_xrgb = [0x11, 0x22, 0x33, 0x00];
        assert!(convert_video_frame_to_rgba8888(&src_xrgb, 1, 1, 4, RetroPixelFormat::Xrgb8888, &mut dst));
        assert_eq!(&dst[0..4], &[0x33, 0x22, 0x11, 255]);

        // 0RGB1555: rouge pur 0x7C00
        let src_1555 = [0x00, 0x7C];
        assert!(convert_video_frame_to_rgba8888(&src_1555, 1, 1, 2, RetroPixelFormat::Rgb1555, &mut dst));
        assert_eq!(&dst[0..4], &[255, 0, 0, 255]);

        // Pitch invalide rejeté
        assert!(!convert_video_frame_to_rgba8888(&src_1555, 2, 1, 2, RetroPixelFormat::Rgb1555, &mut dst));
    }

    #[test]
    fn audio_ring_wraps_cleanly_and_counts_overruns() {
        let mut ring = RetroAudioRing::new(4);
        assert_eq!(ring.push_batch(&[1, 2, 3]), 3);
        let mut out = [0i16; 2];
        assert_eq!(ring.pop_samples(&mut out), 2);
        assert_eq!(out, [1, 2]);
        assert_eq!(ring.push_batch(&[4, 5, 6, 7]), 3);
        assert_eq!(ring.dropped_samples(), 1);
        let mut rest = [0i16; 4];
        assert_eq!(ring.pop_samples(&mut rest), 4);
        assert_eq!(rest, [3, 4, 5, 6]);
        assert!(ring.is_empty());
    }

    #[test]
    fn sram_store_roundtrips_atomically_and_rejects_traversal() {
        assert!(RetroSramStore::sanitize_rom_stem("../evil").is_err());
        assert!(RetroSramStore::sanitize_rom_stem("sub/rom").is_err());
        assert!(RetroSramStore::sanitize_rom_stem("").is_err());
        let dir = std::env::temp_dir().join("gaia_libretro_sram_test");
        let _ = std::fs::remove_dir_all(&dir);
        let payload = [0xDE, 0xAD, 0xBE, 0xEF, 0x42];
        let path = RetroSramStore::save_sram_atomic(&dir, "zelda_minish", &payload).expect("save ok");
        assert!(path.exists());
        let loaded = RetroSramStore::load_sram(&dir, "zelda_minish").expect("load ok");
        assert_eq!(loaded.as_deref(), Some(&payload[..]));
        assert_eq!(RetroSramStore::load_sram(&dir, "inexistant").expect("none ok"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
