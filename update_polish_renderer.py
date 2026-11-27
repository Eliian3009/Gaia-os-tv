# -*- coding: utf-8 -*-
import re

NEW_GLASS_FRAG = r'''pub const GLASS_CARD_FRAG: &str = r#"#version 300 es
precision mediump float;

in vec2 v_uv;
in vec4 v_tint;

uniform sampler2D u_blur_tex;
uniform highp vec2 u_screen_px;
uniform mediump float u_time;
uniform mediump float u_is_focused;
uniform mediump vec3  u_border_col;
uniform highp   vec2  u_card_px;
uniform mediump float u_radius_px;

out vec4 frag_color;

float sd_rounded_box_px(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

float frosted_hash(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

vec3 aces_tonemap(vec3 x) {
    x = max(vec3(0.0), x);
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}

void main() {
    vec2 p = (v_uv - 0.5) * u_card_px;
    vec2 half_ext = u_card_px * 0.5 - vec2(12.0);
    float d = sd_rounded_box_px(p, half_ext, u_radius_px);

    float d_shadow = sd_rounded_box_px(p - vec2(0.0, 7.0 + u_is_focused * 5.0), half_ext, u_radius_px);
    float shadow_alpha = (1.0 - smoothstep(-2.0, 14.0 + u_is_focused * 5.0, d_shadow)) * (0.24 + 0.14 * u_is_focused);

    float shape_alpha = 1.0 - smoothstep(-0.75, 0.75, d);
    float bevel_zone = smoothstep(-22.0, 0.0, d) * shape_alpha;
    vec2 edge_dir = normalize(p + vec2(0.0001));

    vec2 screen_uv = gl_FragCoord.xy / max(u_screen_px, vec2(1.0));
    vec2 refract_uv = clamp(screen_uv - edge_dir * (bevel_zone * 0.0055), vec2(0.002), vec2(0.998));
    float disp = (1.1 + u_is_focused * 1.5) * bevel_zone / max(u_screen_px.x, 1.0);
    vec3 frosted = vec3(
        texture(u_blur_tex, refract_uv + vec2(disp, 0.0)).r,
        texture(u_blur_tex, refract_uv).g,
        texture(u_blur_tex, refract_uv - vec2(disp, 0.0)).b
    );

    float is_large_panel = step(1000.0, u_card_px.x);
    float grain = (frosted_hash(gl_FragCoord.xy) - 0.5) * 0.016;
    vec3 slate_ambient = vec3(0.085, 0.105, 0.145) + v_tint.rgb * 0.22;
    vec3 frosted_body = max(frosted * 1.12, slate_ambient);
    float tint_mix = mix(clamp(v_tint.a * 0.95, 0.42, 0.78), 0.85, is_large_panel);
    vec3 glass_rgb = mix(frosted_body, v_tint.rgb + vec3(0.065), tint_mix);

    float inner_bevel = smoothstep(0.0, 12.0, -d) * (1.0 - smoothstep(12.0, 36.0, -d)) * 0.09;
    glass_rgb += vec3(inner_bevel);

    float top_gloss = mix(smoothstep(0.55, 1.0, 1.0 - v_uv.y) * 0.14, smoothstep(0.85, 1.0, 1.0 - v_uv.y) * 0.05, is_large_panel);
    float diag_gloss = mix(smoothstep(0.20, 1.0, (1.0 - v_uv.y) * 0.65 + (1.0 - v_uv.x) * 0.35) * 0.10, 0.0, is_large_panel);
    float sweep = exp(-pow((v_uv.x - fract(u_time * 0.20)) * 5.5, 2.0)) * 0.14 * u_is_focused * (1.0 - is_large_panel);
    glass_rgb += vec3(top_gloss + diag_gloss + sweep + grain);

    float outer_rim = (1.0 - smoothstep(0.0, mix(2.2, 3.6, u_is_focused), abs(d))) * shape_alpha;
    float inner_rim = (1.0 - smoothstep(0.0, 2.0, abs(d + 3.5))) * shape_alpha * (0.35 + 0.45 * u_is_focused);
    float pulse = 0.90 + 0.10 * sin(u_time * 3.0);
    vec3 rim_col = mix(u_border_col * 1.05 + vec3(0.18), vec3(1.0, 0.96, 0.84) * pulse, u_is_focused);

    vec3 card_rgb = mix(glass_rgb, rim_col, clamp(outer_rim * (0.80 + 0.20 * u_is_focused) + inner_rim, 0.0, 1.0));
    card_rgb = aces_tonemap(card_rgb * 1.18);

    vec3 out_rgb = mix(vec3(0.015, 0.02, 0.035), card_rgb, shape_alpha);
    float card_alpha = shape_alpha * clamp(0.88 + u_is_focused * 0.10 + outer_rim * 0.12, 0.0, 0.98);
    float out_alpha = max(shadow_alpha * (1.0 - shape_alpha), card_alpha);

    frag_color = vec4(out_rgb, out_alpha);
}
"#;'''

