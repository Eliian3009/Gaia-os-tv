//! GAIA-TV OS — Catalogue Réel Statique Sans Allocation (folder_catalog.rs)
//! Catégories : Jeux/.WAD, VOD, Musique, Sources HDMI, Apps, Dossiers/USB, Paramètres, GAIA Tools.
//! 0 allocation dynamique par frame, 0 discard GLSL, budget < 35 Mo RAM.

use crate::folder_navigation::CategoryFolder;
use crate::folder_view_renderer::FolderEntryView;

#[derive(Clone, Copy)]
pub struct StaticCatalogItem {
    pub title: &'static str,
    pub subtitle: &'static str,
    pub meta_tag: &'static str,
    pub target_id: &'static str,
    pub accent_rgb: [f32; 3],
}

pub const GAMES_ITEMS: [StaticCatalogItem; 7] = [
    StaticCatalogItem {
        title: "DOOM (1993)",
        subtitle: "Campagne E1M1-E4M9 · DOOM.WAD / freedoom1.wad",
        meta_tag: ".WAD",
        target_id: "wad:doom1",
        accent_rgb: [0.92, 0.36, 0.22],
    },
    StaticCatalogItem {
        title: "DOOM II : Hell on Earth",
        subtitle: "Campagne MAP01-MAP32 · DOOM2.WAD / freedoom2.wad",
        meta_tag: ".WAD",
        target_id: "wad:doom2",
        accent_rgb: [0.95, 0.26, 0.20],
    },
    StaticCatalogItem {
        title: "Final DOOM : Plutonia",
        subtitle: "Pack tactique · PLUTONIA.WAD",
        meta_tag: ".WAD",
        target_id: "wad:plutonia",
        accent_rgb: [0.88, 0.48, 0.18],
    },
    StaticCatalogItem {
        title: "Final DOOM : TNT Evilution",
        subtitle: "Campagne TNT · TNT.WAD",
        meta_tag: ".WAD",
        target_id: "wad:tnt",
        accent_rgb: [0.90, 0.58, 0.20],
    },
    StaticCatalogItem {
        title: "Freedoom Phase 1 & 2",
        subtitle: "Archives libres · freedoom1.wad / freedoom2.wad",
        meta_tag: "LIBRE",
        target_id: "wad:freedoom",
        accent_rgb: [0.25, 0.82, 0.60],
    },
    StaticCatalogItem {
        title: "Rétro / ROMs (.ch8, .zip, etc.)",
        subtitle: "Stockage /sdcard/Android/data/org.gaiatv.gaia/files/wads",
        meta_tag: "ROM",
        target_id: "dir:wads",
        accent_rgb: [0.45, 0.68, 0.96],
    },
    StaticCatalogItem {
        title: "Sauvegardes DOOM (.dsg)",
        subtitle: "Emplacements doomsav0..5.dsg persistants",
        meta_tag: "SAVES",
        target_id: "dir:doom_saves",
        accent_rgb: [0.75, 0.60, 0.92],
    },
];

pub const VOD_ITEMS: [StaticCatalogItem; 6] = [
    StaticCatalogItem {
        title: "Netflix",
        subtitle: "Streaming 4K HDR · Lancement application Android TV",
        meta_tag: "APP",
        target_id: "pkg:com.netflix.ninja",
        accent_rgb: [0.92, 0.22, 0.28],
    },
    StaticCatalogItem {
        title: "SmartTube / YouTube",
        subtitle: "Vidéos & chaînes · Lancement application TV",
        meta_tag: "APP",
        target_id: "pkg:org.smarttubeapp.stable",
        accent_rgb: [0.96, 0.35, 0.25],
    },
    StaticCatalogItem {
        title: "Prime Video",
        subtitle: "Films & séries · Lancement application Android TV",
        meta_tag: "APP",
        target_id: "pkg:com.amazon.amazonvideo.livingroom",
        accent_rgb: [0.22, 0.68, 0.96],
    },
    StaticCatalogItem {
        title: "Disney+",
        subtitle: "Catalogues films & séries · Lancement application",
        meta_tag: "APP",
        target_id: "pkg:com.disney.disneyplus",
        accent_rgb: [0.26, 0.52, 0.95],
    },
    StaticCatalogItem {
        title: "Plex",
        subtitle: "Serveur multimédia personnel · Lancement application",
        meta_tag: "MEDIA",
        target_id: "pkg:com.plexapp.android",
        accent_rgb: [0.95, 0.66, 0.18],
    },
    StaticCatalogItem {
        title: "VLC / Lecteur Vidéo",
        subtitle: "Lecture locale & réseau · Lancement application",
        meta_tag: "LOCAL",
        target_id: "pkg:org.videolan.vlc",
        accent_rgb: [0.96, 0.54, 0.16],
    },
];

