//! GAIA-TV OS — Watchdog Anti-Bootloop, Raccourci de Secours Matériel & IPC 100% RAM
//! - Watchdog : 3 crashs en < 10 s déclenchent le SafeModeMinimal ou le repli Launcher Constructeur.
//! - Raccourci Matériel : BACK (4) + VOLUME_DOWN (25) maintenus 5 s forcent la réinitialisation et le retour usine.
//! - IPC 100% RAM : Socket Unix dans l'espace de noms abstrait (\0gaia_tv_ipc) : 0 écriture flash eMMC.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const AKEYCODE_BACK: i32 = 4;
pub const AKEYCODE_VOLUME_DOWN: i32 = 25;
pub const BOOTLOOP_WINDOW_SECS: u64 = 10;
pub const BOOTLOOP_MAX_CRASHES: u8 = 3;
pub const PANIC_COMBO_HOLD: Duration = Duration::from_secs(5);
pub const ABSTRACT_IPC_NAME: &str = "gaia_tv_ipc";

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RecoveryMode {
    Normal,
    SafeModeMinimal,
    FallbackSystemLauncher,
}

pub struct BootWatchdog {
    pub consecutive_crashes: u8,
    pub mode: RecoveryMode,
    boot_instant: Instant,
    stable_marked: bool,
}

impl BootWatchdog {
    /// À appeler au tout début de l'initialisation native
    pub fn evaluate_boot(prev_crashes: u8, last_boot_epoch_s: u64) -> Self {
        let now_s = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let within_window = now_s.saturating_sub(last_boot_epoch_s) <= BOOTLOOP_WINDOW_SECS;
        let crashes = if within_window {
            prev_crashes.saturating_add(1)
        } else {
            1
        };

        let mode = if crashes > BOOTLOOP_MAX_CRASHES {
            RecoveryMode::FallbackSystemLauncher
        } else if crashes >= BOOTLOOP_MAX_CRASHES {
            RecoveryMode::SafeModeMinimal
        } else {
            RecoveryMode::Normal
        };

        log::info!(
            "GAIA-WATCHDOG-EVAL : Crashes={}, Mode={:?}, WithinWindow={}",
            crashes,
            mode,
            within_window
        );

        Self {
            consecutive_crashes: crashes,
            mode,
            boot_instant: Instant::now(),
            stable_marked: false,
        }
    }

    /// Marque le boot comme sain après 10s d'exécution stable (remet le compteur à 0)
    pub fn tick_stability(&mut self) -> bool {
        if !self.stable_marked && self.boot_instant.elapsed() >= Duration::from_secs(BOOTLOOP_WINDOW_SECS) {
            self.stable_marked = true;
            self.consecutive_crashes = 0;
            log::info!("GAIA-WATCHDOG-STABLE : 10s d'exécution stable atteintes, compteur de crashs remis à 0");
            return true; // Persister crash_count = 0 côté JNI / Prefs
        }
        false
    }
}

pub struct PanicKeyCombo {
    back_down: bool,
    vol_down: bool,
    hold_started: Option<Instant>,
    triggered: bool,
}

impl PanicKeyCombo {
    pub const fn new() -> Self {
        Self {
            back_down: false,
            vol_down: false,
            hold_started: None,
            triggered: false,
        }
    }

    /// Retourne `true` dès que BACK + VOL_DOWN sont maintenus 5 secondes continues
    pub fn on_key_event(&mut self, key_code: i32, is_down: bool) -> bool {
        if self.triggered {
            return false;
        }
        match key_code {
            AKEYCODE_BACK => self.back_down = is_down,
            AKEYCODE_VOLUME_DOWN => self.vol_down = is_down,
            _ => return false,
        }

        if self.back_down && self.vol_down {
            let start = self.hold_started.get_or_insert_with(Instant::now);
            if start.elapsed() >= PANIC_COMBO_HOLD {
                self.triggered = true;
                log::warn!("GAIA-PANIC-COMBO : BACK + VOL_DOWN maintenus 5s -> Déclenchement repli constructeur !");
                return true;
            }
        } else {
            self.hold_started = None;
        }
        false
    }

