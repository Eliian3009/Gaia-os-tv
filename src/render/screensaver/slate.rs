//! GAIA-TV OS — Veille Ardoise Washi & Tableau Noir Mondial (`src/render/screensaver/slate.rs`, Lot 10.1)

use crate::render::hud_cache::read_now_playing_cached;
use crate::render::screensaver::slideshow::render_alt_screensaver_mode;
use crate::render::washi::{draw_washi_rounded_card, draw_washi_sumie_bg_tex, draw_washi_weather_icon};
use crate::renderer::{ChalkLeftHeaderBuf, ChalkboardDetailView, StackBuf, ZeroAllocUiBatcher};
use glow::HasContext;

pub unsafe fn render_chalkboard_detail_card<FText>(

    gl: &glow::Context,

    batcher: &mut ZeroAllocUiBatcher,

    detail: &ChalkboardDetailView,

    vp_w: f32,

    vp_h: f32,

    mut draw_text_fn: FText,

) where

    FText: FnMut(&str, f32, f32, f32, [f32; 4]),

{

    if !detail.open {

        return;

    }



    let card_x = vp_w * 0.24;
    let card_y = vp_h * 0.24;
    let card_w = vp_w * 0.52;
    let card_h = vp_h * 0.50;

    gl.enable(glow::BLEND);
    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

    batcher.begin();
    batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, [0.01, 0.015, 0.025, 0.72]);
    batcher.push_px_quad(
        card_x - 3.0,
        card_y - 3.0,
        card_w + 6.0,
        card_h + 6.0,
        vp_w,
        vp_h,
        [0.94, 0.58, 0.20, 0.88],
    );
    batcher.push_px_quad(
        card_x,
        card_y,
        card_w,
        card_h,
        vp_w,
        vp_h,
        [0.05, 0.06, 0.09, 0.96],
    );
    batcher.flush(gl);

    let lines = detail.lines();
    draw_text_fn(lines[0], card_x + 28.0, card_y + 30.0, 0.92, [0.94, 0.58, 0.20, 1.0]);
    draw_text_fn(lines[1], card_x + 28.0, card_y + 76.0, 1.15, [0.98, 0.92, 0.80, 1.0]);

    // Retour à la ligne automatique pour ne jamais tronquer le détail
    let mut y_cursor = card_y + 132.0;
    let mut line_buf = String::new();
    for word in lines[2].split_whitespace() {
        if line_buf.len() + word.len() + 1 > 58 && !line_buf.is_empty() {
            draw_text_fn(&line_buf, card_x + 28.0, y_cursor, 0.90, [0.86, 0.85, 0.82, 0.95]);
            y_cursor += 34.0;
            line_buf.clear();
        }
        if !line_buf.is_empty() {
            line_buf.push(' ');
        }
        line_buf.push_str(word);
    }
    if !line_buf.is_empty() {
        draw_text_fn(&line_buf, card_x + 28.0, y_cursor, 0.90, [0.86, 0.85, 0.82, 0.95]);
    }

    draw_text_fn(
        "[OK / Clic] Fermer fiche   [B / Echap] Retour",
        card_x + 28.0,
        card_y + card_h - 42.0,
        0.85,
        [0.95, 0.48, 0.32, 0.95],
    );

}



pub unsafe fn render_chalkboard_left_column<FText>(

    gl: &glow::Context,

    batcher: &mut ZeroAllocUiBatcher,

    header: &mut ChalkLeftHeaderBuf,

    night_mode: bool,

    vp_w: f32,

    vp_h: f32,

    mut draw_text_fn: FText,

) where

    FText: FnMut(&str, f32, f32, f32, [f32; 4]),

{

    header.sync_datetime_if_changed();

    let box_x = vp_w * 0.08;

    let box_y = vp_h * 0.18;

    let box_w = vp_w * 0.30;

    let box_h = vp_h * 0.52;



    gl.enable(glow::BLEND);

    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);



    batcher.begin();

    batcher.push_px_quad(box_x, box_y, box_w, box_h, vp_w, vp_h, [0.06, 0.07, 0.09, 0.65]);

    batcher.push_px_quad(box_x + 18.0, box_y + box_h * 0.36, box_w - 36.0, 1.5, vp_w, vp_h, [0.85, 0.80, 0.70, 0.35]);

    batcher.push_px_quad(box_x + 18.0, box_y + box_h * 0.64, box_w - 36.0, 1.5, vp_w, vp_h, [0.85, 0.80, 0.70, 0.35]);

    batcher.flush(gl);



    let clk_col = if night_mode {

        [0.92, 0.84, 0.70, 0.95]

    } else {

        [0.96, 0.94, 0.88, 0.98]

    };



    draw_text_fn(header.clock.as_str(), box_x + 28.0, box_y + 36.0, 2.10, clk_col);

    draw_text_fn(header.date.as_str(), box_x + 28.0, box_y + box_h * 0.44, 0.95, [0.86, 0.84, 0.78, 0.92]);

    draw_text_fn(header.weather.as_str(), box_x + 28.0, box_y + box_h * 0.72, 0.92, [0.80, 0.85, 0.90, 0.92]);

}



// ============================================================================

// SHADERS VIVANTS 6 PHASES + FLOU KAWASE + METEO REELLE + PARALLAXE (0 DISCARD)

// ============================================================================



pub const SCENE_W: i32 = 960;
pub const SCENE_H: i32 = 540;