pub const MUSIC_ITEMS: [StaticCatalogItem; 4] = [
    StaticCatalogItem {
        title: "Spotify",
        subtitle: "Lecture musicale & playlists · Application TV",
        meta_tag: "AUDIO",
        target_id: "pkg:com.spotify.tv.android",
        accent_rgb: [0.20, 0.85, 0.48],
    },
    StaticCatalogItem {
        title: "Synthé FM OPL2 & Pistes .MUS",
        subtitle: "Musiques DOOM (D_E1M1, etc.) & nappes ambiantes",
        meta_tag: "FM OPL2",
        target_id: "audio:opl2_mus",
        accent_rgb: [0.24, 0.82, 0.76],
    },
    StaticCatalogItem {
        title: "Mixeur AAudio Temps Réel",
        subtitle: "Flux bas niveau 44 100 Hz sans verrou",
        meta_tag: "AAUDIO",
        target_id: "audio:aaudio_mixer",
        accent_rgb: [0.36, 0.78, 0.92],
    },
    StaticCatalogItem {
        title: "Fichiers Audio Locaux / USB",
        subtitle: "Exploration des dossiers médias sur la TV",
        meta_tag: "USB/FS",
        target_id: "dir:media_audio",
        accent_rgb: [0.56, 0.68, 0.94],
    },
];

pub const SOURCES_ITEMS: [StaticCatalogItem; 4] = [
    StaticCatalogItem {
        title: "HDMI 1",
        subtitle: "Entrée matérielle TCL #1 · Commutation directe",
        meta_tag: "HDMI 1",
        target_id: "hdmi:1",
        accent_rgb: [0.22, 0.76, 0.94],
    },
    StaticCatalogItem {
        title: "HDMI 2",
        subtitle: "Entrée matérielle TCL #2 · Console / PC / Box",
        meta_tag: "HDMI 2",
        target_id: "hdmi:2",
        accent_rgb: [0.28, 0.62, 0.96],
    },
    StaticCatalogItem {
        title: "HDMI 3 (eARC)",
        subtitle: "Entrée matérielle TCL #3 & retour audio eARC",
        meta_tag: "eARC",
        target_id: "hdmi:3",
        accent_rgb: [0.64, 0.46, 0.96],
    },
    StaticCatalogItem {
        title: "Sources / Entrées Android TV",
        subtitle: "Ouverture du sélecteur d'entrées / TvInputManager",
        meta_tag: "INPUTS",
        target_id: "sys:tv_inputs",
        accent_rgb: [0.92, 0.64, 0.22],
    },
];

pub const INSTALLED_APPS_ITEMS: [StaticCatalogItem; 3] = [
    StaticCatalogItem {
        title: "Catalogue Apps Installées",
        subtitle: "Liste synchronisée des applications Android TV",
        meta_tag: "APPS",
        target_id: "sys:installed_apps",
        accent_rgb: [0.58, 0.45, 0.95],
    },
    StaticCatalogItem {
        title: "Reprendre la Lecture (WatchNext)",
        subtitle: "Programmes récents & reprise rapide Android TV",
        meta_tag: "WATCHNEXT",
        target_id: "sys:watch_next",
        accent_rgb: [0.95, 0.72, 0.25],
    },
    StaticCatalogItem {
        title: "Gestionnaire d'Applications",
        subtitle: "Paramètres système des apps installées sur la TV",
        meta_tag: "ANDROID",
        target_id: "sys:manage_apps",
        accent_rgb: [0.46, 0.74, 0.92],
    },
];

