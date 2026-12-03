# -*- coding: utf-8 -*-
import os
import shutil

ROOT = r"C:\GAIA-TV\gaia-native"

def backup(filepath):
    bak = filepath + ".bak"
    if not os.path.exists(bak) and os.path.exists(filepath):
        shutil.copy2(filepath, bak)
        print(f"[OK] Backup créé : {bak}")

def update_app_shell():
    path = os.path.join(ROOT, "src", "app_shell.rs")
    backup(path)
    with open(path, "r", encoding="utf-8") as f:
        content = f.read()

    old_up = """        } else {
            if self.selected_note < 4 {
                self.selected_note = (self.selected_note + 3) % 4;
            } else if self.selected_note == 5 {
                self.selected_note = 4; // Météo -> Horloge
            }
            self.detail_view.selected_note = self.selected_note;
        }"""

    new_up = """        } else {
            self.selected_note = if self.selected_note == 0 { 5 } else { self.selected_note - 1 };
            self.detail_view.selected_note = self.selected_note;
        }"""

    old_down = """        } else {
            if self.selected_note < 4 {
                self.selected_note = (self.selected_note + 1) % 4;
            } else if self.selected_note == 4 {
                self.selected_note = 5; // Horloge -> Météo
            }
            self.detail_view.selected_note = self.selected_note;
        }"""

    new_down = """        } else {
            self.selected_note = (self.selected_note + 1) % 6;
            self.detail_view.selected_note = self.selected_note;
        }"""

    if old_up in content:
        content = content.replace(old_up, new_up)
    if old_down in content:
        content = content.replace(old_down, new_down)

    with open(path, "w", encoding="utf-8") as f:
        f.write(content)
    print("[OK] app_shell.rs mis à jour pour la navigation fluide dans les 6 flux mondiaux")

def update_gaia_pc():
    path = os.path.join(ROOT, "src", "bin", "gaia_pc.rs")
    backup(path)
    with open(path, "r", encoding="utf-8") as f:
        content = f.read()

    # Ajout du champ chalk_header dans AppDesktop
    if "chalk_header: ChalkLeftHeaderBuf," not in content:
        insert_marker = "    frame_counter: u32,"
        content = content.replace(insert_marker, "    frame_counter: u32,\n    chalk_header: ChalkLeftHeaderBuf,")

    if "chalk_header: ChalkLeftHeaderBuf::new()," not in content:
        insert_marker = "            frame_counter: 0,"
        content = content.replace(insert_marker, "            frame_counter: 0,\n            chalk_header: ChalkLeftHeaderBuf::new(),")

    # Import de ChalkLeftHeaderBuf si manquant
    if "ChalkLeftHeaderBuf" not in content:
        content = content.replace("use gaia::renderer::{", "use gaia::renderer::{\n    ChalkLeftHeaderBuf,")

    # Remplacement du bloc de rendu de l'écran de veille
    old_zen_render = """                        } else {
                            // Mode Écran de Veille (Ardoise Zen Calligraphique)
                            gl.disable(glow::BLEND);
                            gl.use_program(Some(screensaver_prog));

                            if let Some(loc) = screensaver_uniforms.time { gl.uniform_1_f32(Some(&loc), t); }
                            if let Some(loc) = screensaver_uniforms.resolution { gl.uniform_2_f32(Some(&loc), 1920.0, 1080.0); }
                            if let Some(loc) = screensaver_uniforms.screensaver { gl.uniform_1_f32(Some(&loc), 1.0); }
                            if let Some(loc) = screensaver_uniforms.selected_note { gl.uniform_1_i32(Some(&loc), self.state.selected_note as i32); }
                            if let Some(loc) = screensaver_uniforms.detail_open { gl.uniform_1_f32(Some(&loc), if self.state.detail_view.open { 1.0 } else { 0.0 }); }

                            gl.active_texture(glow::TEXTURE1);
                            gl.bind_texture(glow::TEXTURE_2D, Some(textures.tex_zen));
                            if let Some(loc) = screensaver_uniforms.tex_zen { gl.uniform_1_i32(Some(&loc), 1); }

                            gl.bind_vertex_array(Some(quad_vao));
                            gl.draw_arrays(glow::TRIANGLES, 0, 6);
                            gl.bind_vertex_array(None);

                            fonts.begin();
                            let mut text_fn = |s: &str, x: f32, y: f32, scale: f32, col: [f32; 4]| {
                                fonts.queue_text(s, x, y, 20.0 * scale, 1920.0, 1080.0, col);
                            };

                            if self.state.detail_view.open {
                                render_chalkboard_detail_card(
                                    gl,
                                    batcher,
                                    &self.state.detail_view,
                                    1920.0,
                                    1080.0,
                                    &mut text_fn,
                                );
                            }
                            fonts.flush(gl);
                        }"""

    new_zen_render = """                        } else {
                            // Mode Écran de Veille Interactif (Horloge réelle, Carte du Monde, Flux continu d'informations)
                            fonts.begin();
                            let mut text_fn = |s: &str, x: f32, y: f32, scale: f32, col: [f32; 4]| {
                                fonts.queue_text(s, x, y, 20.0 * scale, 1920.0, 1080.0, col);
                            };

                            gaia::renderer::render_interactive_screensaver(
                                gl,
                                batcher,
                                &mut self.chalk_header,
                                self.state.selected_note,
                                t,
                                1920.0,
                                1080.0,
                                &mut text_fn,
                            );

                            if self.state.detail_view.open {
                                render_chalkboard_detail_card(
                                    gl,
                                    batcher,
                                    &self.state.detail_view,
                                    1920.0,
                                    1080.0,
                                    &mut text_fn,
                                );
                            }
                            fonts.flush(gl);
                        }"""

    if old_zen_render in content:
        content = content.replace(old_zen_render, new_zen_render)

    # Remplacement du log de confirmation pour les jeux
    old_confirm_log = """                    KeyCode::Enter | KeyCode::Space => {
                        let target = self.state.on_confirm();
                        println!("Action Confirmée : {:?}", target);
                    }"""

    new_confirm_log = """                    KeyCode::Enter | KeyCode::Space => {
                        let target = self.state.on_confirm();
                        match target {
                            gaia::spatial_os::LaunchTarget::RetroGame(id, sys, core, rom) => {
                                println!("🎮 [PC GAMING] Lancement Jeu : {} ({}) | Core: {} | ROM: {}", id, sys, core, rom);
                            }
                            gaia::spatial_os::LaunchTarget::DoomWad(wad, map) => {
                                println!("🔫 [PC DOOM] Lancement WAD : {} (Map: {})", wad, map);
                            }
                            gaia::spatial_os::LaunchTarget::AndroidApp(pkg) => {
                                println!("📱 [PC APP] Application : {}", pkg);
                            }
                            other => {
                                println!("Action Confirmée : {:?}", other);
                            }
                        }
                    }"""

    if old_confirm_log in content:
        content = content.replace(old_confirm_log, new_confirm_log)

    with open(path, "w", encoding="utf-8") as f:
        f.write(content)
    print("[OK] gaia_pc.rs mis à jour avec l'écran de veille interactif et logs de jeux")

