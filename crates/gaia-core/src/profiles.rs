//! GAIA-TV OS — Multi-Profils & Contrôle Parental Matériel (#14, Phase E3)
//! Profils locaux sans cloud : Adulte, Enfant (plafond volume 55%, couvre-feu 21h, filtre jeux), Invité.

#![allow(dead_code)]

use std::sync::atomic::{AtomicU32, Ordering};

pub static ACTIVE_PROFILE: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserProfile {
    Adult = 0,
    Kid = 1,
    Guest = 2,
}

impl UserProfile {
    pub const ALL: [Self; 3] = [Self::Adult, Self::Kid, Self::Guest];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Adult => "Profil Adulte (Complet)",
            Self::Kid => "Profil Enfant (55% Vol)",
            Self::Guest => "Profil Invité (Salon)",
        }
    }

    pub const fn max_volume_pct(self) -> u8 {
        match self {
            Self::Adult => 100,
            Self::Kid => 55,
            Self::Guest => 75,
        }
    }

    pub const fn allow_mature_games(self) -> bool {
        !matches!(self, Self::Kid)
    }

    pub const fn is_bedtime_curfew(self, hour: u8) -> bool {
        matches!(self, Self::Kid) && (hour >= 21 || hour < 6)
    }

    pub fn next(self) -> Self {
        Self::ALL[((self as usize) + 1) % Self::ALL.len()]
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
}