NEW_MODAL_FN = r'''/// Rendu en GRANDE TUILE translucide des dossiers (VIDEOS, JEUX 36 titres, GAIA)
/// avec icônes réelles à l'intérieur (0 allocation/frame, 0 discard, batching TBDR optimisé).
pub unsafe fn render_large_glass_folder_modal(
    gl: &glow::Context,
    pipe: &mut LiveHomePipeline,
    batcher: &mut ZeroAllocUiBatcher,
    fonts: &mut crate::font_renderer::FontRenderer,
    shell: &crate::app_shell::AppShellState,
    atmo: &crate::day_cycle::DayAtmosphere,
    t: f32,
    vp_w: f32,
    vp_h: f32,
) {
    use glow::HasContext;
    use crate::app_grid::GAME_HUB_ITEMS;
    use crate::folders::{ActiveFolderKind, GAIA_MODULES, VIDEO_APPS};

    let folder = shell.folders.active_folder;
    if folder == ActiveFolderKind::None {
        return;
    }

    let sx = vp_w / 1920.0;
    let sy = vp_h / 1080.0;

    // Grande tuile dossier translucide centrée (1680 x 880 px) avec fond ardoise sombre uniforme
    let panel_w = 1680.0 * sx;
    let panel_h = 880.0 * sy;
    let px0 = (vp_w - panel_w) * 0.5;
    let py0 = (vp_h - panel_h) * 0.5 + 16.0 * sy;

    gl.enable(glow::BLEND);
    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
    gl.use_program(Some(pipe.glass_prog));
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(pipe.blur_fbo.tex_blur));

    pipe.glass_u.upload(gl, t, 0.35, atmo.glass_border, panel_w, panel_h, 34.0 * sy, vp_w, vp_h);
    batcher.begin();
    batcher.push_px_quad(px0, py0, panel_w, panel_h, vp_w, vp_h, [0.05, 0.07, 0.11, 0.90]);
    batcher.flush(gl);

    let sel = shell.folders.selected_idx;

    match folder {
        ActiveFolderKind::Video => {
            let cols = 3usize;
            let cw = 496.0 * sx;
            let ch = 316.0 * sy;
            let gx = 32.0 * sx;
            let gy = 30.0 * sy;
            let grid_x0 = px0 + (panel_w - (cw * 3.0 + gx * 2.0)) * 0.5;
            let grid_y0 = py0 + 116.0 * sy;

            // 1. Passe groupée des 5 tuiles streaming non-sélectionnées (1 draw call)
            pipe.glass_u.upload(gl, t, 0.0, atmo.glass_border, cw, ch, 24.0 * sy, vp_w, vp_h);
            batcher.begin();
            for (i, app) in VIDEO_APPS.iter().enumerate() {
                if i == sel { continue; }
                let c = i % cols;
                let r = i / cols;
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy);
                batcher.push_px_quad(x, y, cw, ch, vp_w, vp_h, [app.accent_rgb[0] * 0.45, app.accent_rgb[1] * 0.45, app.accent_rgb[2] * 0.45, 0.40]);
            }
            batcher.flush(gl);

            // 2. Passe de la tuile streaming sélectionnée (1 draw call avec élévation et brillance)
            if sel < VIDEO_APPS.len() {
                let app = &VIDEO_APPS[sel];
                let c = sel % cols;
                let r = sel / cols;
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - 8.0 * sy;
                pipe.glass_u.upload(gl, t, 1.0, app.accent_rgb, cw, ch, 24.0 * sy, vp_w, vp_h);
                batcher.begin();
                batcher.push_px_quad(x, y, cw, ch, vp_w, vp_h, [app.accent_rgb[0] * 0.45, app.accent_rgb[1] * 0.45, app.accent_rgb[2] * 0.45, 0.40]);
                batcher.flush(gl);
            }

            // Grandes icônes réelles des 6 apps (128x128 px)
            let iw = 128.0 * sx;
            let ih = 128.0 * sy;
            if pipe.icon_atlas.tex.is_some() {
                gl.use_program(Some(pipe.icon_atlas.prog));
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, pipe.icon_atlas.tex);
                for (i, _) in VIDEO_APPS.iter().enumerate() {
                    let c = i % cols;
                    let r = i / cols;
                    let lift = if i == sel { 8.0 * sy } else { 0.0 };
                    let x = grid_x0 + (c as f32) * (cw + gx);
                    let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                    let ix = x + (cw - iw) * 0.5;
                    let iy = y + 40.0 * sy;
                    if let Some(l) = pipe.icon_atlas.u_slot.as_ref() {
                        gl.uniform_2_f32(Some(l), (i as f32) / 6.0, 1.0 / 6.0);
                    }
                    batcher.begin();
                    batcher.push_px_quad(ix, iy, iw, ih, vp_w, vp_h, [1.0, 1.0, 1.0, 1.0]);
                    batcher.flush(gl);
                }
                gl.use_program(Some(pipe.glass_prog));
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(pipe.blur_fbo.tex_blur));
            }

            fonts.begin();
            fonts.queue_text("VIDEOS  ·  STREAMING & CINEMA", px0 + 48.0 * sx, py0 + 38.0 * sy, 38.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            fonts.queue_text("[OK] LANCER   [B] RETOUR", px0 + panel_w - 430.0 * sx, py0 + 44.0 * sy, 26.0 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);
            for (i, app) in VIDEO_APPS.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 8.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                fonts.queue_text(app.title, x + 32.0 * sx, y + 194.0 * sy, 34.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
                fonts.queue_text(app.subtitle, x + 32.0 * sx, y + 244.0 * sy, 22.0 * sy, vp_w, vp_h, [0.88, 0.91, 0.96, 0.88]);
            }
            fonts.flush(gl);
        }

        ActiveFolderKind::Games => {
            const PAGE_SIZE: usize = 12;
            const PAGE_HEADERS: [&str; 3] = [
                "JEUX  ·  PAGE 1/3  (DOOM, GTA & FPS)",
                "JEUX  ·  PAGE 2/3  (AVENTURE, PLATEFORME & COURSE)",
                "JEUX  ·  PAGE 3/3  (RPG, COMBAT & ARCADE)",
            ];
            let page = (sel / PAGE_SIZE).min(2);
            let start = page * PAGE_SIZE;
            let cols = 4usize;
            let cw = 376.0 * sx;
            let ch = 212.0 * sy;
            let gx = 24.0 * sx;
            let gy = 22.0 * sy;
            let grid_x0 = px0 + (panel_w - (cw * 4.0 + gx * 3.0)) * 0.5;
            let grid_y0 = py0 + 114.0 * sy;

            let get_game_accent = |g: &crate::app_grid::GameHubItem| -> [f32; 3] {
                if g.is_wad {
                    [0.92, 0.24, 0.16]
                } else if g.id.starts_with("gta") {
                    [0.96, 0.68, 0.14]
                } else if g.category.contains("RPG") {
                    [0.58, 0.36, 0.94]
                } else if g.category.contains("COURSE") {
                    [0.14, 0.72, 0.96]
                } else {
                    [0.24, 0.80, 0.52]
                }
            };

            // 1. Tuiles non sélectionnées (batch unique en 1 draw call pour les 11 cartes !)
            pipe.glass_u.upload(gl, t, 0.0, atmo.glass_border, cw, ch, 22.0 * sy, vp_w, vp_h);
            batcher.begin();
            for slot in 0..PAGE_SIZE {
                let idx = start + slot;
                if idx >= GAME_HUB_ITEMS.len() { break; }
                if idx == sel { continue; }
                let game = &GAME_HUB_ITEMS[idx];
                let c = slot % cols;
                let r = slot / cols;
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy);
                let accent = get_game_accent(game);
                batcher.push_px_quad(x, y, cw, ch, vp_w, vp_h, [accent[0] * 0.42, accent[1] * 0.42, accent[2] * 0.42, 0.38]);
            }
            batcher.flush(gl);

            // 2. Tuile sélectionnée (1 draw call avec élévation et bordure d'accent)
            if sel >= start && sel < start + PAGE_SIZE && sel < GAME_HUB_ITEMS.len() {
                let slot = sel - start;
                let game = &GAME_HUB_ITEMS[sel];
                let c = slot % cols;
                let r = slot / cols;
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - 7.0 * sy;
                let accent = get_game_accent(game);
                pipe.glass_u.upload(gl, t, 1.0, accent, cw, ch, 22.0 * sy, vp_w, vp_h);
                batcher.begin();
                batcher.push_px_quad(x, y, cw, ch, vp_w, vp_h, [accent[0] * 0.45, accent[1] * 0.45, accent[2] * 0.45, 0.42]);
                batcher.flush(gl);
            }

            // 3. Badges d'icônes 76x76 pour les 12 jeux (1 seul draw call groupé !)
            pipe.glass_u.upload(gl, t, 0.0, [1.0, 1.0, 1.0], 76.0 * sx, 76.0 * sy, 16.0 * sy, vp_w, vp_h);
            batcher.begin();
            for slot in 0..PAGE_SIZE {
                let idx = start + slot;
                if idx >= GAME_HUB_ITEMS.len() { break; }
                let game = &GAME_HUB_ITEMS[idx];
                let c = slot % cols;
                let r = slot / cols;
                let lift = if idx == sel { 7.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let accent = get_game_accent(game);
                batcher.push_px_quad(x + 22.0 * sx, y + 26.0 * sy, 76.0 * sx, 76.0 * sy, vp_w, vp_h, [accent[0], accent[1], accent[2], 0.85]);
            }
            batcher.flush(gl);

            fonts.begin();
            fonts.queue_text(PAGE_HEADERS[page], px0 + 48.0 * sx, py0 + 38.0 * sy, 36.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            fonts.queue_text("[D-PAD] 36 JEUX   [OK] JOUER   [B] FERMER", px0 + panel_w - 640.0 * sx, py0 + 44.0 * sy, 24.0 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);

            for slot in 0..PAGE_SIZE {
                let idx = start + slot;
                if idx >= GAME_HUB_ITEMS.len() { break; }
                let game = &GAME_HUB_ITEMS[idx];
                let c = slot % cols;
                let r = slot / cols;
                let lift = if idx == sel { 7.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;

                let tag = if game.is_wad {
                    "WAD"
                } else if game.id.starts_with("gta") {
                    "GTA"
                } else if game.category.contains("RPG") {
                    "RPG"
                } else if game.category.contains("COURSE") {
                    "CAR"
                } else {
                    "32B"
                };
                fonts.queue_text(tag, x + 36.0 * sx, y + 50.0 * sy, 26.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
                fonts.queue_text(game.category, x + 114.0 * sx, y + 48.0 * sy, 21.0 * sy, vp_w, vp_h, [1.0, 0.92, 0.76, 0.92]);
                fonts.queue_text(game.title, x + 22.0 * sx, y + 128.0 * sy, 24.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            }
            fonts.flush(gl);
        }

        ActiveFolderKind::Gaia => {
            let cols = 3usize;
            let cw = 496.0 * sx;
            let ch = 316.0 * sy;
            let gx = 32.0 * sx;
            let gy = 30.0 * sy;
            let grid_x0 = px0 + (panel_w - (cw * 3.0 + gx * 2.0)) * 0.5;
            let grid_y0 = py0 + 116.0 * sy;

            const GAIA_TAGS: [&str; 6] = ["CONFIG", "LIGHT", "SOC", "NET", "AUDIO", "VAULT"];

            // 1. Modules non-sélectionnés (1 draw call)
            pipe.glass_u.upload(gl, t, 0.0, atmo.glass_border, cw, ch, 24.0 * sy, vp_w, vp_h);
            batcher.begin();
            for (i, m) in GAIA_MODULES.iter().enumerate() {
                if i == sel { continue; }
                let c = i % cols;
                let r = i / cols;
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy);
                batcher.push_px_quad(x, y, cw, ch, vp_w, vp_h, [m.accent_rgb[0] * 0.42, m.accent_rgb[1] * 0.42, m.accent_rgb[2] * 0.42, 0.38]);
            }
            batcher.flush(gl);

            // 2. Module sélectionné (1 draw call avec élévation et bordure d'accent)
            if sel < GAIA_MODULES.len() {
                let m = &GAIA_MODULES[sel];
                let c = sel % cols;
                let r = sel / cols;
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - 8.0 * sy;
                pipe.glass_u.upload(gl, t, 1.0, m.accent_rgb, cw, ch, 24.0 * sy, vp_w, vp_h);
                batcher.begin();
                batcher.push_px_quad(x, y, cw, ch, vp_w, vp_h, [m.accent_rgb[0] * 0.45, m.accent_rgb[1] * 0.45, m.accent_rgb[2] * 0.45, 0.42]);
                batcher.flush(gl);
            }

            // 3. Badges des modules GAIA (76x76 px, 1 seul draw call groupé)
            pipe.glass_u.upload(gl, t, 0.0, [1.0, 1.0, 1.0], 76.0 * sx, 76.0 * sy, 18.0 * sy, vp_w, vp_h);
            batcher.begin();
            for (i, m) in GAIA_MODULES.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 8.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                batcher.push_px_quad(x + 32.0 * sx, y + 30.0 * sy, 76.0 * sx, 76.0 * sy, vp_w, vp_h, [m.accent_rgb[0], m.accent_rgb[1], m.accent_rgb[2], 0.88]);
            }
            batcher.flush(gl);

            fonts.begin();
            fonts.queue_text("GAIA  ·  MODULES SYSTEME", px0 + 48.0 * sx, py0 + 38.0 * sy, 38.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
            fonts.queue_text("[OK] OUVRIR   [B] RETOUR", px0 + panel_w - 420.0 * sx, py0 + 44.0 * sy, 26.0 * sy, vp_w, vp_h, [0.90, 0.93, 0.98, 0.88]);
            for (i, m) in GAIA_MODULES.iter().enumerate() {
                let c = i % cols;
                let r = i / cols;
                let lift = if i == sel { 8.0 * sy } else { 0.0 };
                let x = grid_x0 + (c as f32) * (cw + gx);
                let y = grid_y0 + (r as f32) * (ch + gy) - lift;
                let tag = GAIA_TAGS[i.min(5)];
                fonts.queue_text(tag, x + 44.0 * sx, y + 54.0 * sy, 22.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
                fonts.queue_text(m.title, x + 32.0 * sx, y + 140.0 * sy, 32.0 * sy, vp_w, vp_h, [1.0, 1.0, 1.0, 0.98]);
                fonts.queue_text(m.subtitle, x + 32.0 * sx, y + 196.0 * sy, 22.0 * sy, vp_w, vp_h, [0.88, 0.91, 0.96, 0.88]);
            }
            fonts.flush(gl);
        }

        ActiveFolderKind::None => {}
    }
}'''