    pub fn reset(&mut self) {
        self.back_down = false;
        self.vol_down = false;
        self.hold_started = None;
        self.triggered = false;
    }
}

impl Default for PanicKeyCombo {
    fn default() -> Self {
        Self::new()
    }
}

// ─── Socket Unix Abstrait (\0gaia_tv_ipc) : 100% RAM, 0 écriture flash eMMC ───

#[cfg(unix)]
use std::io::Read;
#[cfg(unix)]
use std::os::unix::io::FromRawFd;
#[cfg(unix)]
use std::os::unix::net::UnixListener;

#[cfg(unix)]
pub struct RamOnlyIpc {
    listener: Option<UnixListener>,
    #[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
    buf: [u8; 256],
}

#[cfg(not(unix))]
pub struct RamOnlyIpc {
    #[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
    buf: [u8; 256],
}

impl RamOnlyIpc {
    #[cfg(unix)]
    pub fn bind_nonblocking() -> std::io::Result<Self> {
        // SAFETY: socket Unix abstrait POSIX avec longueur sun_path bornée et descripteur vérifié >= 0.
        unsafe {
            let fd = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM | libc::SOCK_NONBLOCK, 0);
            if fd < 0 {
                return Err(std::io::Error::last_os_error());
            }

            let mut addr: libc::sockaddr_un = std::mem::zeroed();
            addr.sun_family = libc::AF_UNIX as libc::sa_family_t;

            // Namespace abstrait : le 1er octet est 0 (\0)
            let socket_name = b"\0gaia_tv_ipc";
            std::ptr::copy_nonoverlapping(
                socket_name.as_ptr() as *const libc::c_char,
                addr.sun_path.as_mut_ptr(),
                socket_name.len(),
            );

            let addr_len = (std::mem::size_of::<libc::sa_family_t>() + socket_name.len()) as libc::socklen_t;
            if libc::bind(fd, &addr as *const _ as *const libc::sockaddr, addr_len) < 0 {
                let err = std::io::Error::last_os_error();
                libc::close(fd);
                return Err(err);
            }

            if libc::listen(fd, 4) < 0 {
                let err = std::io::Error::last_os_error();
                libc::close(fd);
                return Err(err);
            }

            let listener = UnixListener::from_raw_fd(fd);
            listener.set_nonblocking(true)?;

            log::info!("GAIA-IPC-SERVER : Socket abstrait @gaia_tv_ipc lié avec succès (100% RAM)");
            Ok(Self {
                listener: Some(listener),
                buf: [0u8; 256],
            })
        }
    }

    #[cfg(not(unix))]
    pub fn bind_nonblocking() -> std::io::Result<Self> {
        Ok(Self { buf: [0u8; 256] })
    }

    /// Draine les commandes entrantes sans bloquer le thread de rendu OpenGL
    pub fn poll_commands<F>(&mut self, mut on_line: F)
    where
        F: FnMut(&str),
    {
        #[cfg(unix)]
        {
            if let Some(ref listener) = self.listener {
                while let Ok((mut stream, _)) = listener.accept() {
                    let _ = stream.set_nonblocking(true);
                    if let Ok(n) = stream.read(&mut self.buf) {
                        if n > 0 {
                            if let Ok(cmd) = core::str::from_utf8(&self.buf[..n]) {
                                for line in cmd.lines() {
                                    let trimmed = line.trim();
                                    if !trimmed.is_empty() {
                                        log::info!("GAIA-IPC-CMD-RECEIVED : {}", trimmed);
                                        on_line(trimmed);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        #[cfg(not(unix))]
        {
            let _ = &mut on_line;
        }
    }
}