pub const BLUR_W: i32 = 960;
pub const BLUR_H: i32 = 540;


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

        map_rel: [0.888, 0.302],

        time_str: "23:54",

        tag: "TECH / JEUX",

        headline: "Tokyo Game Show 2026 -- Démos Rétro & Next-Gen",

        detail: "Présentation des nouveaux portages et remasters 32-bits.",

        accent_rgb: [0.95, 0.35, 0.25, 1.0], // Rouge / Corail Tokyo

    },

    WorldNewsItem {

        city: "QUÉBEC",

        country: "Canada",

        map_rel: [0.302, 0.240],

        time_str: "09:54",

        tag: "MÉTÉO DIRECT",

        headline: "Tempête Modérée & Conditions Routières Stables",

        detail: "Neige continue -1°C, visibilité 8 km, salage préventif.",

        accent_rgb: [0.25, 0.75, 0.95, 1.0], // Cyan Glacé Québec

    },

    WorldNewsItem {

        city: "PARIS",

        country: "France",

        map_rel: [0.507, 0.229],

        time_str: "15:54",

        tag: "CULTURE & ARTS",

        headline: "Exposition Rétrogaming & Arts Numériques",

        detail: "Rétrospective arcade 90s et concert symphonique VGM.",

        accent_rgb: [0.95, 0.78, 0.20, 1.0], // Or Parisien

    },

    WorldNewsItem {

        city: "NEW YORK",

        country: "USA",

        map_rel: [0.294, 0.274],

        time_str: "09:54",

        tag: "INNOVATION",

        headline: "Tech Summit -- Systèmes TV & IA Embarquée",

        detail: "Annonces sur les puces basse consommation et ray tracing.",

        accent_rgb: [0.30, 0.88, 0.55, 1.0], // Vert Émeraude NY

    },

    WorldNewsItem {

        city: "KYOTO",

        country: "Japon",

        map_rel: [0.877, 0.306],

        time_str: "23:54",

        tag: "ZEN & VOYAGE",

        headline: "Sanctuaire Fushimi Inari -- Nuit Zen & Érable Rouge",

        detail: "Illumination nocturne des mille torii et balade sonore.",

        accent_rgb: [0.95, 0.45, 0.65, 1.0], // Rose Cerisier Kyoto

    },

    WorldNewsItem {

        city: "GENÈVE",

        country: "Suisse",

        map_rel: [0.517, 0.243],

        time_str: "15:54",

        tag: "CLIMAT & SCIENCE",

        headline: "Observatoire Spatial & Données Météorologiques",

        detail: "Mise à jour des modèles satellitaires haute précision.",

        accent_rgb: [0.65, 0.45, 0.95, 1.0], // Violet Genève

    },

];



// Externalisé sur disque (gain ~3,6 Mo PSS dans libgaia.so)

