//! GAIA-TV OS — Multi-Profils & Contrôle Parental Matériel (#14, Phase E3)
//! Profils locaux sans cloud : Adulte, Enfant (plafond volume 55%, couvre-feu 21h, filtre jeux), Invité.


use std::sync::atomic::{AtomicU32, Ordering};

pub static ACTIVE_PROFILE: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserProfile {
    Adult = 0,
    Kid = 1,
    Guest = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProfilePolicy {
    pub default_theme: u8,
    pub max_volume_pct: u8,
    pub curfew_start: Option<u8>,
    pub curfew_end: Option<u8>,
    pub allow_mature_games: bool,
    pub kiosk_restricted: bool,
}

impl UserProfile {
    pub const ALL: [Self; 3] = [Self::Adult, Self::Kid, Self::Guest];

    pub const fn policy(self) -> ProfilePolicy {
        match self {
            Self::Adult => ProfilePolicy {
                default_theme: 2,
                max_volume_pct: 100,
                curfew_start: None,
                curfew_end: None,
                allow_mature_games: true,
                kiosk_restricted: false,
            },
            Self::Kid => ProfilePolicy {
                default_theme: 0,
                max_volume_pct: 55,
                curfew_start: Some(21),
                curfew_end: Some(6),
                allow_mature_games: false,
                kiosk_restricted: true,
            },
            Self::Guest => ProfilePolicy {
                default_theme: 2,
                max_volume_pct: 75,
                curfew_start: None,
                curfew_end: None,
                allow_mature_games: true,
                kiosk_restricted: true,
            },
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Adult => "Profil Adulte (Complet)",
            Self::Kid => "Profil Enfant (55% Vol)",
            Self::Guest => "Profil Invité (Salon)",
        }
    }

    pub const fn max_volume_pct(self) -> u8 {
        self.policy().max_volume_pct
    }

    pub const fn allow_mature_games(self) -> bool {
        self.policy().allow_mature_games
    }

    pub const fn is_bedtime_curfew(self, hour: u8) -> bool {
        let pol = self.policy();
        match (pol.curfew_start, pol.curfew_end) {
            (Some(s), Some(e)) => hour >= s || hour < e,
            _ => false,
        }
    }

    pub fn next(self) -> Self {
        Self::ALL[((self as usize) + 1) % Self::ALL.len()]
    }
}

pub fn profile_status_json(hour: u8) -> String {
    let p = get_user_profile();
    let pol = p.policy();
    format!(
        "{{\"ok\":true,\"id\":{},\"label\":\"{}\",\"max_volume_pct\":{},\"allow_mature_games\":{},\"curfew_active\":{},\"default_theme\":{},\"kiosk_restricted\":{}}}",
        p as u32,
        p.label(),
        pol.max_volume_pct,
        pol.allow_mature_games,
        p.is_bedtime_curfew(hour),
        pol.default_theme,
        pol.kiosk_restricted
    )
}

fn active_profile_path() -> String {
    crate::paths::host_or_android_file("gaia_profile.txt")
}

pub fn save_active_profile_to_disk() {
    #[cfg(not(test))]
    {
        let id = ACTIVE_PROFILE.load(Ordering::Relaxed);
        let _ = std::fs::write(active_profile_path(), id.to_string());
    }
}

pub fn load_active_profile_from_disk() {
    if let Ok(raw) = std::fs::read_to_string(active_profile_path()) {
        if let Ok(id) = raw.trim().parse::<u32>() {
            let p = match id {
                1 => UserProfile::Kid,
                2 => UserProfile::Guest,
                _ => UserProfile::Adult,
            };
            set_user_profile(p);
        }
    }
}

#[inline]
pub fn set_user_profile(p: UserProfile) {
    ACTIVE_PROFILE.store(p as u32, Ordering::Relaxed);
}

#[inline]
pub fn get_user_profile() -> UserProfile {
    match ACTIVE_PROFILE.load(Ordering::Relaxed) {
        1 => UserProfile::Kid,
        2 => UserProfile::Guest,
        _ => UserProfile::Adult,
    }
}

#[inline]
pub fn cap_volume_for_profile(vol_pct: u8) -> u8 {
    vol_pct.min(get_user_profile().max_volume_pct())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_profile_limits_and_curfew() {
        set_user_profile(UserProfile::Kid);
        assert_eq!(cap_volume_for_profile(90), 55);
        assert!(!get_user_profile().allow_mature_games());
        assert!(get_user_profile().is_bedtime_curfew(22));
        assert!(!get_user_profile().is_bedtime_curfew(14));

        set_user_profile(UserProfile::Adult);
        assert_eq!(cap_volume_for_profile(90), 90);
        assert!(get_user_profile().allow_mature_games());
    }

    #[test]
    fn test_all_profile_policies_curfew_bounds_and_json() {
        assert_eq!(UserProfile::Adult.policy().max_volume_pct, 100);
        assert!(!UserProfile::Adult.policy().kiosk_restricted);
        assert_eq!(UserProfile::Guest.policy().max_volume_pct, 75);
        assert!(UserProfile::Guest.policy().kiosk_restricted);
        assert!(UserProfile::Guest.allow_mature_games());

        assert!(!UserProfile::Kid.is_bedtime_curfew(20));
        assert!(UserProfile::Kid.is_bedtime_curfew(21));
        assert!(UserProfile::Kid.is_bedtime_curfew(5));
        assert!(!UserProfile::Kid.is_bedtime_curfew(6));

        set_user_profile(UserProfile::Kid);
        let json = profile_status_json(22);
        assert!(json.contains("\"id\":1"));
        assert!(json.contains("\"max_volume_pct\":55"));
        assert!(json.contains("\"allow_mature_games\":false"));
        assert!(json.contains("\"curfew_active\":true"));
        set_user_profile(UserProfile::Adult);
    }
}
