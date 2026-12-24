//! GAIA-TV OS — Exécuteur de commandes vocales 100 % locales hors-cloud (Lot 18.1)
//! Relié à `gaia_companion::intent::parse_local_intent` (Levenshtein + navigation + profils).
//! Partagé entre le pont JNI Android (`RecognizerIntent.EXTRA_PREFER_OFFLINE`) et `GET /api/intent`.

use crate::PENDING_JAVA_CMDS;
use gaia_companion::intent::{parse_local_intent, LocalIntent};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

#[cfg(not(target_os = "android"))]
static HOST_PENDING_CMD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[inline]
fn set_pending_nav_cmd(cmd: u32) {
    #[cfg(target_os = "android")]
    crate::REMOTE_PENDING_CMD.store(cmd, Ordering::Relaxed);
    #[cfg(not(target_os = "android"))]
    HOST_PENDING_CMD.store(cmd, Ordering::Relaxed);
}

#[cfg(test)]
#[inline]
fn get_pending_nav_cmd() -> u32 {
    #[cfg(target_os = "android")]
    {
        crate::REMOTE_PENDING_CMD.load(Ordering::Relaxed)
    }
    #[cfg(not(target_os = "android"))]
    {
        HOST_PENDING_CMD.load(Ordering::Relaxed)
    }
}

static VOICE_TOTAL_QUERIES: AtomicU64 = AtomicU64::new(0);
static VOICE_LAST_LATENCY_US: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceExecReport {
    pub ok: bool,
    pub action: String,
    pub latency_us: u64,
    pub offline_engine: &'static str,
}

impl VoiceExecReport {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"ok\":{},\"action\":\"{}\",\"latency_us\":{},\"offline\":true,\"engine\":\"{}\"}}",
            self.ok,
            self.action.replace('"', "'"),
            self.latency_us,
            self.offline_engine
        )
    }
}

pub fn voice_stats() -> (u64, u64) {
    (
        VOICE_TOTAL_QUERIES.load(Ordering::Relaxed),
        VOICE_LAST_LATENCY_US.load(Ordering::Relaxed),
    )
}