pub const FOLDERS_USB_ITEMS: [StaticCatalogItem; 4] = [
    StaticCatalogItem {
        title: "Dossier WADs & ROMs",
        subtitle: "/sdcard/Android/data/org.gaiatv.gaia/files/wads",
        meta_tag: "WADS",
        target_id: "dir:wads",
        accent_rgb: [0.92, 0.44, 0.26],
    },
    StaticCatalogItem {
        title: "Sauvegardes (.dsg) & État",
        subtitle: "/sdcard/Android/data/org.gaiatv.gaia/files/doom_saves",
        meta_tag: "SAVES",
        target_id: "dir:doom_saves",
        accent_rgb: [0.35, 0.78, 0.88],
    },
    StaticCatalogItem {
        title: "Stockage Interne (Quota 11 Go)",
        subtitle: "Surveillance des 11 Go alloués sur les 22 Go flash",
        meta_tag: "11 GO MAX",
        target_id: "dir:internal_11g",
        accent_rgb: [0.26, 0.84, 0.64],
    },
    StaticCatalogItem {
        title: "Clés USB & Stockage Externe",
        subtitle: "Parcours /mnt/media_rw et /storage",
        meta_tag: "USB",
        target_id: "dir:usb_mounts",
        accent_rgb: [0.94, 0.68, 0.24],
    },
];

pub const SETTINGS_ITEMS: [StaticCatalogItem; 4] = [
    StaticCatalogItem {
        title: "Paramètres Android TV",
        subtitle: "Réglages généraux du téléviseur TCL",
        meta_tag: "SYSTÈME",
        target_id: "sys:settings",
        accent_rgb: [0.74, 0.78, 0.86],
    },
    StaticCatalogItem {
        title: "Mode Nuit & Confort Visuel",
        subtitle: "Réduction de l'éblouissement en soirée",
        meta_tag: "NUIT",
        target_id: "cfg:night_mode",
        accent_rgb: [0.45, 0.56, 0.88],
    },
    StaticCatalogItem {
        title: "Cadence & Budget Thermique",
        subtitle: "V-Sync EGL, 24/30/60 FPS & protection SoC Realtek",
        meta_tag: "FPS / °C",
        target_id: "cfg:fps_thermal",
        accent_rgb: [0.92, 0.52, 0.26],
    },
    StaticCatalogItem {
        title: "Launcher & Touche HOME",
        subtitle: "Accueil par défaut & interception HOME/GUIDE",
        meta_tag: "HOME",
        target_id: "cfg:home_launcher",
        accent_rgb: [0.30, 0.82, 0.70],
    },
];

pub const GAIA_TOOLS_ITEMS: [StaticCatalogItem; 6] = [
    StaticCatalogItem {
        title: "Télémétrie SoC Realtek & RAM",
        subtitle: "Température, RAM (< 35 Mo cible) & sockets réseau",
        meta_tag: "REALTEK",
        target_id: "tool:telemetry",
        accent_rgb: [0.22, 0.90, 0.68],
    },
    StaticCatalogItem {
        title: "Contrôle Second Écran (:8080)",
        subtitle: "Pilotage et état local sur le port :8080",
        meta_tag: ":8080",
        target_id: "tool:web_8080",
        accent_rgb: [0.26, 0.76, 0.96],
    },
    StaticCatalogItem {
        title: "Astronomie & Éphémérides Québec",
        subtitle: "Lever / coucher du soleil & repères locaux",
        meta_tag: "QUÉBEC",
        target_id: "tool:astronomy_qc",
        accent_rgb: [0.96, 0.74, 0.28],
    },
    StaticCatalogItem {
        title: "Citations & Mode Veille / Craie",
        subtitle: "Citations quotidiennes & tableau de veille automatique",
        meta_tag: "VEILLE",
        target_id: "tool:quotes_chalk",
        accent_rgb: [0.78, 0.86, 0.62],
    },
    StaticCatalogItem {
        title: "Cache Shaders PowerVR & Logs",
        subtitle: "État du cache binaire GLSL (< 1 ms) & diagnostic",
        meta_tag: "POWERVR",
        target_id: "tool:shader_cache",
        accent_rgb: [0.68, 0.52, 0.94],
    },
    StaticCatalogItem {
        title: "NetStream (Caméras & Flux RTSP)",
        subtitle: "Découverte ONVIF & flux H.264/RTSP (gaia-companion)",
        meta_tag: "RTSP",
        target_id: "tool:netstream",
        accent_rgb: [0.24, 0.80, 0.88],
    },
];