def update_renderer():
    path = r"C:\GAIA-TV\gaia-native\src\renderer.rs"
    with open(path, "r", encoding="utf-8") as f:
        code = f.read()

    # 1. Mise à jour de GLASS_CARD_FRAG
    frag_pattern = re.compile(r'pub const GLASS_CARD_FRAG: &str = r#".*?"#;', re.DOTALL)
    if frag_pattern.search(code):
        code = frag_pattern.sub(NEW_GLASS_FRAG, code)
        print("[OK] GLASS_CARD_FRAG replaced in src/renderer.rs")
    else:
        print("[WARN] GLASS_CARD_FRAG pattern not found")

    # 2. Mise à jour de render_large_glass_folder_modal
    modal_pattern = re.compile(r'/// Rendu en GRANDE TUILE translucide des dossiers.*?ActiveFolderKind::None => \{\}\s*\}', re.DOTALL)
    if modal_pattern.search(code):
        code = modal_pattern.sub(NEW_MODAL_FN, code)
        print("[OK] render_large_glass_folder_modal replaced in src/renderer.rs")
    else:
        print("[WARN] render_large_glass_folder_modal pattern not found")

    # 3. God rays et pétales Sakura dans LIVE_LANDSCAPE_FRAG
    if "p_layer" not in code:
        sakura_branch_anchor = "sakura_col *= mix(0.85, 1.25, 1.0 - u_star_alpha * 0.30);\n        col = mix(col, sakura_col, blossom * 0.95);\n    }"
        sakura_petal_addition = '''sakura_col *= mix(0.85, 1.25, 1.0 - u_star_alpha * 0.30);
        col = mix(col, sakura_col, blossom * 0.95);
    }

    // Pétales de cerisier dérivant doucement au vent (Sakura drift)
    if (u_rain_intensity < 0.05 && u_snow_intensity < 0.05) {
        for (int p_layer = 0; p_layer < 2; p_layer++) {
            float p_scale = (p_layer == 0) ? 14.0 : 22.0;
            float p_speed_x = (p_layer == 0) ? -0.22 : -0.14;
            float p_speed_y = (p_layer == 0) ? -0.08 : -0.05;
            vec2 p_grid = vec2(
                uv.x * p_scale * 1.7778 + u_time * p_speed_x + sin(u_time * 0.8 + uv.y * 5.0) * 0.45,
                uv.y * p_scale + u_time * p_speed_y + cos(u_time * 0.7 + uv.x * 4.0) * 0.35
            );
            vec2 p_id = floor(p_grid);
            float p_r = hash21(p_id + float(p_layer) * 31.0);
            if (p_r > 0.87) {
                vec2 p_f = fract(p_grid) - 0.5;
                float p_ang = u_time * 1.6 + p_r * 20.0;
                vec2 p_rot = vec2(
                    p_f.x * cos(p_ang) - p_f.y * sin(p_ang),
                    p_f.x * sin(p_ang) + p_f.y * cos(p_ang)
                );
                float p_shape = length(p_rot * vec2(2.1, 1.0));
                float p_mask = smoothstep(0.22, 0.06, p_shape) * (0.65 + 0.35 * sin(u_time * 2.5 + p_r * 12.0));
                vec3 p_col = mix(vec3(0.98, 0.65, 0.78), vec3(1.0, 0.90, 0.95), p_r);
                col = mix(col, p_col, p_mask * ((p_layer == 0) ? 0.75 : 0.45));
            }
        }
    }'''
        if sakura_branch_anchor in code:
            code = code.replace(sakura_branch_anchor, sakura_petal_addition, 1)
            print("[OK] Sakura petal drift added to LIVE_LANDSCAPE_FRAG")
        else:
            print("[WARN] Sakura branch anchor not found")

    if "ray_pat" not in code:
        godray_anchor = "vec3 mid_sky = mix(u_sky_horizon, u_sky_top, 0.48) + vec3(0.04, 0.02, 0.06) * (1.0 - sky_t);"
        godray_addition = '''vec3 mid_sky = mix(u_sky_horizon, u_sky_top, 0.48) + vec3(0.04, 0.02, 0.06) * (1.0 - sky_t);

    // Rayons crépusculaires subtils (God rays)
    if (u_star_alpha < 0.65 && sky_t > 0.0) {
        vec2 ray_p = (uv - u_sun_pos) * vec2(1.7778, 1.0);
        float ray_ang = atan(ray_p.y, ray_p.x);
        float ray_dist = length(ray_p);
        float ray_pat = pow(sin(ray_ang * 11.0 + u_time * 0.08) * 0.5 + 0.5, 3.0);
        float ray_fade = exp(-ray_dist * 2.8) * smoothstep(0.0, 0.35, sky_t);
        col += u_sun_color * ray_pat * ray_fade * 0.16 * (1.0 - u_cloud_cover * 0.7);
    }'''
        if godray_anchor in code:
            code = code.replace(godray_anchor, godray_addition, 1)
            print("[OK] God rays added to LIVE_LANDSCAPE_FRAG")
        else:
            print("[WARN] God rays anchor not found")

    with open(path, "w", encoding="utf-8") as f:
        f.write(code)

update_renderer()