/// Parse et exécute immédiatement une requête vocale locale en respectant le profil actif.
pub fn execute_local_voice_query(raw: &str) -> VoiceExecReport {
    let t0 = Instant::now();
    let intent = parse_local_intent(raw);
    let policy = gaia_core::profiles::get_user_profile().policy();

    let (ok, action) = match intent {
        LocalIntent::Ritual(r) => {
            match r {
                "gaming" => {
                    crate::convars::apply_convar("gaia_target_fps", "60");
                    crate::convars::apply_convar("gaia_drc", "0");
                }
                "night" => {
                    crate::convars::apply_convar("gaia_drc", "1");
                    crate::convars::apply_convar("gaia_target_fps", "30");
                }
                _ => {
                    crate::convars::apply_convar("gaia_eq", "2");
                    crate::convars::apply_convar("gaia_virtual_bass", "1");
                    crate::convars::apply_convar("gaia_ambilight", "1");
                }
            }
            (true, format!("ritual:{}", r))
        }
        LocalIntent::LaunchDoom => {
            if !policy.allow_mature_games {
                crate::notif_toast::push(
                    "[Profil Enfant] Accès restreint (DOOM)",
                    crate::notif_toast::NotifKind::Warning,
                );
                (false, "blocked:kid_profile".to_string())
            } else {
                set_pending_nav_cmd(10);
                (true, "launch:doom1".to_string())
            }
        }
        LocalIntent::SleepMinutes(m) => {
            crate::sleep_timer::set_minutes(m as u32);
            (true, format!("sleep:{}m", m))
        }
        LocalIntent::StopAirPlay => {
            gaia_companion::airplay::set_stopped();
            if let Ok(mut q) = PENDING_JAVA_CMDS.lock() {
                q.push_back("AIRPLAY_STOP".to_string());
            }
            (true, "airplay:stop".to_string())
        }
        LocalIntent::Kiosk(on) => {
            crate::convars::set_kiosk_mode(on);
            (true, format!("kiosk:{}", on))
        }
        LocalIntent::VolumePct(pct) => {
            let clamped = pct.min(policy.max_volume_pct);
            if let Ok(mut q) = PENDING_JAVA_CMDS.lock() {
                q.push_back(format!("VOL:{}", clamped));
            }
            (true, format!("volume:{}", clamped))
        }
        LocalIntent::SetTheme(t) => {
            let theme = match t {
                1 => crate::bento_renderer::DiurnalTheme::DanDaDan,
                2 => crate::bento_renderer::DiurnalTheme::DanDaDanV2,
                _ => crate::bento_renderer::DiurnalTheme::MontFuji,
            };
            crate::bento_renderer::set_diurnal_theme(theme);
            let _ = crate::gaia_persist::save_live_to_disk();
            (true, format!("theme:{}", t))
        }
        LocalIntent::SwitchHdmi(n) => {
            crate::ipc_ram::send_abstract_ipc(&format!("HDMI:HDMI{}", n));
            (true, format!("hdmi:{}", n))
        }
        LocalIntent::ResumeLast => {
            let recents = crate::gaia_persist::load_recent_targets();
            if let Some((label, target)) = recents.first() {
                if target.starts_with("HDMI:") || target.starts_with("APP:") || target.starts_with("WAD:") {
                    crate::ipc_ram::send_abstract_ipc(target);
                } else {
                    crate::ipc_ram::send_abstract_ipc(&format!("APP:{}", target));
                }
                (true, format!("resume:{}", label.replace('"', "'")))
            } else {
                (false, "resume:empty".to_string())
            }
        }
        LocalIntent::LaunchApp(pkg) => {
            crate::ipc_ram::send_abstract_ipc(&format!("APP:{}", pkg));
            (true, format!("app:{}", pkg))
        }
        LocalIntent::LaunchCloudGaming(prov) => {
            crate::ipc_ram::send_abstract_ipc(&format!("CLOUD_GAME:{}", prov));
            crate::notif_toast::push("[CLOUD] Xbox Game Pass", crate::notif_toast::NotifKind::Success);
            (true, format!("cloud:{}", prov))
        }
        LocalIntent::Navigate(dest) => {
            let cmd = match dest {
                "home" => 9,
                "menu" => 11,
                "hub" => 14,
                "chalk" => 17,
                "globe" => 24,
                "solar" => 31,
                "dlna" => 38,
                _ => 9,
            };
            set_pending_nav_cmd(cmd);
            (true, format!("nav:{}", dest))
        }
        LocalIntent::SetProfile(idx) => {
            let val = match idx {
                1 => "1",
                2 => "2",
                _ => "0",
            };
            crate::convars::apply_convar("gaia_profile", val);
            (true, format!("profile:{}", idx))
        }
        LocalIntent::Unknown => (false, "unknown".to_string()),
    };

    let latency_us = t0.elapsed().as_micros() as u64;
    VOICE_TOTAL_QUERIES.fetch_add(1, Ordering::Relaxed);
    VOICE_LAST_LATENCY_US.store(latency_us, Ordering::Relaxed);

    if ok {
        crate::notif_toast::push(&format!("[Voix] {}", action), crate::notif_toast::NotifKind::Info);
    }

    VoiceExecReport {
        ok,
        action,
        latency_us,
        offline_engine: "gaia-intent-local-v1",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executes_local_theme_nav_sleep_and_profile_policies_under_500ms() {
        let r_theme = execute_local_voice_query("active Dan Da Dan V2");
        assert!(r_theme.ok);
        assert_eq!(r_theme.action, "theme:2");
        assert!(r_theme.latency_us < 500_000);
        assert!(r_theme.to_json().contains("\"offline\":true"));

        let r_globe = execute_local_voice_query("globe");
        assert!(r_globe.ok);
        assert_eq!(r_globe.action, "nav:globe");
        assert_eq!(get_pending_nav_cmd(), 24);

        let r_solar = execute_local_voice_query("système solaire");
        assert!(r_solar.ok);
        assert_eq!(r_solar.action, "nav:solar");
        assert_eq!(get_pending_nav_cmd(), 31);

        let r_chalk = execute_local_voice_query("ardoise");
        assert!(r_chalk.ok);
        assert_eq!(r_chalk.action, "nav:chalk");
        assert_eq!(get_pending_nav_cmd(), 17);

        let r_dlna = execute_local_voice_query("ouvre dlna");
        assert!(r_dlna.ok);
        assert_eq!(r_dlna.action, "nav:dlna");
        assert_eq!(get_pending_nav_cmd(), 38);

        let r_sleep = execute_local_voice_query("veille 30 min");
        assert!(r_sleep.ok);
        assert_eq!(r_sleep.action, "sleep:30m");

        // Contrôle parental profil Enfant
        let r_kid = execute_local_voice_query("profil enfant");
        assert!(r_kid.ok);
        assert_eq!(r_kid.action, "profile:1");

        let r_doom = execute_local_voice_query("lance doom");
        assert!(!r_doom.ok);
        assert_eq!(r_doom.action, "blocked:kid_profile");

        let r_vol = execute_local_voice_query("volume 90");
        assert!(r_vol.ok);
        assert_eq!(r_vol.action, "volume:55");

        // Restauration profil Adulte pour ne pas polluer les tests suivants
        let r_adult = execute_local_voice_query("profil adulte");
        assert!(r_adult.ok);
        assert_eq!(r_adult.action, "profile:0");

        let (total, last_us) = voice_stats();
        assert!(total >= 8);
        assert!(last_us < 500_000);
    }
}