pub const fn catalog_slice(folder: CategoryFolder) -> &'static [StaticCatalogItem] {
    match folder {
        CategoryFolder::Games => &GAMES_ITEMS,
        CategoryFolder::Vod => &VOD_ITEMS,
        CategoryFolder::Music => &MUSIC_ITEMS,
        CategoryFolder::Sources => &SOURCES_ITEMS,
        CategoryFolder::InstalledApps => &INSTALLED_APPS_ITEMS,
        CategoryFolder::FoldersUsb => &FOLDERS_USB_ITEMS,
        CategoryFolder::Settings => &SETTINGS_ITEMS,
        CategoryFolder::GaiaTools => &GAIA_TOOLS_ITEMS,
    }
}

/// Remplit un tampon fixe sur la pile (aucune allocation heap par frame).
pub fn fill_folder_views<'a>(
    folder: CategoryFolder,
    out: &mut [Option<FolderEntryView<'a>>],
    out_len: &mut usize,
) {
    let items = catalog_slice(folder);
    let n = items.len().min(out.len());
    for i in 0..n {
        let it = &items[i];
        out[i] = Some(FolderEntryView {
            title: it.title,
            subtitle: it.subtitle,
            meta_tag: it.meta_tag,
            accent_rgb: it.accent_rgb,
        });
    }
    *out_len = n;
}

/// Route un identifiant cible de catalogue (`target_id`) vers les actions matérielles / Android
pub fn dispatch_catalog_target(target_id: &'static str) {
    if let Some(wad_kind) = target_id.strip_prefix("wad:") {
        log::info!("GAIA-LAUNCH WAD -> {}", wad_kind);
        let (wad, map) = match wad_kind {
            "doom1" => ("DOOM.WAD", "E1M1"),
            "doom2" => ("DOOM2.WAD", "MAP01"),
            "plutonia" => ("PLUTONIA.WAD", "MAP01"),
            "tnt" => ("TNT.WAD", "MAP01"),
            "freedoom" => ("freedoom1.wad", "E1M1"),
            _ => ("DOOM.WAD", "E1M1"),
        };
        if let Ok(mut st) = crate::spatial_os::global_state().lock() {
            st.pending_launch = crate::spatial_os::LaunchTarget::DoomWad(wad, map);
        }
    } else if let Some(pkg) = target_id.strip_prefix("pkg:") {
        log::info!("GAIA-LAUNCH APP -> {}", pkg);
        let actual_pkg = if pkg == "org.smarttubeapp.stable" {
            "org.smarttube.stable"
        } else {
            pkg
        };
        if let Ok(mut st) = crate::spatial_os::global_state().lock() {
            st.pending_launch = crate::spatial_os::LaunchTarget::AndroidApp(actual_pkg);
        }
    } else if let Some(port) = target_id.strip_prefix("hdmi:") {
        log::info!("GAIA-LAUNCH HDMI -> {}", port);
        let src = match port {
            "1" => "HDMI1",
            "2" => "HDMI2",
            "3" => "HDMI3",
            _ => "HDMI1",
        };
        if let Ok(mut st) = crate::spatial_os::global_state().lock() {
            st.pending_launch = crate::spatial_os::LaunchTarget::TvSource(src);
        }
    } else if let Some(dir_tag) = target_id.strip_prefix("dir:") {
        log::info!("GAIA-OPEN DIR -> {}", dir_tag);
        if let Ok(mut st) = crate::spatial_os::global_state().lock() {
            st.pending_launch = crate::spatial_os::LaunchTarget::SystemAction(dir_tag);
        }
    } else if let Some(sys_act) = target_id.strip_prefix("sys:") {
        log::info!("GAIA-SYSTEM -> {}", sys_act);
        if let Ok(mut st) = crate::spatial_os::global_state().lock() {
            st.pending_launch = crate::spatial_os::LaunchTarget::SystemAction(sys_act);
        }
    } else {
        log::info!("GAIA-ACTION -> {}", target_id);
    }
}

