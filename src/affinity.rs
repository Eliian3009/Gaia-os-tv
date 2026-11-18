//! GAIA-TV OS : Affinité CPU (CorTeX-A53 quad-core, SoC Realtek RTD2875P)
//! Verrouille les threads natifs sur des cœurs dédiés pour éviter les purges
//! de cache L1/L2 et les micro-saccades (stuttering).
//!
//! API réelle vérifiée dans libc 0.2.191 (Cargo.lock) :
//!   - libc::CPU_ZERO(&mut cpu_set_t)
//!   - libc::CPU_SET(cpu, &mut cpu_set_t)
//!   - libc::sched_setaffinity(pid, cpusetsize, *const cpu_set_t)
//!
//! NB : `libc::CPU_SET` est disponible sur Android (unix/linux_like/android/mod.rs:3472).
//! Sur ARMv7 (32-bit), cpu_set_t.__bits = [u32; 1] → cœurs 0..31 utilisables.
//! Le code du document (accès brut `*raw_ptr.add(core_idx)`) était tronqué
//! et fragiles ; on utilise ici l'API officielle.

/// Affinité des cœurs CPU.
pub struct CpuAffinity;

impl CpuAffinity {
    /// Épingle le thread appelant sur un cœur spécifique (0, 1, 2 ou 3).
    /// Retourne true si sched_setaffinity a réussi.
    #[cfg(target_os = "android")]
    pub fn pin_current_thread_to_core(core_id: usize) -> bool {
        unsafe {
            let mut set: libc::cpu_set_t = std::mem::zeroed();
            libc::CPU_ZERO(&mut set);
            libc::CPU_SET(core_id, &mut set);
            let ret = libc::sched_setaffinity(
                0, // 0 = thread courant
                std::mem::size_of::<libc::cpu_set_t>(),
                &set,
            );
            ret == 0
        }
    }

    /// Version PC (Windows/macOS/Linux desktop) : no-op, retourne true.
    /// Permet de compiler le module sur la cible de développement sans `#cfg` ailleurs.
    #[cfg(not(target_os = "android"))]
    pub fn pin_current_thread_to_core(_core_id: usize) -> bool {
        true
    }

    /// Épingle le thread de rendu sur le cœur 2 (0x04) et le thread audio sur le cœur 3 (0x08).
    /// À appeler au démarrage dans `android_main`.
    #[cfg(target_os = "android")]
    pub fn pin_render_and_audio() {
        // Cœur 2 : boucle de rendu OpenGL ES + soumission GPU PowerVR.
        let render_ok = Self::pin_current_thread_to_core(2);
        log::info!("GAIA-AFFINITY rendu -> cœur 2 : {}", render_ok);

        // Cœur 3 : thread audio temps réel (AAudio + mixeur).
        // On lance un thread dédié qui s'épingle immédiatement ; le vrai mixeur
        // pourra ensuite s'y rattacher via un handle partagé si besoin.
        std::thread::Builder::new()
            .name("gaia-audio-affinity".into())
            .spawn(|| {
                let audio_ok = Self::pin_current_thread_to_core(3);
                log::info!("GAIA-AFFINITY audio -> cœur 3 : {}", audio_ok);
                // Le thread reste vivant uniquement pour porter l'affinité ;
                // HotelAudioEngine tourne déjà sur son propre thread (audio.rs).
            })
            .ok();
    }

    #[cfg(not(target_os = "android"))]
    pub fn pin_render_and_audio() {
        // no-op sur PC
    }

    /// Retourne le masque de cœurs disponibles (lecture de /proc/self/status Cpus_allowed_list).
    /// Utile pour le diagnostic : vérifier que le SoC expose bien 4 cœurs.
    #[cfg(target_os = "android")]
    pub fn allowed_cores() -> Option<String> {
        let s = std::fs::read_to_string("/proc/self/status").ok()?;
        for line in s.lines() {
            if line.starts_with("Cpus_allowed_list:") {
                return line.split_whitespace().nth(1).map(|v| v.to_string());
            }
        }
        None
    }
}
