# -*- coding: utf-8 -*-
import os
import shutil

ROOT = r"C:\GAIA-TV\gaia-native"

def backup(filepath):
    bak = filepath + ".bak"
    if not os.path.exists(bak) and os.path.exists(filepath):
        shutil.copy2(filepath, bak)
        print(f"[OK] Backup créé : {bak}")

def append_screensaver_to_renderer():
    path = os.path.join(ROOT, "src", "renderer.rs")
    with open(path, "r", encoding="utf-8") as f:
        content = f.read()

    screensaver_code = r'''
// ============================================================================
// ÉCRAN DE VEILLE INTERACTIF MONDIAL (HORLOGE RÉELLE, CARTE MONDE, FLUX CONTINU)
// ============================================================================

#[derive(Clone, Copy, Debug)]
pub struct WorldNewsItem {
    pub city: &'static str,
    pub country: &'static str,
    pub map_rel: [f32; 2], // Position relative sur la carte du monde [0..1, 0..1]
    pub time_str: &'static str,
    pub tag: &'static str,
    pub headline: &'static str,
    pub detail: &'static str,
    pub accent_rgb: [f32; 4],
}

pub const WORLD_TELEMETRY_ITEMS: [WorldNewsItem; 6] = [
    WorldNewsItem {
        city: "TOKYO",
        country: "Japon",
        map_rel: [0.86, 0.62],
        time_str: "23:54",
        tag: "TECH / JEUX",
        headline: "Tokyo Game Show 2026 -- Demos Retro & Next-Gen",
        detail: "Presentation des nouveaux portages et remasters 32-bits.",
        accent_rgb: [0.95, 0.35, 0.25, 1.0], // Rouge / Corail Tokyo
    },
    WorldNewsItem {
        city: "QUEBEC",
        country: "Canada",
        map_rel: [0.24, 0.68],
        time_str: "09:54",
        tag: "METEO DIRECT",
        headline: "Tempete Moderee & Conditions Routieres Stables",
        detail: "Neige continue -1 C, visibilite 8 km, salage preventif.",
        accent_rgb: [0.25, 0.75, 0.95, 1.0], // Cyan Glacé Québec
    },
    WorldNewsItem {
        city: "PARIS",
        country: "France",
        map_rel: [0.49, 0.72],
        time_str: "15:54",
        tag: "CULTURE & ARTS",
        headline: "Exposition Retrogaming & Arts Numeriques",
        detail: "Retrospective arcade 90s et concert symphonique VGM.",
        accent_rgb: [0.95, 0.78, 0.20, 1.0], // Or Parisien
    },
    WorldNewsItem {
        city: "NEW YORK",
        country: "USA",
        map_rel: [0.27, 0.64],
        time_str: "09:54",
        tag: "INNOVATION",
        headline: "Tech Summit -- Systemes TV & IA Embarquee",
        detail: "Annonces sur les puces basse consommation et ray tracing.",
        accent_rgb: [0.30, 0.88, 0.55, 1.0], // Vert Émeraude NY
    },
    WorldNewsItem {
        city: "KYOTO",
        country: "Japon",
        map_rel: [0.84, 0.60],
        time_str: "23:54",
        tag: "ZEN & VOYAGE",
        headline: "Sanctuaire Fushimi Inari -- Nuit Zen & Erable Rouge",
        detail: "Illumination nocturne des mille torii et balade sonore.",
        accent_rgb: [0.95, 0.45, 0.65, 1.0], // Rose Cerisier Kyoto
    },
    WorldNewsItem {
        city: "GENEVE",
        country: "Suisse",
        map_rel: [0.51, 0.70],
        time_str: "15:54",
        tag: "CLIMAT & SCIENCE",
        headline: "Observatoire Spatial & Donnees Meteorologiques",
        detail: "Mise a jour des modeles satellitaires haute precision.",
        accent_rgb: [0.65, 0.45, 0.95, 1.0], // Violet Genève
    },
];

pub unsafe fn render_interactive_screensaver<FText>(
    gl: &glow::Context,
    batcher: &mut ZeroAllocUiBatcher,
    header: &mut ChalkLeftHeaderBuf,
    active_city_idx: usize,
    time_sec: f32,
    vp_w: f32,
    vp_h: f32,
    mut draw_text_fn: FText,
) where
    FText: FnMut(&str, f32, f32, f32, [f32; 4]),
{
    header.sync_datetime_if_changed();

    let city_idx = active_city_idx % WORLD_TELEMETRY_ITEMS.len();
    let cur_item = &WORLD_TELEMETRY_ITEMS[city_idx];

    gl.enable(glow::BLEND);
    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

    batcher.begin();

    // 1. Fond Ardoise Noble avec cadre craie
    batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.035, 0.042, 0.055, 1.0]);

    // 2. Colonne de Gauche : Cadre Horloge & Télémetrie
    let col_left_x = 72.0;
    let col_left_y = 120.0;
    let col_left_w = 460.0;
    let col_left_h = 840.0;
    batcher.push_px_quad(col_left_x, col_left_y, col_left_w, col_left_h, vp_w, vp_h, [0.06, 0.075, 0.095, 0.75]);
    batcher.push_px_quad(col_left_x, col_left_y, col_left_w, 2.0, vp_w, vp_h, [0.85, 0.78, 0.65, 0.45]);
    batcher.push_px_quad(col_left_x, col_left_y + col_left_h - 2.0, col_left_w, 2.0, vp_w, vp_h, [0.85, 0.78, 0.65, 0.35]);
    batcher.push_px_quad(col_left_x + 24.0, col_left_y + 310.0, col_left_w - 48.0, 1.5, vp_w, vp_h, [0.75, 0.70, 0.60, 0.30]);
    batcher.push_px_quad(col_left_x + 24.0, col_left_y + 570.0, col_left_w - 48.0, 1.5, vp_w, vp_h, [0.75, 0.70, 0.60, 0.30]);

    // 3. Zone Carte du Monde Centrale
    let map_x = 560.0;
    let map_y = 160.0;
    let map_w = 760.0;
    let map_h = 760.0;

    // Cadre de la carte avec grille de coordonnées
    batcher.push_px_quad(map_x, map_y, map_w, map_h, vp_w, vp_h, [0.048, 0.058, 0.075, 0.60]);
    batcher.push_px_quad(map_x, map_y + map_h * 0.50, map_w, 1.0, vp_w, vp_h, [0.55, 0.65, 0.80, 0.25]); // Équateur
    batcher.push_px_quad(map_x + map_w * 0.50, map_y, 1.0, map_h, vp_w, vp_h, [0.55, 0.65, 0.80, 0.25]); // Méridien

    // Tracé stylisé des continents vectoriels craie
    // Amérique du Nord
    batcher.push_px_quad(map_x + map_w * 0.16, map_y + map_h * 0.58, map_w * 0.18, map_h * 0.22, vp_w, vp_h, [0.35, 0.45, 0.55, 0.18]);
    // Amérique du Sud
    batcher.push_px_quad(map_x + map_w * 0.25, map_y + map_h * 0.20, map_w * 0.12, map_h * 0.30, vp_w, vp_h, [0.35, 0.45, 0.55, 0.18]);
    // Europe
    batcher.push_px_quad(map_x + map_w * 0.46, map_y + map_h * 0.65, map_w * 0.12, map_h * 0.16, vp_w, vp_h, [0.35, 0.45, 0.55, 0.22]);
    // Afrique
    batcher.push_px_quad(map_x + map_w * 0.47, map_y + map_h * 0.32, map_w * 0.16, map_h * 0.28, vp_w, vp_h, [0.35, 0.45, 0.55, 0.18]);
    // Asie
    batcher.push_px_quad(map_x + map_w * 0.60, map_y + map_h * 0.52, map_w * 0.30, map_h * 0.32, vp_w, vp_h, [0.35, 0.45, 0.55, 0.20]);
    // Australie
    batcher.push_px_quad(map_x + map_w * 0.78, map_y + map_h * 0.18, map_w * 0.12, map_h * 0.14, vp_w, vp_h, [0.35, 0.45, 0.55, 0.18]);

    // Points de toutes les villes mondiales sur la carte
    for (idx, it) in WORLD_TELEMETRY_ITEMS.iter().enumerate() {
        let px = map_x + it.map_rel[0] * map_w;
        let py = map_y + it.map_rel[1] * map_h;
        let is_cur = (idx == city_idx);
        let pt_col = if is_cur { it.accent_rgb } else { [0.65, 0.75, 0.85, 0.50] };
        let pt_sz = if is_cur { 10.0 } else { 5.0 };
        batcher.push_px_quad(px - pt_sz * 0.5, py - pt_sz * 0.5, pt_sz, pt_sz, vp_w, vp_h, pt_col);
    }

    // Réticule dynamique ciblant la ville active
    let pin_x = map_x + cur_item.map_rel[0] * map_w;
    let pin_y = map_y + cur_item.map_rel[1] * map_h;
    let pulse_rad = 16.0 + 6.0 * (time_sec * 3.5).sin().abs();
    batcher.push_px_quad(pin_x - pulse_rad, pin_y - 1.0, pulse_rad * 2.0, 2.0, vp_w, vp_h, cur_item.accent_rgb);
    batcher.push_px_quad(pin_x - 1.0, pin_y - pulse_rad, 2.0, pulse_rad * 2.0, vp_w, vp_h, cur_item.accent_rgb);

    // 4. Colonne de Droite : Cartes d'Information en Continu
    let col_right_x = 1350.0;
    let card_w = 498.0;
    let card_h = 186.0;
    let start_y = 120.0;
    let gutter = 28.0;

    for i in 0..4 {
        let it_idx = (city_idx + i) % WORLD_TELEMETRY_ITEMS.len();
        let item = &WORLD_TELEMETRY_ITEMS[it_idx];
        let card_y = start_y + (i as f32) * (card_h + gutter);
        let is_selected = (i == 0);

        if is_selected {
            // Bordure lumineuse dorée/cyan pour la carte active
            batcher.push_px_quad(col_right_x - 3.0, card_y - 3.0, card_w + 6.0, card_h + 6.0, vp_w, vp_h, item.accent_rgb);
            batcher.push_px_quad(col_right_x, card_y, card_w, card_h, vp_w, vp_h, [0.08, 0.10, 0.13, 0.95]);

            // Faisceau radar reliant le point sur la carte à la carte sélectionnée
            let card_target_y = card_y + card_h * 0.5;
            let beam_len = (col_right_x - pin_x).max(10.0);
            batcher.push_px_quad(pin_x, pin_y - 1.0, beam_len, 2.0, vp_w, vp_h, [item.accent_rgb[0], item.accent_rgb[1], item.accent_rgb[2], 0.65]);
        } else {
            batcher.push_px_quad(col_right_x, card_y, card_w, card_h, vp_w, vp_h, [0.05, 0.065, 0.085, 0.85]);
            batcher.push_px_quad(col_right_x, card_y, card_w, 1.5, vp_w, vp_h, [0.35, 0.40, 0.50, 0.35]);
        }
    }

    batcher.flush(gl);

    // 5. Textes et Typographie Écran de Veille (Lisibilité 3 mètres)
    // Horloge réelle en haut à gauche
    draw_text_fn(header.clock.as_str(), col_left_x + 28.0, col_left_y + 36.0, 2.45, [0.98, 0.96, 0.90, 1.0]);
    draw_text_fn(header.date.as_str(), col_left_x + 28.0, col_left_y + 115.0, 1.05, [0.92, 0.84, 0.65, 0.95]);
    draw_text_fn("QUEBEC (UTC-5) * 46.8 N 71.2 W", col_left_x + 28.0, col_left_y + 160.0, 0.85, [0.35, 0.80, 0.95, 0.92]);
    draw_text_fn(header.weather.as_str(), col_left_x + 28.0, col_left_y + 205.0, 0.92, [0.82, 0.88, 0.94, 0.95]);
    draw_text_fn("CONDITION : Neige moderee & Verglas surveille", col_left_x + 28.0, col_left_y + 245.0, 0.78, [0.75, 0.80, 0.85, 0.85]);

    // Bloc Télémétrie Système (Milieu Gauche)
    draw_text_fn("TELEMETRIE SYSTEME GAIA-TV", col_left_x + 28.0, col_left_y + 335.0, 0.90, [0.95, 0.78, 0.20, 1.0]);
    draw_text_fn("SOC : Realtek 4-Core A55 @ 1.5 GHz", col_left_x + 28.0, col_left_y + 375.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
    draw_text_fn("GPU : PowerVR BXE-4-32 (60 FPS Stable)", col_left_x + 28.0, col_left_y + 415.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
    draw_text_fn("RAM : 31.4 Mo PSS / 1.5 Go (98% Libre)", col_left_x + 28.0, col_left_y + 455.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
    draw_text_fn("RESEAU : Wi-Fi 6 * IP 192.168.2.16:5555", col_left_x + 28.0, col_left_y + 495.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
    draw_text_fn("ECRAN : 1920x1080 60Hz * Calibrage TCL 4K", col_left_x + 28.0, col_left_y + 535.0, 0.82, [0.85, 0.85, 0.85, 0.92]);

    // Navigation (Bas Gauche)
    draw_text_fn("CONTROLES TELECOMMANDE & MANETTE", col_left_x + 28.0, col_left_y + 600.0, 0.90, [0.95, 0.78, 0.20, 1.0]);
    draw_text_fn("[Haut / Bas]   Changer de ville & actualite", col_left_x + 28.0, col_left_y + 645.0, 0.82, [0.88, 0.88, 0.85, 0.90]);
    draw_text_fn("[OK / A]       Ouvrir la fiche detaillee", col_left_x + 28.0, col_left_y + 685.0, 0.82, [0.88, 0.88, 0.85, 0.90]);
    draw_text_fn("[Retour / Ech] Revenir a l'Ecran d'Accueil", col_left_x + 28.0, col_left_y + 725.0, 0.82, [0.88, 0.88, 0.85, 0.90]);

    // Titre de la Carte du Monde
    let map_title = format!("CARTE MONDIALE EN DIRECT -- REGION : {} ({})", cur_item.city, cur_item.country);
    draw_text_fn(&map_title, map_x + 24.0, map_y + 30.0, 0.88, cur_item.accent_rgb);

    // Textes dans les cartes d'actualités à droite
    for i in 0..4 {
        let it_idx = (city_idx + i) % WORLD_TELEMETRY_ITEMS.len();
        let item = &WORLD_TELEMETRY_ITEMS[it_idx];
        let card_y = start_y + (i as f32) * (card_h + gutter);

        let badge = format!("[{} * {} * {}]", item.city, item.time_str, item.tag);
        draw_text_fn(&badge, col_right_x + 24.0, card_y + 24.0, 0.85, item.accent_rgb);
        draw_text_fn(item.headline, col_right_x + 24.0, card_y + 64.0, 0.98, [0.98, 0.98, 0.98, 1.0]);
        draw_text_fn(item.detail, col_right_x + 24.0, card_y + 112.0, 0.82, [0.80, 0.82, 0.86, 0.90]);
    }
}
'''

    if "render_interactive_screensaver" not in content:
        content += "\n" + screensaver_code
        with open(path, "w", encoding="utf-8") as f:
            f.write(content)
        print("[OK] renderer.rs mis à jour avec render_interactive_screensaver")
    else:
        print("[SKIP] render_interactive_screensaver déjà présent dans renderer.rs")

append_screensaver_to_renderer()
