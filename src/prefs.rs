//! GAIA-TV OS — Préférences utilisateur légères (i18n, Onboarding, Profil HDMI)
//! Persistance dans `gaia_prefs.txt` et `hdmi_brand.txt` (pour HdmiController.java).

#![allow(dead_code)]

use std::sync::{Mutex, OnceLock};
use gaia_core::i18n::{self, Lang};
use gaia_core::onboarding::{HdmiBrand, OnboardingState};
use gaia_core::profiles::{self, UserProfile};

static PREFS: OnceLock<Mutex<OnboardingState>> = OnceLock::new();

fn store() -> &'static Mutex<OnboardingState> {
    PREFS.get_or_init(|| Mutex::new(OnboardingState::default()))
}

#[cfg(target_os = "android")]
fn prefs_path() -> &'static str { "/data/data/org.gaiatv.gaia/files/gaia_prefs.txt" }
#[cfg(not(target_os = "android"))]
fn prefs_path() -> &'static str { "gaia_prefs.txt" }

#[cfg(target_os = "android")]
fn hdmi_brand_path() -> &'static str { "/data/data/org.gaiatv.gaia/files/hdmi_brand.txt" }
#[cfg(not(target_os = "android"))]
fn hdmi_brand_path() -> &'static str { "hdmi_brand.txt" }

pub fn load_from_disk() {
    let Ok(raw) = std::fs::read_to_string(prefs_path()) else {
        // Premier démarrage si absent : activer l'onboarding
        let mut g = store().lock().unwrap_or_else(|e| e.into_inner());
        *g = OnboardingState::new_active();
        return;
    };
    let parsed = OnboardingState::from_persist_line(&raw);
    i18n::set_lang(parsed.lang);
    profiles::set_user_profile(parsed.selected_profile());
    if let Ok(mut g) = store().lock() {
        *g = parsed;
    }
}

pub fn save_to_disk(st: &OnboardingState) {
    let _ = std::fs::write(prefs_path(), st.to_persist_line());
    let _ = std::fs::write(hdmi_brand_path(), st.hdmi_brand.code());
}

#[inline]
pub fn get() -> OnboardingState {
    store().try_lock().map(|g| *g).unwrap_or_default()
}

pub fn set_lang(lang: Lang) {
    i18n::set_lang(lang);
    if let Ok(mut g) = store().lock() {
        g.lang = lang;
        save_to_disk(&g);
    }
}

pub fn set_hdmi_brand(brand: HdmiBrand) {
    if let Ok(mut g) = store().lock() {
        g.hdmi_brand = brand;
        save_to_disk(&g);
    }
}

pub fn handle_onboarding_action(action: &str) -> OnboardingState {
    let mut g = store().lock().unwrap_or_else(|e| e.into_inner());
    match action {
        "start" => g.start(),
        "next" => {
            g.next();
            if !g.is_active() {
                let c = g.selected_city();
                let email = crate::city_config::get().email().to_string();
                let _ = crate::city_config::apply_city(c.name, c.lat, c.lon, c.tz, &email);
                profiles::set_user_profile(g.selected_profile());
            }
        }
        "prev" => g.prev(),
        "cycle" => g.cycle_option(1),
        "skip" | "finish" => g.skip(),
        _ => {}
    }
    i18n::set_lang(g.lang);
    let snap = *g;
    save_to_disk(&snap);
    snap
}

pub fn prefs_json() -> String {
    let st = get();
    let prof = UserProfile::ALL[st.profile_idx.min(UserProfile::ALL.len() - 1)];
    format!(
        "{{\"lang\":\"{}\",\"onboarding_active\":{},\"onboarding_step\":\"{}\",\"hdmi_brand\":\"{}\",\"hdmi_label\":\"{}\",\"profile\":\"{}\"}}",
        st.lang.code(),
        st.is_active(),
        st.step_title(),
        st.hdmi_brand.code(),
        st.hdmi_brand.label(),
        prof.label()
    )
}
