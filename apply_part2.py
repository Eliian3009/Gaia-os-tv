# -*- coding: utf-8 -*-
import os
import shutil

ROOT = r"C:\GAIA-TV\gaia-native"

def backup(filepath):
    bak = filepath + ".bak"
    if not os.path.exists(bak) and os.path.exists(filepath):
        shutil.copy2(filepath, bak)
        print(f"[OK] Backup créé : {bak}")

def update_lib():
    path = os.path.join(ROOT, "src", "lib.rs")
    backup(path)
    with open(path, "r", encoding="utf-8") as f:
        content = f.read()

    # 1. Mise à jour de pollLaunchTarget
    old_poll = """        match st.take_launch_target() {
            crate::spatial_os::LaunchTarget::None => String::new(),
            crate::spatial_os::LaunchTarget::AndroidApp(pkg) => format!("APP:{}", pkg),
            crate::spatial_os::LaunchTarget::DoomWad(wad, map) => format!("WAD:{}:{}", wad, map),
            crate::spatial_os::LaunchTarget::TvSource(src) => format!("HDMI:{}", src),
            crate::spatial_os::LaunchTarget::SystemAction(act) => format!("SYS:{}", act),
        }"""

    new_poll = """        match st.take_launch_target() {
            crate::spatial_os::LaunchTarget::None => String::new(),
            crate::spatial_os::LaunchTarget::AndroidApp(pkg) => format!("APP:{}", pkg),
            crate::spatial_os::LaunchTarget::DoomWad(wad, map) => format!("WAD:{}:{}", wad, map),
            crate::spatial_os::LaunchTarget::RetroGame(id, system, core, rom_tag) => format!("GAME:{}:{}:{}:{}", id, system, core, rom_tag),
            crate::spatial_os::LaunchTarget::TvSource(src) => format!("HDMI:{}", src),
            crate::spatial_os::LaunchTarget::SystemAction(act) => format!("SYS:{}", act),
        }"""

    if "LaunchTarget::RetroGame" not in content:
        assert old_poll in content, "old_poll introuvable dans lib.rs"
        content = content.replace(old_poll, new_poll)

    # 2. Ajout de handle_launch_target dans GaiaApp
    method_code = """    fn handle_launch_target(&mut self, target: crate::spatial_os::LaunchTarget) {
        match target {
            crate::spatial_os::LaunchTarget::None => {}
            crate::spatial_os::LaunchTarget::AndroidApp(pkg) => {
                let _ = std::fs::write("/data/data/org.gaiatv.gaia/files/launch_cmd.txt", format!("APP:{}\\n", pkg));
                if let Ok(mut st) = crate::spatial_os::global_state().lock() {
                    st.pending_launch = target;
                }
                log::info!("GAIA-LAUNCH-APP -> {}", pkg);
                self.audio.trigger_door_open();
            }
            crate::spatial_os::LaunchTarget::DoomWad(wad, map) => {
                let _ = std::fs::write("/data/data/org.gaiatv.gaia/files/launch_cmd.txt", format!("WAD:{}:{}\\n", wad, map));
                if let Ok(mut st) = crate::spatial_os::global_state().lock() {
                    st.pending_launch = target;
                }
                log::info!("GAIA-LAUNCH-WAD -> {}:{}", wad, map);
                self.audio.trigger_door_open();
            }
            crate::spatial_os::LaunchTarget::RetroGame(id, system, core, rom_tag) => {
                let cmd = format!("GAME:{}:{}:{}:{}", id, system, core, rom_tag);
                let _ = std::fs::write("/data/data/org.gaiatv.gaia/files/launch_cmd.txt", format!("{}\\n", cmd));
                if let Ok(mut st) = crate::spatial_os::global_state().lock() {
                    st.pending_launch = target;
                }
                log::info!("GAIA-LAUNCH-GAME -> {}", cmd);
                self.audio.trigger_door_open();
            }
            crate::spatial_os::LaunchTarget::TvSource(src) => {
                let _ = std::fs::write("/data/data/org.gaiatv.gaia/files/launch_cmd.txt", format!("HDMI:{}\\n", src));
                if let Ok(mut st) = crate::spatial_os::global_state().lock() {
                    st.pending_launch = target;
                }
                self.audio.trigger_door_open();
            }
            crate::spatial_os::LaunchTarget::SystemAction(act) => {
                let _ = std::fs::write("/data/data/org.gaiatv.gaia/files/launch_cmd.txt", format!("SYS:{}\\n", act));
                if let Ok(mut st) = crate::spatial_os::global_state().lock() {
                    st.pending_launch = target;
                }
                self.audio.trigger_door_open();
            }
        }
    }
"""

    if "fn handle_launch_target" not in content:
        insert_marker = "    fn activate_selected_cube(&mut self) {"
        assert insert_marker in content, "activate_selected_cube introuvable"
        content = content.replace(insert_marker, method_code + "\n" + insert_marker)

    # 3. Remplacement de self.shell.on_confirm();
    old_confirm_1 = """                    Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Select) | Key::Named(NamedKey::Space) => {
                        self.shell.on_confirm();
                        self.audio.trigger_chime();
                    }"""
    new_confirm_1 = """                    Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Select) | Key::Named(NamedKey::Space) => {
                        let t = self.shell.on_confirm();
                        self.handle_launch_target(t);
                        self.audio.trigger_chime();
                    }"""

    old_confirm_2 = """                            23 | 66 | 96 | 188 => {
                                self.shell.on_confirm();
                                self.audio.trigger_chime();
                            }"""
    new_confirm_2 = """                            23 | 66 | 96 | 188 => {
                                let t = self.shell.on_confirm();
                                self.handle_launch_target(t);
                                self.audio.trigger_chime();
                            }"""

    if "let t = self.shell.on_confirm();" not in content:
        content = content.replace(old_confirm_1, new_confirm_1)
        content = content.replace(old_confirm_2, new_confirm_2)

    with open(path, "w", encoding="utf-8") as f:
        f.write(content)
    print("[OK] lib.rs mis à jour avec le dispatching universel des jeux et des apps")