def update_lib_screensaver():
    path = os.path.join(ROOT, "src", "lib.rs")
    with open(path, "r", encoding="utf-8") as f:
        content = f.read()

    # Ajout du champ chalk_header dans GaiaApp si nécessaire
    if "chalk_header: crate::renderer::ChalkLeftHeaderBuf," not in content:
        insert_marker = "    audio: crate::audio_soundtrack::AmbientSoundtrack,"
        if insert_marker in content:
            content = content.replace(insert_marker, "    chalk_header: crate::renderer::ChalkLeftHeaderBuf,\n" + insert_marker)

    if "chalk_header: crate::renderer::ChalkLeftHeaderBuf::new()," not in content:
        insert_marker = "            audio: crate::audio_soundtrack::AmbientSoundtrack::new(),"
        if insert_marker in content:
            content = content.replace(insert_marker, "            chalk_header: crate::renderer::ChalkLeftHeaderBuf::new(),\n" + insert_marker)

    # Remplacement du rendu screensaver dans lib.rs
    old_zen_block = """                s.gl.active_texture(glow::TEXTURE1);
                s.gl.bind_texture(glow::TEXTURE_2D, Some(s.ui_tex.tex_zen));
                if let Some(loc) = &s.tex_zen_loc { s.gl.uniform_1_i32(Some(loc), 1); }

                s.gl.bind_vertex_array(Some(s.vao));
                s.gl.draw_arrays(glow::TRIANGLES, 0, 6);
                s.gl.bind_vertex_array(None);

                let fonts_ptr = &mut s.fonts as *mut font_renderer::FontRenderer;
                s.fonts.begin();
                let mut text_fn = |text: &str, x: f32, y: f32, scale: f32, col: [f32; 4]| {
                    (*fonts_ptr).queue_text(text, x, y, 20.0 * scale, 1920.0, 1080.0, col);
                };

                if self.shell.detail_view.open {
                    crate::renderer::render_chalkboard_detail_card(
                        &s.gl,
                        &mut s.ui_batcher,
                        &self.shell.detail_view,
                        1920.0,
                        1080.0,
                        &mut text_fn,
                    );
                }
                s.fonts.flush(&s.gl);"""

    new_zen_block = """                let fonts_ptr = &mut s.fonts as *mut font_renderer::FontRenderer;
                s.fonts.begin();
                let mut text_fn = |text: &str, x: f32, y: f32, scale: f32, col: [f32; 4]| {
                    (*fonts_ptr).queue_text(text, x, y, 20.0 * scale, 1920.0, 1080.0, col);
                };

                let t_now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f32()).unwrap_or(0.0);
                crate::renderer::render_interactive_screensaver(
                    &s.gl,
                    &mut s.ui_batcher,
                    &mut self.chalk_header,
                    self.shell.selected_note,
                    t_now,
                    1920.0,
                    1080.0,
                    &mut text_fn,
                );

                if self.shell.detail_view.open {
                    crate::renderer::render_chalkboard_detail_card(
                        &s.gl,
                        &mut s.ui_batcher,
                        &self.shell.detail_view,
                        1920.0,
                        1080.0,
                        &mut text_fn,
                    );
                }
                s.fonts.flush(&s.gl);"""

    if old_zen_block in content:
        content = content.replace(old_zen_block, new_zen_block)

    with open(path, "w", encoding="utf-8") as f:
        f.write(content)
    print("[OK] lib.rs mis à jour avec le rendu de l'écran de veille interactif TV")

update_app_shell()
update_gaia_pc()
update_lib_screensaver()
print("Étape 5 terminée avec succès.")
