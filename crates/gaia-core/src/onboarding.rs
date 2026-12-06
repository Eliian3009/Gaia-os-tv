//! GAIA-TV OS — Assistant de premier démarrage & Profils HDMI multi-marques
//! Machine à états `Copy` sans allocation par frame.

#![allow(dead_code)]

use crate::i18n::{self, Lang, TextKey};
use crate::profiles::UserProfile;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum OnboardingStep {
    Language = 0,
    City = 1,
    Profile = 2,
    HdmiBrand = 3,
    Completed = 4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum HdmiBrand {
    Auto = 0,
    Tcl = 1,
    Sony = 2,
    Philips = 3,
    Hisense = 4,
    Samsung = 5,
    Generic = 6,
}

impl HdmiBrand {
    pub const ALL: [Self; 7] = [
        Self::Auto,
        Self::Tcl,
        Self::Sony,
        Self::Philips,
        Self::Hisense,
        Self::Samsung,
        Self::Generic,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Tcl => "tcl",
            Self::Sony => "sony",
            Self::Philips => "philips",
            Self::Hisense => "hisense",
            Self::Samsung => "samsung",
            Self::Generic => "generic",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (TvInputManager)",
            Self::Tcl => "TCL / Realtek",
            Self::Sony => "Sony Bravia",
            Self::Philips => "Philips Android TV",
            Self::Hisense => "Hisense VIDAA / Google TV",
            Self::Samsung => "Samsung / Tizen Bridge",
            Self::Generic => "Generic Android TV",
        }
    }

    pub fn from_code(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "tcl" => Self::Tcl,
            "sony" => Self::Sony,
            "philips" => Self::Philips,
            "hisense" => Self::Hisense,
            "samsung" => Self::Samsung,
            "generic" => Self::Generic,
            _ => Self::Auto,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CityPreset {
    pub name: &'static str,
    pub lat: f32,
    pub lon: f32,
    pub tz: &'static str,
}

pub const CITY_PRESETS: [CityPreset; 10] = [
    CityPreset { name: "Québec", lat: 46.8139, lon: -71.2080, tz: "America/Toronto" },
    CityPreset { name: "Paris", lat: 48.8566, lon: 2.3522, tz: "Europe/Paris" },
    CityPreset { name: "Montréal", lat: 45.5017, lon: -73.5673, tz: "America/Montreal" },
    CityPreset { name: "Lyon", lat: 45.7640, lon: 4.8357, tz: "Europe/Paris" },
    CityPreset { name: "Bruxelles", lat: 50.8503, lon: 4.3517, tz: "Europe/Brussels" },
    CityPreset { name: "Genève", lat: 46.2044, lon: 6.1432, tz: "Europe/Zurich" },
    CityPreset { name: "Londres", lat: 51.5074, lon: -0.1278, tz: "Europe/London" },
    CityPreset { name: "New York", lat: 40.7128, lon: -74.0060, tz: "America/New_York" },
    CityPreset { name: "Tokyo", lat: 35.6762, lon: 139.6503, tz: "Asia/Tokyo" },
    CityPreset { name: "Casablanca", lat: 33.5731, lon: -7.5898, tz: "Africa/Casablanca" },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnboardingState {
    pub step: OnboardingStep,
    pub lang: Lang,
    pub city_idx: usize,
    pub profile_idx: usize,
    pub hdmi_brand: HdmiBrand,
}

impl Default for OnboardingState {
    fn default() -> Self {
        Self {
            step: OnboardingStep::Completed,
            lang: Lang::Fr,
            city_idx: 0,
            profile_idx: 0,
            hdmi_brand: HdmiBrand::Auto,
        }
    }
}

impl OnboardingState {
    pub const fn new_active() -> Self {
        Self {
            step: OnboardingStep::Language,
            lang: Lang::Fr,
            city_idx: 0,
            profile_idx: 0,
            hdmi_brand: HdmiBrand::Auto,
        }
    }

    #[inline]
    pub const fn is_active(&self) -> bool {
        !matches!(self.step, OnboardingStep::Completed)
    }

    pub fn start(&mut self) {
        self.step = OnboardingStep::Language;
    }

    pub fn skip(&mut self) {
        self.step = OnboardingStep::Completed;
    }

    pub fn next(&mut self) {
        self.step = match self.step {
            OnboardingStep::Language => OnboardingStep::City,
            OnboardingStep::City => OnboardingStep::Profile,
            OnboardingStep::Profile => OnboardingStep::HdmiBrand,
            OnboardingStep::HdmiBrand | OnboardingStep::Completed => OnboardingStep::Completed,
        };
    }

    pub fn prev(&mut self) {
        self.step = match self.step {
            OnboardingStep::Language | OnboardingStep::Completed => OnboardingStep::Language,
            OnboardingStep::City => OnboardingStep::Language,
            OnboardingStep::Profile => OnboardingStep::City,
            OnboardingStep::HdmiBrand => OnboardingStep::Profile,
        };
    }

    pub fn cycle_option(&mut self, delta: i32) {
        match self.step {
            OnboardingStep::Language => {
                self.lang = self.lang.toggle();
                i18n::set_lang(self.lang);
            }
            OnboardingStep::City => {
                let n = CITY_PRESETS.len() as i32;
                self.city_idx = (self.city_idx as i32 + delta).rem_euclid(n) as usize;
            }
            OnboardingStep::Profile => {
                let n = UserProfile::ALL.len() as i32;
                self.profile_idx = (self.profile_idx as i32 + delta).rem_euclid(n) as usize;
            }
            OnboardingStep::HdmiBrand => {
                let n = HdmiBrand::ALL.len() as i32;
                let cur = self.hdmi_brand as i32;
                let next = (cur + delta).rem_euclid(n) as usize;
                self.hdmi_brand = HdmiBrand::ALL[next];
            }
            OnboardingStep::Completed => {}
        }
    }

    pub fn step_title(&self) -> &'static str {
        let key = match self.step {
            OnboardingStep::Language => TextKey::OnboardingStepLang,
            OnboardingStep::City => TextKey::OnboardingStepCity,
            OnboardingStep::Profile => TextKey::OnboardingStepProfile,
            OnboardingStep::HdmiBrand => TextKey::OnboardingStepHdmi,
            OnboardingStep::Completed => TextKey::OnboardingFinish,
        };
        i18n::tr(self.lang, key)
    }

    pub fn selected_city(&self) -> CityPreset {
        CITY_PRESETS[self.city_idx.min(CITY_PRESETS.len() - 1)]
    }

    pub fn selected_profile(&self) -> UserProfile {
        UserProfile::ALL[self.profile_idx.min(UserProfile::ALL.len() - 1)]
    }

    pub fn to_persist_line(&self) -> String {
        format!(
            "lang={}|done={}|hdmi={}|profile={}",
            self.lang.code(),
            if self.is_active() { 0 } else { 1 },
            self.hdmi_brand.code(),
            self.profile_idx
        )
    }

    pub fn from_persist_line(line: &str) -> Self {
        let mut st = Self::default();
        for part in line.trim().split('|') {
            if let Some(v) = part.strip_prefix("lang=") {
                st.lang = Lang::from_code(v);
            } else if let Some(v) = part.strip_prefix("done=") {
                st.step = if v == "0" { OnboardingStep::Language } else { OnboardingStep::Completed };
            } else if let Some(v) = part.strip_prefix("hdmi=") {
                st.hdmi_brand = HdmiBrand::from_code(v);
            } else if let Some(v) = part.strip_prefix("profile=") {
                if let Ok(idx) = v.parse::<usize>() {
                    st.profile_idx = idx.min(UserProfile::ALL.len() - 1);
                }
            }
        }
        st
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onboarding_wizard_progression_and_skip() {
        let mut ob = OnboardingState::new_active();
        assert!(ob.is_active());
        assert_eq!(ob.step, OnboardingStep::Language);
        ob.cycle_option(1);
        assert_eq!(ob.lang, Lang::En);
        ob.next();
        assert_eq!(ob.step, OnboardingStep::City);
        ob.cycle_option(1);
        assert_eq!(ob.selected_city().name, "Paris");
        ob.next();
        assert_eq!(ob.step, OnboardingStep::Profile);
        ob.next();
        assert_eq!(ob.step, OnboardingStep::HdmiBrand);
        ob.cycle_option(2);
        assert_eq!(ob.hdmi_brand, HdmiBrand::Sony);
        ob.next();
        assert!(!ob.is_active());

        let mut ob2 = OnboardingState::new_active();
        ob2.skip();
        assert!(!ob2.is_active());
    }

    #[test]
    fn persist_roundtrip() {
        let mut ob = OnboardingState::new_active();
        ob.lang = Lang::En;
        ob.hdmi_brand = HdmiBrand::Philips;
        ob.profile_idx = 1;
        ob.next();
        let line = ob.to_persist_line();
        let parsed = OnboardingState::from_persist_line(&line);
        assert_eq!(parsed.lang, Lang::En);
        assert_eq!(parsed.hdmi_brand, HdmiBrand::Philips);
        assert_eq!(parsed.profile_idx, 1);
        assert!(parsed.is_active());
    }
}