def update_main_activity():
    path = os.path.join(ROOT, "app", "src", "main", "java", "org", "gaiatv", "gaia", "MainActivity.java")
    backup(path)
    with open(path, "r", encoding="utf-8") as f:
        content = f.read()

    # Ajout du handling de GAME: dans dispatchLaunchTarget
    old_disp = """            if (target.startsWith("APP:")) {
                triggerHaptic(28);
                launchAndroidTvApp(target.substring(4));
            } else if (target.startsWith("HDMI:")) {"""

    new_disp = """            if (target.startsWith("APP:")) {
                triggerHaptic(28);
                launchAndroidTvApp(target.substring(4));
            } else if (target.startsWith("GAME:")) {
                triggerHaptic(35);
                String[] parts = target.substring(5).split(":");
                if (parts.length >= 4) {
                    launchRetroGame(parts[0], parts[1], parts[2], parts[3]);
                }
            } else if (target.startsWith("HDMI:")) {"""

    if "target.startsWith(\"GAME:\")" not in content:
        assert old_disp in content, "old_disp introuvable dans MainActivity.java"
        content = content.replace(old_disp, new_disp)

    # Ajout de launchRetroGame
    retro_method = """    private void launchRetroGame(String id, String system, String core, String romTag) {
        Log.i(TAG, "GAIA-LAUNCH-RETRO-GAME -> id=" + id + ", sys=" + system + ", core=" + core + ", tag=" + romTag);
        String[] sysDirs = {
            "/sdcard/ROMs/" + system,
            "/storage/emulated/0/ROMs/" + system,
            "/sdcard/RetroArch/roms/" + system,
            "/sdcard/ROMs",
            "/storage/emulated/0/ROMs"
        };
        String[] exts = {".chd", ".cue", ".bin", ".iso", ".pbp", ".sfc", ".smc", ".md", ".gen", ".zip", ".7z", ".wad"};

        java.io.File romFile = null;
        for (String dirPath : sysDirs) {
            java.io.File d = new java.io.File(dirPath);
            if (d.exists() && d.isDirectory()) {
                java.io.File[] files = d.listFiles();
                if (files != null) {
                    for (java.io.File f : files) {
                        String name = f.getName().toLowerCase();
                        if (name.contains(romTag.toLowerCase())) {
                            for (String ext : exts) {
                                if (name.endsWith(ext)) {
                                    romFile = f;
                                    break;
                                }
                            }
                        }
                        if (romFile != null) break;
                    }
                }
            }
            if (romFile != null) break;
        }

        String coreName = core.endsWith(".so") ? core : (core + "_libretro_android.so");
        String corePath = "/data/data/com.retroarch.ra32/cores/" + coreName;
        if (!new java.io.File(corePath).exists()) {
            java.io.File sdCore = new java.io.File("/sdcard/RetroArch/cores/" + coreName);
            if (sdCore.exists()) corePath = sdCore.getAbsolutePath();
            else {
                java.io.File sdDl = new java.io.File("/sdcard/RetroArch/downloads/" + coreName);
                if (sdDl.exists()) corePath = sdDl.getAbsolutePath();
            }
        }

        if (romFile != null) {
            try {
                try {
                    Runtime.getRuntime().exec(new String[]{"am", "force-stop", "com.retroarch.ra32"}).waitFor();
                } catch (Throwable ignored) {}
                Intent raIntent = new Intent();
                raIntent.setComponent(new ComponentName("com.retroarch.ra32", "com.retroarch.browser.mainmenu.MainMenuActivity"));
                raIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
                raIntent.putExtra("ROM", romFile.getAbsolutePath());
                raIntent.putExtra("LIBRETRO", corePath);
                Log.i(TAG, "GAIA-RETROARCH-RUN -> ROM: " + romFile.getAbsolutePath() + ", CORE: " + corePath);
                startActivity(raIntent);
                return;
            } catch (Throwable e) {
                Log.e(TAG, "GAIA-RETROARCH-FAIL", e);
            }
        } else {
            Log.w(TAG, "GAIA-ROM-NOT-FOUND -> " + romTag + " dans /sdcard/ROMs/" + system);
            runOnUiThread(() -> {
                try {
                    android.widget.Toast.makeText(this, "Jeu " + id.toUpperCase() + " : Placez la ROM dans /sdcard/ROMs/" + system + "/", android.widget.Toast.LENGTH_LONG).show();
                } catch (Throwable ignored) {}
            });
            launchAndroidTvApp("com.retroarch.ra32,com.retroarch,org.libretro.retroarch");
        }
    }
"""

    if "launchRetroGame(" not in content:
        insert_marker = "    private void launchAndroidTvApp(String candidatesCsv) {"
        assert insert_marker in content, "launchAndroidTvApp introuvable"
        content = content.replace(insert_marker, retro_method + "\n" + insert_marker)

    with open(path, "w", encoding="utf-8") as f:
        f.write(content)
    print("[OK] MainActivity.java mis à jour avec le lancement individuel des jeux RetroArch")

update_lib()
update_main_activity()
print("Étape 4-5 terminée avec succès.")
