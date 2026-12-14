//! GAIA-TV OS — Chargeur de diaporama photos hors thread GL (Lot 8.7 & 8.8).
//! - Aucun `read_dir` ni `std::fs::read` (3,6 Mo) sur le thread OpenGL.
//! - Compteur d'échecs par chemin : fichier corrompu journalisé une seule fois, puis ignoré après 2 échecs.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const RAW_RGBA_BYTES: usize = 1280 * 720 * 4;
pub const MAX_SLIDESHOW_PHOTOS: usize = 32;

#[derive(Clone, Debug)]
pub struct SlideCandidate {
    pub display_name: String,
    pub raw_rgba_path: Option<String>,
}

#[derive(Clone)]
pub struct LoadedSlide {
    pub display_name: String,
    pub idx_1: usize,
    pub total: usize,
    /// `Some((raw_path, bytes_3_686_400))` si un `.raw_rgba` valide a été lu hors thread GL.
    pub rgba: Option<(String, Arc<Vec<u8>>)>,
}

/// Suivi des fichiers `.raw_rgba` illisibles ou tronqués (Lot 8.8).
#[derive(Default)]
pub struct SlideshowFailureTracker {
    counts: HashMap<String, u8>,
}

impl SlideshowFailureTracker {
    pub fn new() -> Self {
        Self {
            counts: HashMap::new(),
        }
    }

    /// Retourne `(nouveau_compteur, journaliser_une_seule_fois)`.
    pub fn record_failure(&mut self, path: &str) -> (u8, bool) {
        let entry = self.counts.entry(path.to_string()).or_insert(0);
        *entry = entry.saturating_add(1);
        (*entry, *entry == 1)
    }

    /// Ignoré définitivement après 2 échecs.
    pub fn is_ignored(&self, path: &str) -> bool {
        self.counts.get(path).copied().unwrap_or(0) >= 2
    }
}

/// Scanne les répertoires candidats hors thread GL et retourne la liste triée (max 32).
pub fn scan_photo_candidates(
    internal_photos_dir: &Path,
    external_dirs: &[&Path],
    tracker: &SlideshowFailureTracker,
) -> Vec<SlideCandidate> {
    let mut out = Vec::new();
    let mut seen_stems = HashSet::new();

    if let Ok(rd) = std::fs::read_dir(internal_photos_dir) {
        for ent in rd.flatten() {
            if out.len() >= MAX_SLIDESHOW_PHOTOS {
                break;
            }
            let path = ent.path();
            if !path.is_file() {
                continue;
            }
            let name = ent.file_name().to_string_lossy().to_string();
            if let Some(stem) = name.strip_suffix(".raw_rgba") {
                let full = path.to_string_lossy().to_string();
                if tracker.is_ignored(&full) {
                    continue;
                }
                seen_stems.insert(stem.to_ascii_lowercase());
                out.push(SlideCandidate {
                    display_name: stem.to_string(),
                    raw_rgba_path: Some(full),
                });
            }
        }
    }

    for dir in external_dirs {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for ent in rd.flatten() {
                if out.len() >= MAX_SLIDESHOW_PHOTOS {
                    break;
                }
                let path = ent.path();
                if !path.is_file() {
                    continue;
                }
                let name = ent.file_name().to_string_lossy().to_string();
                let low = name.to_ascii_lowercase();
                if low.ends_with(".jpg") || low.ends_with(".jpeg") || low.ends_with(".png") {
                    let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(&name);
                    if !seen_stems.contains(&stem.to_ascii_lowercase()) {
                        out.push(SlideCandidate {
                            display_name: name,
                            raw_rgba_path: None,
                        });
                    }
                }
            }
        }
    }

    out.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    out
}

/// Charge l'entrée correspondant à `slot` ; si un `.raw_rgba` est corrompu/tronqué,
/// journalise une seule fois via `ring_log`, incrémente son compteur et passe à la photo suivante.
pub fn resolve_slide_for_slot(
    candidates: &[SlideCandidate],
    slot: usize,
    tracker: &mut SlideshowFailureTracker,
) -> Option<LoadedSlide> {
    if candidates.is_empty() {
        return None;
    }
    let total = candidates.len();
    for offset in 0..total {
        let idx = (slot + offset) % total;
        let cand = &candidates[idx];
        match cand.raw_rgba_path.as_deref() {
            Some(raw_path) => {
                if tracker.is_ignored(raw_path) {
                    continue;
                }
                match std::fs::read(raw_path) {
                    Ok(bytes) if bytes.len() == RAW_RGBA_BYTES => {
                        return Some(LoadedSlide {
                            display_name: cand.display_name.clone(),
                            idx_1: idx + 1,
                            total,
                            rgba: Some((raw_path.to_string(), Arc::new(bytes))),
                        });
                    }
                    _ => {
                        let (_, log_once) = tracker.record_failure(raw_path);
                        if log_once {
                            crate::ring_log::push_log(
                                crate::ring_log::LogLevel::Warn,
                                808,
                                &format!("raw_rgba invalide: {}", cand.display_name),
                            );
                        }
                        continue;
                    }
                }
            }
            None => {
                return Some(LoadedSlide {
                    display_name: cand.display_name.clone(),
                    idx_1: idx + 1,
                    total,
                    rgba: None,
                });
            }
        }
    }
    None
}

struct WorkerState {
    desired_slot: usize,
    loaded_slot: Option<usize>,
    current: Option<LoadedSlide>,
}

struct WorkerSync {
    state: Mutex<WorkerState>,
    cv: Condvar,
}

