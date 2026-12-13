//! GAIA-TV OS — Contrôle HDMI-CEC, Volume eARC & Domotique Salon (`src/cec.rs`, Lot 10.10)

use crate::app_shell::FixedText48;

/// Paramètres atmosphériques légers (< 10 ALU)
#[derive(Clone, Copy, Debug)]
pub struct AtmoLightConfig {
    pub valley_mist: f32,
    pub lunar_rim: f32,
}

impl Default for AtmoLightConfig {
    fn default() -> Self {
        Self {
            valley_mist: 0.24,
            lunar_rim: 0.40,
        }
    }
}

/// Domotique Home Assistant / Matter & Caméra PiP MediaCodec
#[derive(Clone, Copy)]
pub struct SmartHomeEntity {
    pub name: &'static str,
    pub active: bool,
    pub value_c_or_pct: i16,
}

#[derive(Clone, Copy, Default)]
pub struct CameraPipState {
    pub open: bool,
    pub source_name: FixedText48,
}

/// HDMI-CEC & Volume eARC OSD
#[derive(Clone, Copy, Debug)]
pub struct CecEarcState {
    pub volume_pct: u8,
    pub muted: bool,
    pub active_hdmi: u8,
    pub osd_timer_sec: f32,
}

impl Default for CecEarcState {
    fn default() -> Self {
        Self {
            volume_pct: 42,
            muted: false,
            active_hdmi: 1,
            osd_timer_sec: 0.0,
        }
    }
}

impl CecEarcState {
    pub fn adjust_volume(&mut self, delta: i8) {
        let v = (self.volume_pct as i16 + delta as i16).clamp(0, 100) as u8;
        self.volume_pct = v;
        self.muted = v == 0;
        self.osd_timer_sec = 2.4;
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        self.osd_timer_sec = 2.4;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cec_earc_clamp_and_toggle_mute() {
        let mut cec = CecEarcState::default();
        assert_eq!(cec.volume_pct, 42);
        assert!(!cec.muted);

        cec.adjust_volume(100);
        assert_eq!(cec.volume_pct, 100);
        assert!(!cec.muted);
        assert!((cec.osd_timer_sec - 2.4).abs() < 1e-6);

        cec.adjust_volume(-127);
        assert_eq!(cec.volume_pct, 0);
        assert!(cec.muted);

        cec.adjust_volume(15);
        assert_eq!(cec.volume_pct, 15);
        assert!(!cec.muted);

        cec.osd_timer_sec = 0.0;
        cec.toggle_mute();
        assert!(cec.muted);
        assert!((cec.osd_timer_sec - 2.4).abs() < 1e-6);

        cec.toggle_mute();
        assert!(!cec.muted);
    }
}
