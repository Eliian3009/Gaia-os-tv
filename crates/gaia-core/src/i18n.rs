//! GAIA-TV OS — Internationalisation légère (FR / EN)
//! 0 allocation dynamique : tables statiques &'static str + AtomicU8.

#![allow(dead_code)]

use std::sync::atomic::{AtomicU8, Ordering};

pub static ACTIVE_LANG: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Lang {
    Fr = 0,
    En = 1,
}

impl Lang {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Fr => "fr",
            Self::En => "en",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Fr => "Français",
            Self::En => "English",
        }
    }

    pub fn from_code(s: &str) -> Self {
        let lower = s.trim();
        if lower.eq_ignore_ascii_case("en") || lower.eq_ignore_ascii_case("english") {
            Self::En
        } else {
            Self::Fr
        }
    }

    pub const fn toggle(self) -> Self {
        match self {
            Self::Fr => Self::En,
            Self::En => Self::Fr,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextKey {
    TileCalendar,
    TileWeather,
    TileVideos,
    TileGames,
    TileTvInputs,
    TileGaia,
    TileSettings,
    TilePhotos,
    OnboardingTitle,
    OnboardingStepLang,
    OnboardingStepCity,
    OnboardingStepProfile,
    OnboardingStepHdmi,
    OnboardingSkip,
    OnboardingNext,
    OnboardingFinish,
    ProfileAdult,
    ProfileKid,
    ProfileGuest,
    SettingsLang,
    SettingsHdmiBrand,
    HomeVideos,
    HomeGames,
    HomeModules,
    HomeSettings,
    HomeAppointments,
    HomeWeatherPrefix,
    HomeIndoor,
    HomeNetwork,
    HomeOnline,
    HomeOffline,
}

#[inline]
pub fn set_lang(lang: Lang) {
    ACTIVE_LANG.store(lang as u8, Ordering::Relaxed);
}

#[inline]
pub fn get_lang() -> Lang {
    match ACTIVE_LANG.load(Ordering::Relaxed) {
        1 => Lang::En,
        _ => Lang::Fr,
    }
}

#[inline]
pub fn toggle_lang() -> Lang {
    let next = get_lang().toggle();
    set_lang(next);
    next
}

#[inline]
pub fn t(key: TextKey) -> &'static str {
    tr(get_lang(), key)
}

pub const fn tr(lang: Lang, key: TextKey) -> &'static str {
    match (lang, key) {
        (Lang::Fr, TextKey::TileCalendar) => "AGENDA",
        (Lang::En, TextKey::TileCalendar) => "CALENDAR",
        (Lang::Fr, TextKey::TileWeather) => "METEO",
        (Lang::En, TextKey::TileWeather) => "WEATHER",
        (Lang::Fr, TextKey::TileVideos) => "VIDEOS",
        (Lang::En, TextKey::TileVideos) => "VIDEOS",
        (Lang::Fr, TextKey::TileGames) => "JEUX",
        (Lang::En, TextKey::TileGames) => "GAMES",
        (Lang::Fr, TextKey::TileTvInputs) => "ENTREES TV",
        (Lang::En, TextKey::TileTvInputs) => "TV INPUTS",
        (Lang::Fr, TextKey::TileGaia) => "GAIA",
        (Lang::En, TextKey::TileGaia) => "GAIA",
        (Lang::Fr, TextKey::TileSettings) => "REGLAGES",
        (Lang::En, TextKey::TileSettings) => "SETTINGS",
        (Lang::Fr, TextKey::TilePhotos) => "VEILLE ZEN",
        (Lang::En, TextKey::TilePhotos) => "ZEN AMBIENT",
        (Lang::Fr, TextKey::OnboardingTitle) => "BIENVENUE SUR GAIA-TV OS",
        (Lang::En, TextKey::OnboardingTitle) => "WELCOME TO GAIA-TV OS",
        (Lang::Fr, TextKey::OnboardingStepLang) => "1/4 · Langue de l'interface",
        (Lang::En, TextKey::OnboardingStepLang) => "1/4 · Interface Language",
        (Lang::Fr, TextKey::OnboardingStepCity) => "2/4 · Ville & Cycle Solaire",
        (Lang::En, TextKey::OnboardingStepCity) => "2/4 · City & Solar Cycle",
        (Lang::Fr, TextKey::OnboardingStepProfile) => "3/4 · Profil & Fluidite",
        (Lang::En, TextKey::OnboardingStepProfile) => "3/4 · Profile & Performance",
        (Lang::Fr, TextKey::OnboardingStepHdmi) => "4/4 · Profil TV HDMI",
        (Lang::En, TextKey::OnboardingStepHdmi) => "4/4 · TV HDMI Profile",
        (Lang::Fr, TextKey::OnboardingSkip) => "Passer",
        (Lang::En, TextKey::OnboardingSkip) => "Skip",
        (Lang::Fr, TextKey::OnboardingNext) => "Suivant",
        (Lang::En, TextKey::OnboardingNext) => "Next",
        (Lang::Fr, TextKey::OnboardingFinish) => "Terminer",
        (Lang::En, TextKey::OnboardingFinish) => "Finish",
        (Lang::Fr, TextKey::ProfileAdult) => "Profil Adulte (Complet)",
        (Lang::En, TextKey::ProfileAdult) => "Adult Profile (Full)",
        (Lang::Fr, TextKey::ProfileKid) => "Profil Enfant (55% Vol)",
        (Lang::En, TextKey::ProfileKid) => "Kid Profile (55% Vol)",
        (Lang::Fr, TextKey::ProfileGuest) => "Profil Invite (Salon)",
        (Lang::En, TextKey::ProfileGuest) => "Guest Profile (Living Room)",
        (Lang::Fr, TextKey::SettingsLang) => "Langue",
        (Lang::En, TextKey::SettingsLang) => "Language",
        (Lang::Fr, TextKey::SettingsHdmiBrand) => "Profil HDMI TV",
        (Lang::En, TextKey::SettingsHdmiBrand) => "TV HDMI Profile",
        (Lang::Fr, TextKey::HomeVideos) => "Vidéos",
        (Lang::En, TextKey::HomeVideos) => "Videos",
        (Lang::Fr, TextKey::HomeGames) => "Jeux",
        (Lang::En, TextKey::HomeGames) => "Games",
        (Lang::Fr, TextKey::HomeModules) => "Modules",
        (Lang::En, TextKey::HomeModules) => "Modules",
        (Lang::Fr, TextKey::HomeSettings) => "Paramètres",
        (Lang::En, TextKey::HomeSettings) => "Settings",
        (Lang::Fr, TextKey::HomeAppointments) => "Rendez-vous",
        (Lang::En, TextKey::HomeAppointments) => "Events",
        (Lang::Fr, TextKey::HomeWeatherPrefix) => "Météo",
        (Lang::En, TextKey::HomeWeatherPrefix) => "Weather",
        (Lang::Fr, TextKey::HomeIndoor) => "Maison",
        (Lang::En, TextKey::HomeIndoor) => "Home",
        (Lang::Fr, TextKey::HomeNetwork) => "Réseau",
        (Lang::En, TextKey::HomeNetwork) => "Network",
        (Lang::Fr, TextKey::HomeOnline) => "Connecté",
        (Lang::En, TextKey::HomeOnline) => "Online",
        (Lang::Fr, TextKey::HomeOffline) => "Hors ligne",
        (Lang::En, TextKey::HomeOffline) => "Offline",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lang_parse_and_toggle() {
        assert_eq!(Lang::from_code("en"), Lang::En);
        assert_eq!(Lang::from_code("English"), Lang::En);
        assert_eq!(Lang::from_code("fr"), Lang::Fr);
        assert_eq!(Lang::Fr.toggle(), Lang::En);
        assert_eq!(Lang::En.toggle(), Lang::Fr);
    }

    #[test]
    fn translations_differ_between_fr_and_en() {
        assert_eq!(tr(Lang::Fr, TextKey::TileGames), "JEUX");
        assert_eq!(tr(Lang::En, TextKey::TileGames), "GAMES");
        assert_eq!(tr(Lang::Fr, TextKey::TileSettings), "REGLAGES");
        assert_eq!(tr(Lang::En, TextKey::TileSettings), "SETTINGS");
        assert_eq!(tr(Lang::Fr, TextKey::HomeVideos), "Vidéos");
        assert_eq!(tr(Lang::En, TextKey::HomeVideos), "Videos");
        assert_eq!(tr(Lang::Fr, TextKey::HomeSettings), "Paramètres");
        assert_eq!(tr(Lang::En, TextKey::HomeSettings), "Settings");
        assert_eq!(tr(Lang::Fr, TextKey::HomeAppointments), "Rendez-vous");
        assert_eq!(tr(Lang::En, TextKey::HomeAppointments), "Events");
        assert_eq!(tr(Lang::Fr, TextKey::HomeOnline), "Connecté");
        assert_eq!(tr(Lang::En, TextKey::HomeOnline), "Online");
    }
}
