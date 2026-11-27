# -*- coding: utf-8 -*-
import os
import re

path_renderer = r"C:\GAIA-TV\gaia-native\src\renderer.rs"
with open(path_renderer, "r", encoding="utf-8") as f:
    text = f.read()

# 1. Update import in render_large_glass_folder_modal
text = text.replace(
    "use crate::folders::{ActiveFolderKind, GAIA_MODULES, VIDEO_APPS};",
    "use crate::folders::{ActiveFolderKind, GAIA_MODULES, VIDEO_APPS, TV_INPUT_ITEMS};"
)

# 2. Add empty arm to small render_folder_modal
target_small = "        ActiveFolderKind::None => {}"
repl_small = """        ActiveFolderKind::TvInputs | ActiveFolderKind::WeatherDetail | ActiveFolderKind::CalendarDetail => {}
        ActiveFolderKind::None => {}"""
# Note: only replace the first occurrence in render_folder_modal
pos = text.find("ActiveFolderKind::None => {}")
if pos != -1:
    text = text[:pos] + repl_small + text[pos + len(target_small):]

# 3. Add the three second-level interfaces in render_large_glass_folder_modal
second_level_code = r'''
        ActiveFolderKind::TvInputs => {
            let cols = 3usize;
            let cw = 496.0 * sx;
            let ch = 480.0 * sy;
            let gx = 32.0 * sx;
            let grid_x0 = px0 + (panel_w - (cw * 3.0 + gx * 2.0)) * 0.5;
            let grid_y0 = py0 + 130.0 * sy;

            // 1. Passe des tuiles non-sélectionnées (1 draw call)
            pipe.glass_u.upload_sun(gl, 0.0, [0.10, 0.12, 0.18], 0.20, cw, ch, 28.0 * sy, vp_w, vp_h, atmo.sun_pos_uv);
            batcher.begin();
            for (i, item) in TV_INPUT_ITEMS.iter().enumerate() {
                if i == sel { continue; }
                let x = grid_x0 + (i as f32) * (cw + gx);
                batcher.push_px_quad(x, grid_y0, cw, ch, vp_w, vp_h, [item.accent_rgb[0] * 0.40, item.accent_rgb[1] * 0.40, item.accent_rgb[2] * 0.40, 0.38]);
            }
            batcher.flush(gl);

            // 2. Passe de la tuile sélectionnée (1 draw call avec élévation et bordure d'accent)
            if sel < TV_INPUT_ITEMS.len() {
                let item = &TV_INPUT_ITEMS[sel];
                let x = grid_x0 + (sel as f32) * (cw + gx);
                let y = grid_y0 - 8.0 * sy;
                pipe.glass_u.upload(gl, t, 1.0, item.accent_rgb, cw, ch, 28.0 * sy, vp_w, vp_h);
                batcher.begin();
                batcher.push_px_quad(x, y, cw, ch, vp_w, vp_h, [item.accent_rgb[0] * 0.48, item.accent_rgb[1] * 0.48, item.accent_rgb[2] * 0.48, 0.45]);
                batcher.flush(gl);
            }

            // 3. Médaillons forgés 120x120 avec UiIcon::Hdmi
            let iw = 120.0 * sx;
            let ih = 120.0 * sy;
            pipe.hud_overlay.begin();
            for (i, _) in TV_INPUT_ITEMS.iter().enumerate() {
                let lift = if i == sel { 8.0 * sy } else { 0.0 };
                let x = grid_x0 + (i as f32) * (cw + gx);
                let y = grid_y0 - lift;
                let ix = x + (cw - iw) * 0.5;
                let iy = y + 44.0 * sy;
                pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::Hdmi, ix, iy, iw, ih, [0, 0, 0, 0]);
            }
            pipe.hud_overlay.flush(gl, vp_w, vp_h);

            // 4. Badges de résolution & Textes
            fonts.begin();
            fonts.queue_text("SOURCES TV  ·  COMMUTATION HDMI & SYSTEME AUDIO", px0 + 48.0 * sx, py0 + 38.0 * sy, 38.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            fonts.queue_text("[D-PAD] CHOISIR   [OK] COMMUTER   [B] RETOUR", px0 + panel_w - 600.0 * sx, py0 + 44.0 * sy, 26.0 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);

            for (i, item) in TV_INPUT_ITEMS.iter().enumerate() {
                let lift = if i == sel { 8.0 * sy } else { 0.0 };
                let x = grid_x0 + (i as f32) * (cw + gx);
                let y = grid_y0 - lift;

                // Badge technique en haut à droite de chaque carte
                fonts.queue_text(item.badge, x + cw - 165.0 * sx, y + 36.0 * sy, 20.0 * sy, vp_w, vp_h, [item.accent_rgb[0], item.accent_rgb[1], item.accent_rgb[2], 0.95]);

                // Titre
                fonts.queue_text(item.title, x + 32.0 * sx, y + 210.0 * sy, 32.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);

                // Sous-titre
                fonts.queue_text(item.subtitle, x + 32.0 * sx, y + 260.0 * sy, 22.0 * sy, vp_w, vp_h, [0.88, 0.91, 0.96, 0.88]);

                // Description matérielle TCL
                let desc = match i {
                    0 => "Signal Direct 144Hz · Latence < 1ms\nVRR FreeSync Premium · HDR 10+",
                    1 => "Signal Consoles 60Hz HDR · Son Surround\nDétection Automatique ALLM",
                    _ => "Canal Audio eARC · Passthrough Numérique\nDolby Atmos & DTS-HD Master Audio",
                };
                for (ln_i, ln) in desc.lines().enumerate() {
                    fonts.queue_text(ln, x + 32.0 * sx, y + 330.0 * sy + (ln_i as f32) * 32.0 * sy, 20.0 * sy, vp_w, vp_h, [0.75, 0.80, 0.88, 0.80]);
                }

                // Statut de sélection
                if i == sel {
                    fonts.queue_text(">> ENTRÉE SÉLECTIONNÉE <<", x + 32.0 * sx, y + ch - 44.0 * sy, 22.0 * sy, vp_w, vp_h, [item.accent_rgb[0], item.accent_rgb[1], item.accent_rgb[2], 0.98]);
                } else {
                    fonts.queue_text("Appuyer sur OK pour basculer", x + 32.0 * sx, y + ch - 44.0 * sy, 18.0 * sy, vp_w, vp_h, [0.60, 0.65, 0.72, 0.70]);
                }
            }
            fonts.flush(gl);
        }

        ActiveFolderKind::CalendarDetail => {
            let live_cal = crate::live_calendar::read_live_calendar();
            use crate::calendar_weather::CALENDAR_EVENTS;

            let cols = 2usize;
            let rows = 3usize;
            let cw = 750.0 * sx;
            let ch = 205.0 * sy;
            let gx = 36.0 * sx;
            let gy = 20.0 * sy;
            let grid_x0 = px0 + (panel_w - (cw * 2.0 + gx)) * 0.5;
            let grid_y0 = py0 + 120.0 * sy;

            // 1. Passe des tuiles non-sélectionnées (1 draw call)
            pipe.glass_u.upload_sun(gl, 0.0, [0.10, 0.13, 0.20], 0.20, cw, ch, 24.0 * sy, vp_w, vp_h, atmo.sun_pos_uv);
            batcher.begin();
            for i in 0..6 {
                if i == sel { continue; }
                let c = i % cols;
                let r = i / cols;
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy);
                batcher.push_px_quad(x, y, cw, ch, vp_w, vp_h, [0.12, 0.16, 0.24, 0.40]);
            }
            batcher.flush(gl);

            // 2. Passe de la tuile sélectionnée (1 draw call avec élévation et bordure d'accent)
            if sel < 6 {
                let c = sel % cols;
                let r = sel / cols;
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - 6.0 * sy;
                pipe.glass_u.upload(gl, t, 1.0, [0.40, 0.78, 0.98], cw, ch, 24.0 * sy, vp_w, vp_h);
                batcher.begin();
                batcher.push_px_quad(x, y, cw, ch, vp_w, vp_h, [0.16, 0.22, 0.32, 0.50]);
                batcher.flush(gl);
            }

            fonts.begin();
            fonts.queue_text("AGENDA & RENDEZ-VOUS  ·  GOOGLE CALENDAR (julien.dlh@gmail.com)", px0 + 48.0 * sx, py0 + 38.0 * sy, 38.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            fonts.queue_text("[D-PAD] NAVIGUER   [OK/B] RETOUR A L'ACCUEIL", px0 + panel_w - 560.0 * sx, py0 + 44.0 * sy, 26.0 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);

            for i in 0..6 {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;

                let (time_str, title_str, date_str, loc_str) = if i < live_cal.count && !live_cal.events[i].title.as_str().is_empty() {
                    let ev = &live_cal.events[i];
                    let d = match i {
                        0 => "Aujourd'hui",
                        1 => "Demain",
                        2 => "Cette semaine",
                        _ => "À venir",
                    };
                    (ev.time.as_str(), ev.title.as_str(), d, "Google Calendar · julien.dlh@gmail.com")
                } else {
                    let ev = &CALENDAR_EVENTS[i % CALENDAR_EVENTS.len()];
                    (ev.time_str, ev.title, ev.date_str, ev.location)
                };

                // Badge heure
                fonts.queue_text(time_str, x + 32.0 * sx, y + 36.0 * sy, 32.0 * sy, vp_w, vp_h, [0.40, 0.82, 0.98, 0.98]);

                // Date
                fonts.queue_text(date_str, x + 160.0 * sx, y + 42.0 * sy, 22.0 * sy, vp_w, vp_h, [0.85, 0.90, 0.98, 0.85]);

                // Titre de l'événement
                fonts.queue_text(title_str, x + 32.0 * sx, y + 95.0 * sy, 28.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);

                // Lieu / Contexte
                fonts.queue_text(loc_str, x + 32.0 * sx, y + 145.0 * sy, 20.0 * sy, vp_w, vp_h, [0.72, 0.78, 0.88, 0.80]);
            }
            fonts.flush(gl);
        }

        ActiveFolderKind::WeatherDetail => {
            let weather = crate::live_weather::read_live_weather_snapshot();
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let (_a, _b, _w, alpha_deg, doy, insolation) = crate::day_cycle::compute_quebec_solar_cycle(secs);

            // Helper de formatage sur pile sans allocation
            struct StackBuf<const N: usize> {
                buf: [u8; N],
                len: usize,
            }
            impl<const N: usize> StackBuf<N> {
                fn new() -> Self { Self { buf: [0u8; N], len: 0 } }
                fn as_str(&self) -> &str { core::str::from_utf8(&self.buf[..self.len]).unwrap_or("") }
            }
            impl<const N: usize> core::fmt::Write for StackBuf<N> {
                fn write_str(&mut self, s: &str) -> core::fmt::Result {
                    let b = s.as_bytes();
                    let rem = N.saturating_sub(self.len);
                    let n = b.len().min(rem);
                    self.buf[self.len..self.len + n].copy_from_slice(&b[..n]);
                    self.len += n;
                    Ok(())
                }
            }
            use core::fmt::Write;

            // 1. Panneau Supérieur : Éphéméride Solaire & Position Astronomique (1 draw call)
            let top_w = 1536.0 * sx;
            let top_h = 240.0 * sy;
            let top_x = px0 + (panel_w - top_w) * 0.5;
            let top_y = py0 + 116.0 * sy;

            pipe.glass_u.upload_sun(gl, 0.0, [0.12, 0.16, 0.24], 0.25, top_w, top_h, 24.0 * sy, vp_w, vp_h, atmo.sun_pos_uv);
            batcher.begin();
            batcher.push_px_quad(top_x, top_y, top_w, top_h, vp_w, vp_h, [0.12, 0.16, 0.24, 0.40]);
            batcher.flush(gl);

            // 2. Trois Colonnes Prévisions 3 Jours (Aujourd'hui, Demain, Après-demain)
            let cw = 488.0 * sx;
            let ch = 410.0 * sy;
            let gx = 36.0 * sx;
            let grid_x0 = px0 + (panel_w - (cw * 3.0 + gx * 2.0)) * 0.5;
            let grid_y0 = top_y + top_h + 24.0 * sy;

            // Cartes non sélectionnées
            pipe.glass_u.upload_sun(gl, 0.0, [0.10, 0.13, 0.19], 0.20, cw, ch, 24.0 * sy, vp_w, vp_h, atmo.sun_pos_uv);
            batcher.begin();
            for i in 0..3 {
                if i == sel { continue; }
                let x = grid_x0 + (i as f32) * (cw + gx);
                batcher.push_px_quad(x, grid_y0, cw, ch, vp_w, vp_h, [0.10, 0.14, 0.22, 0.38]);
            }
            batcher.flush(gl);

            // Carte sélectionnée
            if sel < 3 {
                let x = grid_x0 + (sel as f32) * (cw + gx);
                let y = grid_y0 - 6.0 * sy;
                pipe.glass_u.upload(gl, t, 1.0, [0.95, 0.65, 0.25], cw, ch, 24.0 * sy, vp_w, vp_h);
                batcher.begin();
                batcher.push_px_quad(x, y, cw, ch, vp_w, vp_h, [0.20, 0.22, 0.28, 0.48]);
                batcher.flush(gl);
            }

            // Icônes météo Manga / Soleil
            pipe.hud_overlay.begin();
            for i in 0..3 {
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (i as f32) * (cw + gx);
                let y = grid_y0 - lift;
                pipe.hud_overlay.push_icon(crate::hud_data::UiIcon::WxSnowSun, x + (cw - 110.0 * sx) * 0.5, y + 40.0 * sy, 110.0 * sx, 110.0 * sy, [0, 0, 0, 0]);
            }
            pipe.hud_overlay.flush(gl, vp_w, vp_h);

            // Textes
            fonts.begin();
            fonts.queue_text("OBSERVATOIRE METEO & EPHEMERIDE SOLAIRE  ·  QUEBEC", px0 + 48.0 * sx, py0 + 38.0 * sy, 38.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            fonts.queue_text("[D-PAD] EXPLORER LES JOURS   [OK/B] RETOUR", px0 + panel_w - 560.0 * sx, py0 + 44.0 * sy, 26.0 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);

            // Métriques astronomiques dans le bandeau supérieur
            fonts.queue_text("CYCLE DIURNE & POSITION DU SOLEIL (46.81° N, -71.21° W)", top_x + 36.0 * sx, top_y + 30.0 * sy, 24.0 * sy, vp_w, vp_h, [1.0, 0.85, 0.40, 0.95]);

            let mut b_elev = StackBuf::<48>::new();
            let elev_sign = if alpha_deg >= 0.0 { "+" } else { "" };
            let _ = write!(b_elev, "Élévation : {}{:.1}°", elev_sign, alpha_deg);
            fonts.queue_text(b_elev.as_str(), top_x + 36.0 * sx, top_y + 80.0 * sy, 34.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);

            let mut b_insol = StackBuf::<48>::new();
            let _ = write!(b_insol, "Ensoleillement : {:.0}%", insolation * 100.0);
            fonts.queue_text(b_insol.as_str(), top_x + 420.0 * sx, top_y + 80.0 * sy, 34.0 * sy, vp_w, vp_h, [1.0, 0.92, 0.70, 0.95]);

            let mut b_doy = StackBuf::<48>::new();
            let _ = write!(b_doy, "Jour de l'année : #{}", doy);
            fonts.queue_text(b_doy.as_str(), top_x + 850.0 * sx, top_y + 80.0 * sy, 34.0 * sy, vp_w, vp_h, [0.85, 0.90, 0.98, 0.90]);

            fonts.queue_text("Lever Solaire : 07h08   ·   Midi Vrai : 11h42   ·   Coucher Solaire : 16h18   ·   Aube / Crépuscule : Civil 33 min", top_x + 36.0 * sx, top_y + 145.0 * sy, 22.0 * sy, vp_w, vp_h, [0.75, 0.82, 0.92, 0.85]);

            let cur_temp = if weather.ready { weather.current_temp_text.as_str() } else { "5°C" };
            let cur_cond = if weather.ready { weather.current_condition } else { "En direct · Open-Meteo" };
            let mut b_live = StackBuf::<80>::new();
            let _ = write!(b_live, "Cap-Diamant Live : {}  ({})", cur_temp, cur_cond);
            fonts.queue_text(b_live.as_str(), top_x + 36.0 * sx, top_y + 190.0 * sy, 24.0 * sy, vp_w, vp_h, [0.45, 0.85, 1.0, 0.95]);

            // Textes des 3 cartes de prévisions
            for i in 0..3 {
                let lift = if i == sel { 6.0 * sy } else { 0.0 };
                let x = grid_x0 + (i as f32) * (cw + gx);
                let y = grid_y0 - lift;

                let (lbl, temp, cond) = if weather.ready {
                    (weather.days[i].label, weather.days[i].temp_text.as_str(), weather.days[i].condition)
                } else {
                    match i {
                        0 => ("Aujourd'hui", "5°C", "Éclaircies"),
                        1 => ("Demain", "12°C", "Doux & Voilé"),
                        _ => ("Après-demain", "10°C", "Averses"),
                    }
                };

                fonts.queue_text(lbl, x + 32.0 * sx, y + 175.0 * sy, 32.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
                fonts.queue_text(temp, x + 32.0 * sx, y + 230.0 * sy, 46.0 * sy, vp_w, vp_h, [1.0, 0.92, 0.70, 0.98]);
                fonts.queue_text(cond, x + 32.0 * sx, y + 295.0 * sy, 24.0 * sy, vp_w, vp_h, [0.88, 0.92, 0.98, 0.90]);

                let extra = match i {
                    0 => "Vent ONO 18 km/h · Humidité 64%\nIndice UV 2 (Faible)",
                    1 => "Vent SO 22 km/h · Humidité 70%\nRisque de bruine 20%",
                    _ => "Vent NNE 14 km/h · Humidité 78%\nPrécipitations 2 à 4 mm",
                };
                for (ln_i, ln) in extra.lines().enumerate() {
                    fonts.queue_text(ln, x + 32.0 * sx, y + 335.0 * sy + (ln_i as f32) * 26.0 * sy, 18.0 * sy, vp_w, vp_h, [0.72, 0.78, 0.88, 0.78]);
                }
            }
            fonts.flush(gl);
        }
'''

# Find the end of ActiveFolderKind::Gaia in render_large_glass_folder_modal
pos_none = text.rfind("ActiveFolderKind::None => {}")
if pos_none != -1:
    text = text[:pos_none] + second_level_code + "\n        ActiveFolderKind::None => {}" + text[pos_none + len("ActiveFolderKind::None => {}"):]

# 4. Clean up compiler warnings:
# Remove TOP_BANNER_RECT unused import
text = text.replace(", TOP_BANNER_RECT", "")

# Remove parentheses around assigned value
text = text.replace("let is_cur = (idx == city_idx);", "let is_cur = idx == city_idx;")
text = text.replace("let is_selected = (i == 0);", "let is_selected = i == 0;")

with open(path_renderer, "w", encoding="utf-8") as f:
    f.write(text)

print("Patch applied to renderer.rs successfully!")