static WORKER: OnceLock<Arc<WorkerSync>> = OnceLock::new();
static TEST_SLIDE_OVERRIDE: OnceLock<Mutex<Option<LoadedSlide>>> = OnceLock::new();

/// Injecte (ou efface) une diapositive déterministe en mémoire (tests / golden images Lot 10.9).
pub fn set_override_slide(slide: Option<LoadedSlide>) {
    let lock = TEST_SLIDE_OVERRIDE.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        *guard = slide;
    }
}

fn ensure_worker() -> &'static Arc<WorkerSync> {
    WORKER.get_or_init(|| {
        let sync = Arc::new(WorkerSync {
            state: Mutex::new(WorkerState {
                desired_slot: 0,
                loaded_slot: None,
                current: None,
            }),
            cv: Condvar::new(),
        });
        let worker_sync = sync.clone();
        let _ = std::thread::Builder::new()
            .name("gaia-photo-loader".into())
            .stack_size(128 * 1024)
            .spawn(move || {
                let mut tracker = SlideshowFailureTracker::new();
                let mut candidates: Vec<SlideCandidate> = Vec::new();
                let mut last_scan = Instant::now() - Duration::from_secs(30);
                let mut last_loaded_path = String::new();
                let mut last_loaded_buf: Option<Arc<Vec<u8>>> = None;

                loop {
                    let slot = {
                        let guard = worker_sync.state.lock().unwrap_or_else(|e| e.into_inner());
                        let need_rescan = last_scan.elapsed() >= Duration::from_secs(10);
                        if guard.loaded_slot == Some(guard.desired_slot) && !need_rescan {
                            let (g2, _) = worker_sync
                                .cv
                                .wait_timeout(guard, Duration::from_secs(10))
                                .unwrap_or_else(|e| e.into_inner());
                            g2.desired_slot
                        } else {
                            guard.desired_slot
                        }
                    };

                    if last_scan.elapsed() >= Duration::from_secs(10) || candidates.is_empty() {
                        let int_dir = Path::new(crate::paths::files_dir()).join("photos");
                        let ext1 = Path::new("/sdcard/Pictures/GAIA");
                        candidates = scan_photo_candidates(&int_dir, &[ext1, int_dir.as_path()], &tracker);
                        last_scan = Instant::now();
                    }

                    // Réutilise le buffer 3,6 Mo en RAM si la photo active n'a pas changé
                    let slide = if !candidates.is_empty() {
                        let idx = slot % candidates.len();
                        if let Some(ref p) = candidates[idx].raw_rgba_path {
                            if *p == last_loaded_path {
                                last_loaded_buf.as_ref().map(|arc| LoadedSlide {
                                    display_name: candidates[idx].display_name.clone(),
                                    idx_1: idx + 1,
                                    total: candidates.len(),
                                    rgba: Some((p.clone(), arc.clone())),
                                })
                            } else {
                                let loaded = resolve_slide_for_slot(&candidates, slot, &mut tracker);
                                if let Some(ref s) = loaded {
                                    if let Some((ref rp, ref arc)) = s.rgba {
                                        last_loaded_path = rp.clone();
                                        last_loaded_buf = Some(arc.clone());
                                    }
                                }
                                loaded
                            }
                        } else {
                            resolve_slide_for_slot(&candidates, slot, &mut tracker)
                        }
                    } else {
                        None
                    };

                    if let Ok(mut guard) = worker_sync.state.lock() {
                        guard.loaded_slot = Some(slot);
                        guard.current = slide;
                    }
                }
            });
        sync
    })
}

/// Appelé depuis le thread GL (non-bloquant `try_lock`, 0 I/O disque).
pub fn poll_slide_nonblocking(desired_slot: usize) -> Option<LoadedSlide> {
    if let Some(lock) = TEST_SLIDE_OVERRIDE.get() {
        if let Ok(guard) = lock.try_lock() {
            if let Some(ref slide) = *guard {
                return Some(slide.clone());
            }
        }
    }
    let sync = ensure_worker();
    let mut guard = sync.state.try_lock().ok()?;
    if guard.desired_slot != desired_slot {
        guard.desired_slot = desired_slot;
        sync.cv.notify_one();
    }
    guard.current.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_raw_rgba_is_logged_once_and_skipped_to_next_valid_photo() {
        let dir = std::env::temp_dir().join("gaia_test_slideshow_corrupt");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let bad_path = dir.join("01_corrupt.raw_rgba");
        let good_path = dir.join("02_valid.raw_rgba");
        std::fs::write(&bad_path, b"truncated").unwrap();
        std::fs::write(&good_path, vec![42u8; RAW_RGBA_BYTES]).unwrap();

        let mut tracker = SlideshowFailureTracker::new();
        let cands = scan_photo_candidates(&dir, &[], &tracker);
        assert_eq!(cands.len(), 2);

        // Slot 0 pointe sur 01_corrupt -> doit journaliser 1 fois et basculer sur 02_valid
        let s1 = resolve_slide_for_slot(&cands, 0, &mut tracker).expect("fallback to valid");
        assert_eq!(s1.display_name, "02_valid");
        assert!(!tracker.is_ignored(&bad_path.to_string_lossy()));

        // 2e tentative sur 01_corrupt -> compteur atteint 2 -> ignoré définitivement
        let s2 = resolve_slide_for_slot(&cands, 0, &mut tracker).expect("fallback to valid");
        assert_eq!(s2.display_name, "02_valid");
        assert!(tracker.is_ignored(&bad_path.to_string_lossy()));

        let cands_after = scan_photo_candidates(&dir, &[], &tracker);
        assert_eq!(cands_after.len(), 1);
        assert_eq!(cands_after[0].display_name, "02_valid");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