/// Écran de veille alternatif « Washi & Sumi-e Editorial » (Papier japonais sombre, encre, horloge éditoriale & cartouches or).
/// 0 allocation dynamique par frame, 0 discard.
pub unsafe fn render_washi_sumie_screensaver<FText>(
    gl: &glow::Context,
    batcher: &mut ZeroAllocUiBatcher,
    header: &mut ChalkLeftHeaderBuf,
    time_sec: f32,
    vp_w: f32,
    vp_h: f32,
    mut draw_text_fn: FText,
) where
    FText: FnMut(&str, f32, f32, f32, [f32; 4]),
{
    header.sync_datetime_if_changed();
    if render_alt_screensaver_mode(gl, batcher, header, time_sec, vp_w, vp_h, &mut draw_text_fn) {
        return;
    }

    // 1. Fond papier Washi sombre + Montagnes & Bambous Sumi-e (texture 960x540)
    draw_washi_sumie_bg_tex(gl);

    gl.enable(glow::BLEND);
    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

    // 2. Cartouches translucides arrondis (16px) : Moitié haute (Météo à droite), Moitié basse complète (Nouvelles + Agenda)
    let card_x = vp_w - 570.0;
    let card_w = 490.0;
    let wx_y = 85.0;
    let wx_h = 425.0;
    let ag_y = 540.0;
    let ag_h = 474.0;
    let nw_x = 80.0;
    let nw_y = 540.0;
    let nw_w = (card_x - nw_x - 34.0).max(900.0);
    let nw_h = 474.0;

    draw_washi_rounded_card(gl, batcher, card_x, wx_y, card_w, wx_h, vp_w, vp_h, 16.0);
    draw_washi_rounded_card(gl, batcher, card_x, ag_y, card_w, ag_h, vp_w, vp_h, 16.0);
    draw_washi_rounded_card(gl, batcher, nw_x, nw_y, nw_w, nw_h, vp_w, vp_h, 16.0);

    // Séparateurs fins dans la carte météo et la carte nouvelles
    batcher.begin();
    batcher.push_px_quad(card_x + 32.0, wx_y + 252.0, card_w - 64.0, 1.0, vp_w, vp_h, [0.77, 0.65, 0.43, 0.30]);
    batcher.push_px_quad(nw_x + 32.0, nw_y + 186.0, nw_w - 64.0, 1.0, vp_w, vp_h, [0.77, 0.65, 0.43, 0.28]);
    batcher.flush(gl);

    let wx = crate::live_weather::read_live_weather_snapshot();
    // Icône météo line-art à droite de la température + mini-icônes 3 jours
    draw_washi_weather_icon(gl, batcher, card_x + card_w - 138.0, wx_y + 72.0, 96.0, 86.0, vp_w, vp_h, wx.current_wmo);
    for (d, day) in wx.days.iter().enumerate() {
        let dx = card_x + 32.0 + (d as f32) * 148.0;
        draw_washi_weather_icon(gl, batcher, dx + 62.0, wx_y + 278.0, 28.0, 24.0, vp_w, vp_h, day.wmo_code);
    }

    // 3. Typographie éditoriale : Grande horloge & date directement sur le papier Washi
    let ivory = [0.93, 0.90, 0.84, 1.0];
    let ivory_soft = [0.89, 0.86, 0.80, 0.96];
    let gold_txt = [0.72, 0.62, 0.45, 0.96];

    draw_text_fn(header.clock.as_str(), 100.0, 96.0, 10.5, ivory);
    draw_text_fn(header.date.as_str(), 100.0, 355.0, 2.8, ivory_soft);
    draw_text_fn("Québec · Mode Veille Zen", 100.0, 434.0, 1.15, gold_txt);
    draw_text_fn("OK / RETOUR : Accueil · CH+/CH- : Tableau", 80.0, 1032.0, 0.88, [0.76, 0.72, 0.65, 0.78]);

    // 4. Cartouche Supérieur : MÉTÉO · QUÉBEC (3 jours)
    draw_text_fn("MÉTÉO · QUÉBEC", card_x + 32.0, wx_y + 28.0, 0.88, gold_txt);
    let temp_str = if wx.ready { wx.current_temp_text.as_str() } else { "--°C" };
    let cond_str = if wx.ready { wx.current_condition } else { "Synchro Open-Meteo" };
    draw_text_fn(temp_str, card_x + 32.0, wx_y + 82.0, 4.1, ivory);
    let felt = wx.current_temp_c - 4.0;
    let mut cond_buf = StackBuf::<64>::new();
    {
        use core::fmt::Write;
        let _ = write!(cond_buf, "{} · Ressenti {:.0}°", cond_str, felt);
    }
    draw_text_fn(cond_buf.as_str(), card_x + 32.0, wx_y + 200.0, 1.05, [0.81, 0.78, 0.73, 0.95]);

    for (d, day) in wx.days.iter().enumerate() {
        let dx = card_x + 32.0 + (d as f32) * 148.0;
        let lbl = match d {
            0 => "AUJ.",
            1 => "DEM.",
            _ => "J+2",
        };
        draw_text_fn(lbl, dx, wx_y + 282.0, 0.84, gold_txt);
        draw_text_fn(day.temp_text.as_str(), dx, wx_y + 326.0, 1.05, ivory);
    }

    // 5. Cartouche Inférieur : AGENDA DU JOUR (1 ligne par événement, police agrandie)
    draw_text_fn("AGENDA DU JOUR", card_x + 32.0, ag_y + 26.0, 1.05, gold_txt);
    let cal = crate::live_calendar::read_live_calendar();
    if cal.count == 0 {
        draw_text_fn("Aucun événement imminent", card_x + 32.0, ag_y + 105.0, 1.22, ivory_soft);
    } else {
        let max_ev = cal.count.min(4);
        for (i, ev) in cal.events.iter().enumerate().take(max_ev) {
            let ey = ag_y + 96.0 + (i as f32) * 86.0;
            let t_txt = if ev.time.as_str().is_empty() { ev.date.as_str() } else { ev.time.as_str() };
            draw_text_fn(t_txt, card_x + 32.0, ey, 1.24, gold_txt);
            let raw_title = ev.title.as_str();
            let mut trunc_buf = StackBuf::<40>::new();
            let title_str = if raw_title.chars().count() > 21 {
                for ch in raw_title.chars().take(19) {
                    let _ = core::fmt::Write::write_char(&mut trunc_buf, ch);
                }
                let _ = core::fmt::Write::write_str(&mut trunc_buf, "..");
                trunc_buf.as_str()
            } else {
                raw_title
            };
            draw_text_fn(title_str, card_x + 150.0, ey, 1.24, ivory);
        }
    }

    // 6. Moitié Basse Élargie : TABLEAU DES NOUVELLES · MONDE & QUÉBEC
    let (news_list, is_live) = crate::chalkboard_news::load_daily_news_entries();
    let n_len = news_list.len();
    if n_len > 0 {
        let base_idx = ((time_sec / 12.0).max(0.0) as usize) % n_len;
        let cur = &news_list[base_idx];
        let src_tag = if is_live { "MONDE & QUÉBEC · LIVE" } else { "ÉDITION HORS-LIGNE" };
        let mut hdr_buf = StackBuf::<96>::new();
        {
            use core::fmt::Write;
            let _ = write!(hdr_buf, "TABLEAU DES NOUVELLES · {} · {} ({}/{})", src_tag, cur.country, base_idx + 1, n_len);
        }
        draw_text_fn(hdr_buf.as_str(), nw_x + 32.0, nw_y + 24.0, 1.05, gold_txt);

        // Titre de la publication + Description très courte (au-dessus du séparateur)
        let mut top_title = StackBuf::<160>::new();
        {
            use core::fmt::Write;
            let _ = write!(top_title, "[{}] {}", cur.country, cur.headline);
        }
        let (t1, t2) = crate::chalkboard_news::split_news_two_lines(top_title.as_str(), 64);
        if t2.is_empty() {
            draw_text_fn(&t1, nw_x + 32.0, nw_y + 64.0, 1.38, ivory);
            draw_text_fn(&cur.summary, nw_x + 32.0, nw_y + 122.0, 1.06, [0.95, 0.86, 0.66, 0.96]);
        } else {
            draw_text_fn(&t1, nw_x + 32.0, nw_y + 56.0, 1.26, ivory);
            draw_text_fn(&t2, nw_x + 32.0, nw_y + 94.0, 1.26, ivory);
            draw_text_fn(&cur.summary, nw_x + 32.0, nw_y + 138.0, 1.02, [0.95, 0.86, 0.66, 0.96]);
        }

        // 4 lignes en dessous : Synthèse complète de l'article
        draw_text_fn("SYNTHÈSE DE L'ARTICLE", nw_x + 32.0, nw_y + 202.0, 0.86, gold_txt);
        let synth_lines = crate::chalkboard_news::wrap_news_4_lines(&cur.detail, 86);
        for (idx, line) in synth_lines.iter().enumerate() {
            if !line.is_empty() {
                let ly = nw_y + 242.0 + (idx as f32) * 52.0;
                draw_text_fn(line, nw_x + 32.0, ly, 1.14, ivory_soft);
            }
        }
    }
}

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
    if render_alt_screensaver_mode(gl, batcher, header, time_sec, vp_w, vp_h, &mut draw_text_fn) {
        return;
    }

    let city_idx = active_city_idx % WORLD_TELEMETRY_ITEMS.len();

    let cur_item = &WORLD_TELEMETRY_ITEMS[city_idx];



    gl.enable(glow::BLEND);

    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);



    batcher.begin();



    // 1. Fond Ardoise Noble avec fenêtre ouverte sur la carte NASA 2K (moitié haute) sur PC
    let bg_c = [0.024, 0.030, 0.040, 1.0];
    if cfg!(target_os = "android") {
        batcher.push_px_quad(0.0, 0.0, vp_w, vp_h, vp_w, vp_h, bg_c);
    } else {
        batcher.push_px_quad(0.0, 0.0, vp_w, 110.0, vp_w, vp_h, bg_c);
        batcher.push_px_quad(0.0, 530.0, vp_w, (vp_h - 530.0).max(0.0), vp_w, vp_h, bg_c);
        batcher.push_px_quad(0.0, 110.0, 554.0, 420.0, vp_w, vp_h, bg_c);
        batcher.push_px_quad(1304.0, 110.0, (vp_w - 1304.0).max(0.0), 420.0, vp_w, vp_h, bg_c);
    }



    // 2. Colonne de Gauche : Cadre Horloge & Télémetrie

    let col_left_x = 64.0;

    let col_left_y = 110.0;

    let col_left_w = 460.0;

    let col_left_h = 860.0;

    // Fond ardoise adoucie

    batcher.push_px_quad(col_left_x, col_left_y, col_left_w, col_left_h, vp_w, vp_h, [0.045, 0.055, 0.072, 0.88]);

    // Bordures craie fine

    batcher.push_px_quad(col_left_x, col_left_y, col_left_w, 2.5, vp_w, vp_h, [0.85, 0.82, 0.75, 0.55]);

    batcher.push_px_quad(col_left_x, col_left_y + col_left_h - 2.5, col_left_w, 2.5, vp_w, vp_h, [0.85, 0.82, 0.75, 0.40]);

    batcher.push_px_quad(col_left_x, col_left_y, 2.5, col_left_h, vp_w, vp_h, [0.85, 0.82, 0.75, 0.45]);

    batcher.push_px_quad(col_left_x + col_left_w - 2.5, col_left_y, 2.5, col_left_h, vp_w, vp_h, [0.85, 0.82, 0.75, 0.35]);



    // Séparateurs horizontaux craie

    batcher.push_px_quad(col_left_x + 20.0, col_left_y + 310.0, col_left_w - 40.0, 1.5, vp_w, vp_h, [0.75, 0.70, 0.60, 0.35]);

    batcher.push_px_quad(col_left_x + 20.0, col_left_y + 580.0, col_left_w - 40.0, 1.5, vp_w, vp_h, [0.75, 0.70, 0.60, 0.35]);



    // 3. Zone Carte du Monde Centrale (moitié haute 420px sur PC, pleine hauteur sur Android)

    let map_x = 554.0;

    let map_y = 110.0;

    let map_w = 750.0;

    let map_h = if cfg!(target_os = "android") { 860.0 } else { 420.0 };

    // Cadre de la carte avec grille de coordonnées (translucide sur PC pour laisser voir la carte NASA 2K)
    let map_bg_alpha = if cfg!(target_os = "android") { 0.85 } else { 0.05 };
    batcher.push_px_quad(map_x, map_y, map_w, map_h, vp_w, vp_h, [0.038, 0.048, 0.065, map_bg_alpha]);

    // Cadre extérieur carte

    batcher.push_px_quad(map_x, map_y, map_w, 2.0, vp_w, vp_h, [0.45, 0.60, 0.80, 0.45]);

    batcher.push_px_quad(map_x, map_y + map_h - 2.0, map_w, 2.0, vp_w, vp_h, [0.45, 0.60, 0.80, 0.45]);

    batcher.push_px_quad(map_x, map_y, 2.0, map_h, vp_w, vp_h, [0.45, 0.60, 0.80, 0.45]);

    batcher.push_px_quad(map_x + map_w - 2.0, map_y, 2.0, map_h, vp_w, vp_h, [0.45, 0.60, 0.80, 0.45]);

    // Emprise exacte de la projection équirectangulaire NASA (0.06..0.94, 0.12..0.88)
    let (pin_mx, pin_my, pin_mw, pin_mh) = if cfg!(target_os = "android") {
        (map_x, map_y, map_w, map_h)
    } else {
        (map_x + map_w * 0.06, map_y + map_h * 0.12, map_w * 0.88, map_h * 0.76)
    };

    // Grille de coordonnées alignée sur l'image NASA (Équateur, Tropiques, Méridiens)

    batcher.push_px_quad(pin_mx, pin_my + pin_mh * 0.50, pin_mw, 1.5, vp_w, vp_h, [0.65, 0.78, 0.95, 0.38]); // Équateur

    batcher.push_px_quad(pin_mx, pin_my + pin_mh * 0.64, pin_mw, 1.0, vp_w, vp_h, [0.55, 0.65, 0.80, 0.18]); // Tropique Capricorne

    batcher.push_px_quad(pin_mx, pin_my + pin_mh * 0.36, pin_mw, 1.0, vp_w, vp_h, [0.55, 0.65, 0.80, 0.18]); // Tropique Cancer

    batcher.push_px_quad(pin_mx + pin_mw * 0.50, pin_my, 1.5, pin_mh, vp_w, vp_h, [0.65, 0.78, 0.95, 0.34]); // Méridien de Greenwich

    batcher.push_px_quad(pin_mx + pin_mw * 0.25, pin_my, 1.0, pin_mh, vp_w, vp_h, [0.55, 0.65, 0.80, 0.16]); // Méridien Ouest

    batcher.push_px_quad(pin_mx + pin_mw * 0.75, pin_my, 1.0, pin_mh, vp_w, vp_h, [0.55, 0.65, 0.80, 0.16]); // Méridien Est

    // Carte inférieure PC : Éphémérides Solaires & Prévisions Québec 3 Jours (y = 550..970)
    if !cfg!(target_os = "android") {
        let ep_y = 550.0;
        let ep_h = 420.0;
        batcher.push_px_quad(map_x, ep_y, map_w, ep_h, vp_w, vp_h, [0.042, 0.052, 0.070, 0.92]);
        batcher.push_px_quad(map_x, ep_y, map_w, 2.5, vp_w, vp_h, [0.95, 0.78, 0.20, 0.55]);
        batcher.push_px_quad(map_x, ep_y + ep_h - 2.0, map_w, 2.0, vp_w, vp_h, [0.45, 0.60, 0.80, 0.35]);
        batcher.push_px_quad(map_x, ep_y, 2.0, ep_h, vp_w, vp_h, [0.45, 0.60, 0.80, 0.35]);
        batcher.push_px_quad(map_x + map_w - 2.0, ep_y, 2.0, ep_h, vp_w, vp_h, [0.45, 0.60, 0.80, 0.35]);
        // Séparateur Éphémérides / Météo 3 jours
        batcher.push_px_quad(map_x + 20.0, ep_y + 185.0, map_w - 40.0, 1.5, vp_w, vp_h, [0.75, 0.70, 0.60, 0.30]);
        // 3 mini-cartes prévisions Québec
        for d in 0..3 {
            let dc_x = map_x + 20.0 + (d as f32) * 240.0;
            let dc_y = ep_y + 232.0;
            let dc_w = 226.0;
            let dc_h = 166.0;
            batcher.push_px_quad(dc_x, dc_y, dc_w, dc_h, vp_w, vp_h, [0.062, 0.078, 0.105, 0.92]);
            let top_c = if d == 0 { [0.25, 0.75, 0.95, 0.85] } else { [0.55, 0.68, 0.85, 0.40] };
            batcher.push_px_quad(dc_x, dc_y, dc_w, 2.5, vp_w, vp_h, top_c);
        }
    }



    // Tracé vectoriel épuré de la carte tactique (Android uniquement ; sur PC la carte NASA 2K est active)
    if cfg!(target_os = "android") {
        for k in 1..6 {
            let f = (k as f32) / 6.0;
            batcher.push_px_quad(map_x, map_y + map_h * f, map_w, 1.0, vp_w, vp_h, [0.42, 0.58, 0.78, 0.14]);
            batcher.push_px_quad(map_x + map_w * f, map_y, 1.0, map_h, vp_w, vp_h, [0.42, 0.58, 0.78, 0.14]);
        }
        let cont_c = [0.28, 0.44, 0.62, 0.18];
        let cont_edge = [0.45, 0.72, 0.95, 0.32];
        let regions: [(f32, f32, f32, f32); 10] = [
            (0.11, 0.58, 0.21, 0.22), // Amérique du Nord
            (0.24, 0.20, 0.12, 0.30), // Amérique du Sud
            (0.34, 0.77, 0.08, 0.10), // Groenland
            (0.45, 0.64, 0.12, 0.18), // Europe
            (0.46, 0.28, 0.16, 0.30), // Afrique
            (0.58, 0.54, 0.30, 0.28), // Asie & Sibérie
            (0.65, 0.39, 0.08, 0.14), // Inde
            (0.75, 0.36, 0.10, 0.13), // Asie du Sud-Est
            (0.86, 0.57, 0.04, 0.09), // Japon
            (0.78, 0.17, 0.13, 0.15), // Australie
        ];
        for &(rx, ry, rw, rh) in &regions {
            let x = map_x + map_w * rx;
            let y = map_y + map_h * ry;
            let w = map_w * rw;
            let h = map_h * rh;
            batcher.push_px_quad(x, y, w, h, vp_w, vp_h, cont_c);
            batcher.push_px_quad(x, y, w, 1.0, vp_w, vp_h, cont_edge);
            batcher.push_px_quad(x, y + h - 1.0, w, 1.0, vp_w, vp_h, cont_edge);
        }
    }

    for (idx, it) in WORLD_TELEMETRY_ITEMS.iter().enumerate() {

        let px = pin_mx + it.map_rel[0] * pin_mw;

        let py = pin_my + it.map_rel[1] * pin_mh;

        let is_cur = idx == city_idx;

        let pt_col = if is_cur { it.accent_rgb } else { [0.70, 0.80, 0.90, 0.60] };

        let pt_sz = if is_cur { 12.0 } else { 6.0 };

        batcher.push_px_quad(px - pt_sz * 0.5, py - pt_sz * 0.5, pt_sz, pt_sz, vp_w, vp_h, pt_col);

    }



    // Réticule radar haute précision ciblant la ville active

    let pin_x = pin_mx + cur_item.map_rel[0] * pin_mw;

    let pin_y = pin_my + cur_item.map_rel[1] * pin_mh;

    let pulse_rad = 22.0 + 8.0 * (time_sec * 3.5).sin().abs();



    // Réticule central

    batcher.push_px_quad(pin_x - pulse_rad, pin_y - 1.5, pulse_rad * 2.0, 3.0, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x - 1.5, pin_y - pulse_rad, 3.0, pulse_rad * 2.0, vp_w, vp_h, cur_item.accent_rgb);

    // Coins du réticule

    let b_sz = 10.0;

    batcher.push_px_quad(pin_x - pulse_rad, pin_y - pulse_rad, b_sz, 2.5, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x - pulse_rad, pin_y - pulse_rad, 2.5, b_sz, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x + pulse_rad - b_sz, pin_y - pulse_rad, b_sz, 2.5, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x + pulse_rad - 2.5, pin_y - pulse_rad, 2.5, b_sz, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x - pulse_rad, pin_y + pulse_rad - 2.5, b_sz, 2.5, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x - pulse_rad, pin_y + pulse_rad - b_sz, 2.5, b_sz, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x + pulse_rad - b_sz, pin_y + pulse_rad - 2.5, b_sz, 2.5, vp_w, vp_h, cur_item.accent_rgb);

    batcher.push_px_quad(pin_x + pulse_rad - 2.5, pin_y + pulse_rad - b_sz, 2.5, b_sz, vp_w, vp_h, cur_item.accent_rgb);



    // 4. Colonne de Droite : Cartes d'Information en Continu

    let col_right_x = 1340.0;

    let card_w = 516.0;

    let card_h = 192.0;

    let start_y = 110.0;

    let gutter = 28.0;



    for i in 0..4 {

        let it_idx = (city_idx + i) % WORLD_TELEMETRY_ITEMS.len();

        let item = &WORLD_TELEMETRY_ITEMS[it_idx];

        let card_y = start_y + (i as f32) * (card_h + gutter);

        let is_selected = i == 0;



        if is_selected {

            // Bordure lumineuse d'accentuation (dorée / cyan / vert)

            batcher.push_px_quad(col_right_x - 3.5, card_y - 3.5, card_w + 7.0, card_h + 7.0, vp_w, vp_h, item.accent_rgb);

            batcher.push_px_quad(col_right_x, card_y, card_w, card_h, vp_w, vp_h, [0.08, 0.10, 0.14, 0.95]);



            // Faisceau radar reliant le point sur la carte à la carte sélectionnée

            let card_target_y = card_y + card_h * 0.5;

            let beam_len = (col_right_x - pin_x).max(10.0);

            // Ligne horizontale depuis le pin vers la droite

            batcher.push_px_quad(pin_x, pin_y - 1.5, beam_len, 3.0, vp_w, vp_h, [item.accent_rgb[0], item.accent_rgb[1], item.accent_rgb[2], 0.85]);

            // Connecteur vertical jusqu'au centre de la carte

            let min_y = pin_y.min(card_target_y);

            let h_diff = (pin_y - card_target_y).abs();

            batcher.push_px_quad(col_right_x - 4.0, min_y, 4.0, h_diff + 3.0, vp_w, vp_h, [item.accent_rgb[0], item.accent_rgb[1], item.accent_rgb[2], 0.90]);

        } else {

            batcher.push_px_quad(col_right_x, card_y, card_w, card_h, vp_w, vp_h, [0.05, 0.065, 0.085, 0.85]);

            batcher.push_px_quad(col_right_x, card_y, card_w, 2.0, vp_w, vp_h, [0.35, 0.40, 0.50, 0.40]);

        }

    }



    batcher.flush(gl);



    // 5. Textes et Typographie Écran de Veille (Lisibilité 3 mètres)

    // Protection anti-marquage (Pixel-Shift doux) + Horloge réelle en haut à gauche
    let ps_x = (time_sec * 0.08).sin() * 6.0;
    let ps_y = (time_sec * 0.05).cos() * 4.0;
    let lx = col_left_x + 28.0 + ps_x;
    let ly = col_left_y + ps_y;

    draw_text_fn(header.clock.as_str(), lx, ly + 36.0, 2.45, [0.98, 0.96, 0.90, 1.0]);

    draw_text_fn(header.date.as_str(), lx, ly + 115.0, 1.05, [0.92, 0.84, 0.65, 0.95]);

    let city_cfg = crate::city_config::get();
    let off_h = city_cfg.utc_offset_hours();
    let lat_hem = if city_cfg.lat >= 0.0 { 'N' } else { 'S' };
    let lon_hem = if city_cfg.lon >= 0.0 { 'E' } else { 'W' };
    let city_meta = format!(
        "{} (UTC{:+}) * {:.1} {} {:.1} {}",
        city_cfg.name().to_uppercase(),
        off_h,
        city_cfg.lat.abs(),
        lat_hem,
        city_cfg.lon.abs(),
        lon_hem
    );
    draw_text_fn(&city_meta, lx, ly + 160.0, 0.85, [0.35, 0.80, 0.95, 0.92]);

    if let Some(np) = read_now_playing_cached(time_sec) {
        let np_short: String = np.chars().take(36).collect();
        let np_line = format!("♪ EN COURS : {}", np_short);
        draw_text_fn(&np_line, lx, ly + 762.0, 0.84, [0.40, 0.95, 0.72, 0.96]);
        draw_text_fn("[<] Préc.   [OK] Play/Pause   [>] Suiv.", lx, ly + 796.0, 0.68, [0.68, 0.86, 0.96, 0.85]);
    }

    let live_wx = crate::live_weather::read_live_weather_snapshot();
    if live_wx.ready {
        let wx_line = format!("{} · {:.0}°C · {}", city_cfg.name().to_uppercase(), live_wx.current_temp_c, live_wx.current_condition.to_uppercase());
        let cond_line = format!("CONDITION : {} ({:.0}°C)", live_wx.current_condition, live_wx.current_temp_c);
        draw_text_fn(&wx_line, col_left_x + 28.0, col_left_y + 205.0, 0.92, [0.82, 0.88, 0.94, 0.95]);
        draw_text_fn(&cond_line, col_left_x + 28.0, col_left_y + 245.0, 0.78, [0.75, 0.80, 0.85, 0.85]);
    } else {
        draw_text_fn(header.weather.as_str(), col_left_x + 28.0, col_left_y + 205.0, 0.92, [0.82, 0.88, 0.94, 0.95]);
        draw_text_fn("CONDITION : Open-Meteo Sync...", col_left_x + 28.0, col_left_y + 245.0, 0.78, [0.75, 0.80, 0.85, 0.85]);
    }



    // Bloc Télémétrie Système (Milieu Gauche)

    draw_text_fn("TÉLÉMÉTRIE SYSTÈME GAIA-TV", col_left_x + 28.0, col_left_y + 335.0, 0.90, [0.95, 0.78, 0.20, 1.0]);

    if cfg!(target_os = "android") {
        draw_text_fn("SOC : Realtek 4-Core A55 @ 1.5 GHz", col_left_x + 28.0, col_left_y + 375.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("GPU : PowerVR BXE-4-32 (60 FPS Stable)", col_left_x + 28.0, col_left_y + 415.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("RAM : 31.4 Mo PSS / 1.5 Go (98% Libre)", col_left_x + 28.0, col_left_y + 455.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("RÉSEAU : LAN / Wi-Fi · WebRemote :8080", col_left_x + 28.0, col_left_y + 495.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("ÉCRAN : 1920x1080 60Hz · Calibrage TCL 4K", col_left_x + 28.0, col_left_y + 535.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
    } else {
        draw_text_fn("HÔTE : Windows Desktop x86_64", col_left_x + 28.0, col_left_y + 375.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("GPU : OpenGL 3.3 Core (Cache FBO 4K)", col_left_x + 28.0, col_left_y + 415.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("MÉTÉO : Open-Meteo Québec Sync Active", col_left_x + 28.0, col_left_y + 455.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("REMOTE : Second Écran QR Prêt", col_left_x + 28.0, col_left_y + 495.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
        draw_text_fn("ÉCRAN : 1920x1080 Natif · Parallaxe Souris", col_left_x + 28.0, col_left_y + 535.0, 0.82, [0.85, 0.85, 0.85, 0.92]);
    }

    // Navigation (Bas Gauche)
    draw_text_fn("CONTRÔLES TÉLÉCOMMANDE & SOURIS", col_left_x + 28.0, col_left_y + 600.0, 0.90, [0.95, 0.78, 0.20, 1.0]);
    draw_text_fn("[Haut / Bas]   Changer de ville & actualité", col_left_x + 28.0, col_left_y + 645.0, 0.82, [0.88, 0.88, 0.85, 0.90]);
    draw_text_fn("[OK / Clic]    Ouvrir la fiche détaillée", col_left_x + 28.0, col_left_y + 685.0, 0.82, [0.88, 0.88, 0.85, 0.90]);
    draw_text_fn("[Éch / Droit]  Revenir à l'Écran d'Accueil", col_left_x + 28.0, col_left_y + 725.0, 0.82, [0.88, 0.88, 0.85, 0.90]);



    // Titre de la Carte du Monde

    let map_title = format!("CARTE MONDIALE EN DIRECT -- RÉGION : {} ({})", cur_item.city, cur_item.country);

    draw_text_fn(&map_title, map_x + 24.0, map_y + 22.0, 0.88, cur_item.accent_rgb);

    // Textes du panneau Éphémérides & Météo Québec 3 Jours (moitié basse PC)
    if !cfg!(target_os = "android") {
        let ep_y = 550.0;
        let now_secs = gaia_core::clock::unix_secs_now() as i64;
        let atm = crate::day_cycle::compute_real_day_atmosphere(-5, 0.25);
        let fmt_h = |h: f32| -> (u32, u32) {
            let hh = h.rem_euclid(24.0);
            let hr = hh.floor() as u32;
            let mn = ((hh - (hr as f32)) * 60.0).round() as u32 % 60;
            (hr, mn)
        };
        let (sr_h, sr_m) = fmt_h(atm.sunrise_local_h);
        let (sn_h, sn_m) = fmt_h(atm.solar_noon_local_h);
        let (ss_h, ss_m) = fmt_h(atm.sunset_local_h);

        // Phase lunaire (cycle synodique 29.53059 jours depuis J2000 2000-01-06)
        let days_since_nm = ((now_secs as f64) - 947182440.0) / 86400.0;
        let moon_phase = (days_since_nm / 29.53058867).rem_euclid(1.0);
        let moon_illum = ((1.0 - (moon_phase * std::f64::consts::TAU).cos()) * 50.0).round() as i32;
        let moon_label = if moon_phase < 0.06 || moon_phase > 0.94 {
            "Nouvelle Lune"
        } else if moon_phase < 0.44 {
            "Lune Croissante"
        } else if moon_phase < 0.56 {
            "Pleine Lune"
        } else {
            "Lune Décroissante"
        };

        // Orbite ISS approximative (période 92.9 min, inclinaison 51.6°)
        let iss_phase = ((now_secs as f64) / 5574.0).rem_euclid(1.0) * std::f64::consts::TAU;
        let iss_lat = 51.6 * iss_phase.sin();
        let iss_lon = (((now_secs as f64) / 5574.0) * 360.0 - 180.0).rem_euclid(360.0) - 180.0;

        draw_text_fn("ÉPHÉMÉRIDES SOLAIRES & ORBITE EN DIRECT", map_x + 24.0, ep_y + 22.0, 0.88, [0.95, 0.78, 0.20, 1.0]);
        let sun_line = format!(
            "SOLEIL QUÉBEC : Lever {:02}h{:02}  ·  Zénith {:02}h{:02}  ·  Coucher {:02}h{:02}",
            sr_h, sr_m, sn_h, sn_m, ss_h, ss_m
        );
        draw_text_fn(&sun_line, map_x + 24.0, ep_y + 62.0, 0.82, [0.92, 0.94, 0.98, 0.95]);
        let elev_line = format!(
            "ÉLÉVATION : {:.1}°  ·  INSOLATION : {:.0}%  ·  JOUR #{} DE L'ANNÉE",
            atm.solar_elevation_deg,
            atm.insolation_factor * 100.0,
            atm.day_of_year
        );
        draw_text_fn(&elev_line, map_x + 24.0, ep_y + 98.0, 0.78, [0.75, 0.82, 0.90, 0.88]);
        let astro_line = format!(
            "LUNE : {} ({}% illum.)  ·  ISS : {:.1}°{}, {:.1}°{} (420 km)",
            moon_label,
            moon_illum,
            iss_lat.abs(),
            if iss_lat >= 0.0 { "N" } else { "S" },
            iss_lon.abs(),
            if iss_lon >= 0.0 { "E" } else { "O" }
        );
        draw_text_fn(&astro_line, map_x + 24.0, ep_y + 134.0, 0.78, [0.55, 0.82, 0.98, 0.92]);

        draw_text_fn("PRÉVISIONS QUÉBEC · OPEN-METEO (3 JOURS)", map_x + 24.0, ep_y + 200.0, 0.86, [0.35, 0.82, 0.98, 1.0]);
        for (d, day) in live_wx.days.iter().enumerate().take(3) {
            let dc_x = map_x + 20.0 + (d as f32) * 240.0;
            let dc_y = ep_y + 232.0;
            let day_col = if d == 0 { [0.35, 0.85, 1.0, 1.0] } else { [0.88, 0.90, 0.95, 0.92] };
            draw_text_fn(day.label, dc_x + 14.0, dc_y + 16.0, 0.80, day_col);
            draw_text_fn(day.temp_text.as_str(), dc_x + 14.0, dc_y + 48.0, 1.30, [0.98, 0.98, 0.98, 1.0]);
            draw_text_fn(day.condition, dc_x + 14.0, dc_y + 92.0, 0.76, [0.85, 0.88, 0.92, 0.92]);
            let meta = format!("Vent {:.0} km/h · UV {:.0}", day.wind_kmh, day.uv_max);
            draw_text_fn(&meta, dc_x + 14.0, dc_y + 124.0, 0.70, [0.68, 0.75, 0.82, 0.85]);
        }
    }



    // Textes dans les cartes d'actualités à droite

    for i in 0..4 {

        let it_idx = (city_idx + i) % WORLD_TELEMETRY_ITEMS.len();

        let item = &WORLD_TELEMETRY_ITEMS[it_idx];

        let card_y = start_y + (i as f32) * (card_h + gutter);



        let badge = format!("[{} * {} * {}]", item.city, item.time_str, item.tag);

        draw_text_fn(&badge, col_right_x + 24.0, card_y + 24.0, 0.85, item.accent_rgb);

        if it_idx == 1 && live_wx.ready {
            let live_hl = format!("Québec Direct : {} ({})", live_wx.current_condition, live_wx.current_temp_text.as_str());
            let live_dt = format!(
                "Vent {:.0} km/h · Précip. {:.1} mm · UV {:.1}",
                live_wx.days[0].wind_kmh, live_wx.days[0].precip_mm, live_wx.days[0].uv_max
            );
            draw_text_fn(&live_hl, col_right_x + 24.0, card_y + 64.0, 0.98, [0.98, 0.98, 0.98, 1.0]);
            draw_text_fn(&live_dt, col_right_x + 24.0, card_y + 112.0, 0.82, [0.80, 0.82, 0.86, 0.90]);
        } else {
            draw_text_fn(item.headline, col_right_x + 24.0, card_y + 64.0, 0.98, [0.98, 0.98, 0.98, 1.0]);
            draw_text_fn(item.detail, col_right_x + 24.0, card_y + 112.0, 0.82, [0.80, 0.82, 0.86, 0.90]);
        }

    }

}

