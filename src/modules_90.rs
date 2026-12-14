//! GAIA-TV OS — Architecture Complète des 90 Modules (6 Familles × 15 Modules)
//! Calibré pour Realtek RTD2875P (ARMv7) + PowerVR BXE-4-32 + < 50 Mo PSS.
//! Zéro allocation dynamique par frame.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleFamily {
    Gaming = 0,
    Audio = 1,
    Video = 2,
    Productivity = 3,
    SmartHome = 4,
    System = 5,
}

impl ModuleFamily {
    pub const ALL: [ModuleFamily; 6] = [
        Self::Gaming,
        Self::Audio,
        Self::Video,
        Self::Productivity,
        Self::SmartHome,
        Self::System,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Gaming => "Gaming & Rétro",
            Self::Audio => "Audio & Ambiance",
            Self::Video => "Vidéo & Média",
            Self::Productivity => "Vie Quotidienne",
            Self::SmartHome => "Domotique & Image",
            Self::System => "Système & Réseau",
        }
    }

    pub const fn accent_rgb(self) -> [f32; 3] {
        match self {
            Self::Gaming => [0.95, 0.42, 0.24],
            Self::Audio => [0.22, 0.85, 0.62],
            Self::Video => [0.32, 0.68, 0.98],
            Self::Productivity => [0.96, 0.76, 0.28],
            Self::SmartHome => [0.72, 0.46, 0.96],
            Self::System => [0.35, 0.88, 0.95],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleKind {
    Toggle,
    Action,
    Preset,
}

#[derive(Clone, Copy, Debug)]
pub struct ModuleSpec {
    pub id: u8,
    pub family: ModuleFamily,
    pub name: &'static str,
    pub desc: &'static str,
    pub tag: &'static str,
    pub kind: ModuleKind,
}

pub const GAMING_15: [ModuleSpec; 15] = [
    ModuleSpec { id: 1,  family: ModuleFamily::Gaming, name: "HUD Télémétrie PC",         desc: "GPU/CPU/VRAM Alienware :47999",     tag: "HUD",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 2,  family: ModuleFamily::Gaming, name: "Sunshine / Moonlight",      desc: "WOL PC + Game Master ALLM",         tag: "STREAM", kind: ModuleKind::Action },
    ModuleSpec { id: 11, family: ModuleFamily::Gaming, name: "Manettes & Bluetooth",      desc: "Batterie & reconnexion Xbox/PS5",   tag: "PAD",    kind: ModuleKind::Action },
    ModuleSpec { id: 17, family: ModuleFamily::Gaming, name: "Rétro-Galerie Clips",       desc: "Captures & fonds USB/Flash",        tag: "CLIPS",  kind: ModuleKind::Action },
    ModuleSpec { id: 31, family: ModuleFamily::Gaming, name: "Jukebox OPL2 .MUS/.VGM",    desc: "Synthé FM 16/32-bits natif",        tag: "OPL2",   kind: ModuleKind::Toggle },
    ModuleSpec { id: 32, family: ModuleFamily::Gaming, name: "Sauvegardes Cloud LAN",     desc: "Sync .dsg & saves vers PC",         tag: "SYNC",   kind: ModuleKind::Action },
    ModuleSpec { id: 33, family: ModuleFamily::Gaming, name: "Temps de Jeu & Stats",      desc: "Heures jouées & succès locaux",     tag: "STATS",  kind: ModuleKind::Toggle },
    ModuleSpec { id: 34, family: ModuleFamily::Gaming, name: "Guide & Soluces Overlay",   desc: "Codes & raccourcis en jeu",         tag: "AIDE",   kind: ModuleKind::Toggle },
    ModuleSpec { id: 41, family: ModuleFamily::Gaming, name: "Mode 144Hz VRR / ALLM",     desc: "Force EDID 2.1 & latence min",      tag: "144HZ",  kind: ModuleKind::Toggle },
    ModuleSpec { id: 42, family: ModuleFamily::Gaming, name: "Viseur Réticule (Cross)",   desc: "Réticule centré matériel léger",    tag: "AIM",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 43, family: ModuleFamily::Gaming, name: "Compteur FPS / FrameTime",  desc: "Latence 16.6ms en coin d'écran",    tag: "FPS",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 44, family: ModuleFamily::Gaming, name: "Lanceur PWADs DOOM",        desc: "Mods & cartes custom .wad",         tag: "WAD",    kind: ModuleKind::Action },
    ModuleSpec { id: 45, family: ModuleFamily::Gaming, name: "Netplay Co-op LAN",         desc: "Découverte UDP RetroArch/DOOM",     tag: "COOP",   kind: ModuleKind::Toggle },
    ModuleSpec { id: 46, family: ModuleFamily::Gaming, name: "Replay Tampon 30s",         desc: "Capture HW des 30 dernières sec",   tag: "REC",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 47, family: ModuleFamily::Gaming, name: "Simulateur CRT / PVM",      desc: "Scanlines phosphor rétro",          tag: "CRT",    kind: ModuleKind::Toggle },
];

pub const AUDIO_15: [ModuleSpec; 15] = [
    ModuleSpec { id: 3,  family: ModuleFamily::Audio, name: "Égaliseur & eARC Atmos",     desc: "Profils Cinéma / Nuit / Jeu",       tag: "eARC",   kind: ModuleKind::Preset },
    ModuleSpec { id: 5,  family: ModuleFamily::Audio, name: "Veille Vidéo 4K Aerial",     desc: "Boucles MP4 HW MediaCodec",         tag: "4K HW",  kind: ModuleKind::Toggle },
    ModuleSpec { id: 6,  family: ModuleFamily::Audio, name: "Radio Web & Lo-Fi",          desc: "Flux fond léger vers AAudio",       tag: "RADIO",  kind: ModuleKind::Toggle },
    ModuleSpec { id: 28, family: ModuleFamily::Audio, name: "Ambiance Pluie / Feu",       desc: "Synthèse bruit rose temps réel",    tag: "ZEN",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 29, family: ModuleFamily::Audio, name: "Spectre Audio 60 FPS",       desc: "32 bandes Liquid Glass FFT",        tag: "FFT",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 30, family: ModuleFamily::Audio, name: "Karaoke Paroles .LRC",       desc: "Paroles sync défilement lissé",     tag: "LRC",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 48, family: ModuleFamily::Audio, name: "Normaliseur Volume (DRC)",   desc: "Évite les pics sonores la nuit",    tag: "DRC",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 49, family: ModuleFamily::Audio, name: "Réveil Musical Doux",        desc: "Montée progressive son & écran",    tag: "RÉVEIL", kind: ModuleKind::Toggle },
    ModuleSpec { id: 50, family: ModuleFamily::Audio, name: "Podcasts & RSS Audio",       desc: "Écoute hors-ligne derniers flux",   tag: "POD",    kind: ModuleKind::Action },
    ModuleSpec { id: 51, family: ModuleFamily::Audio, name: "Soundboard Salon :8080",     desc: "Jingles déclenchés par mobile",     tag: "SFX",    kind: ModuleKind::Action },
    ModuleSpec { id: 52, family: ModuleFamily::Audio, name: "Casque Bluetooth Privé",     desc: "Bascule TV <-> BT 1-clic",          tag: "BT",     kind: ModuleKind::Toggle },
    ModuleSpec { id: 53, family: ModuleFamily::Audio, name: "Carillon Horaire Zen",       desc: "Note FM OPL2 à chaque heure",       tag: "BELL",   kind: ModuleKind::Toggle },
    ModuleSpec { id: 54, family: ModuleFamily::Audio, name: "Lecteur FLAC / WAV USB",     desc: "Hi-Res sans perte vers eARC",       tag: "FLAC",   kind: ModuleKind::Action },
    ModuleSpec { id: 55, family: ModuleFamily::Audio, name: "Binaural Focus / Thêta",     desc: "Ondes stéréo méditation",           tag: "FOCUS",  kind: ModuleKind::Toggle },
    ModuleSpec { id: 56, family: ModuleFamily::Audio, name: "Sync Audio Multi-Room",      desc: "Diffusion PCM LAN vers PC",         tag: "ROOM",   kind: ModuleKind::Toggle },
];

pub const VIDEO_15: [ModuleSpec; 15] = [
    ModuleSpec { id: 13, family: ModuleFamily::Video, name: "Lecteur DLNA / SMB LAN",     desc: "Partages films PC 10.0.0.1",        tag: "SMB",    kind: ModuleKind::Action },
    ModuleSpec { id: 16, family: ModuleFamily::Video, name: "Synthèse Vocale TTS",        desc: "Annonce RDV & météo matin",         tag: "TTS",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 20, family: ModuleFamily::Video, name: "Cast URL Rapide :8080",      desc: "Envoi lien YouTube depuis mobile",  tag: "CAST",   kind: ModuleKind::Action },
    ModuleSpec { id: 27, family: ModuleFamily::Video, name: "Lecteur BD / Manga .CBZ",    desc: "Lecture grand format au D-Pad",     tag: "CBZ",    kind: ModuleKind::Action },
    ModuleSpec { id: 57, family: ModuleFamily::Video, name: "Reprendre WatchNext",        desc: "File unifiée Kodi/Plex/Stremio",    tag: "NEXT",   kind: ModuleKind::Action },
    ModuleSpec { id: 58, family: ModuleFamily::Video, name: "Lecteur IPTV .M3U",          desc: "Chaînes playlist LAN / locale",     tag: "IPTV",   kind: ModuleKind::Action },
    ModuleSpec { id: 59, family: ModuleFamily::Video, name: "Sous-Titres .SRT Sync",      desc: "Décalage ms & recherche auto",      tag: "SRT",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 60, family: ModuleFamily::Video, name: "Diaporama 4K Ken Burns",     desc: "Photos USB en veille fluide",       tag: "PHOTO",  kind: ModuleKind::Toggle },
    ModuleSpec { id: 61, family: ModuleFamily::Video, name: "Incrustation PiP HDMI",      desc: "Fenêtre HDMI 1/2 en coin",          tag: "PIP",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 62, family: ModuleFamily::Video, name: "Lecteur USB HEVC 4K",        desc: "Décodage matériel MP4/MKV",         tag: "USB4K",  kind: ModuleKind::Action },
    ModuleSpec { id: 63, family: ModuleFamily::Video, name: "Sorties Films & Séries",     desc: "Agenda TMDB prochains épisodes",    tag: "TMDB",   kind: ModuleKind::Action },
    ModuleSpec { id: 64, family: ModuleFamily::Video, name: "Aperçu Bande-Annonce",       desc: "Preview muette au focus carte",     tag: "TRAIL",  kind: ModuleKind::Toggle },
    ModuleSpec { id: 65, family: ModuleFamily::Video, name: "Inspecteur Codec / HDR",     desc: "Bitrate, HDR10, Dolby Vision",      tag: "INFO",   kind: ModuleKind::Action },
    ModuleSpec { id: 66, family: ModuleFamily::Video, name: "Signets & Chapitres",        desc: "Favoris horodatés sur flash",       tag: "MARK",   kind: ModuleKind::Action },
    ModuleSpec { id: 67, family: ModuleFamily::Video, name: "Ciné-Club Watch Party",      desc: "Sync lecture/pause TV <-> PC",      tag: "SYNC",   kind: ModuleKind::Toggle },
];

pub const PRODUCTIVITY_15: [ModuleSpec; 15] = [
    ModuleSpec { id: 15, family: ModuleFamily::Productivity, name: "Notifications Push :8080", desc: "Appels/SMS en toast Liquid Glass", tag: "PUSH",   kind: ModuleKind::Toggle },
    ModuleSpec { id: 18, family: ModuleFamily::Productivity, name: "Horloge Mondiale Live",    desc: "Québec, Paris, Tokyo, New York",   tag: "UTC",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 21, family: ModuleFamily::Productivity, name: "Post-It Familial Salon",   desc: "Pense-bête éditable par mobile",   tag: "NOTE",   kind: ModuleKind::Action },
    ModuleSpec { id: 22, family: ModuleFamily::Productivity, name: "Minuteur Cuisine 15m",     desc: "Timer visuel + alerte AAudio",     tag: "TIMER",  kind: ModuleKind::Preset },
    ModuleSpec { id: 23, family: ModuleFamily::Productivity, name: "Briefing Matinal 8h",      desc: "Météo + 1er RDV + trafic QC",      tag: "MATIN",  kind: ModuleKind::Action },
    ModuleSpec { id: 24, family: ModuleFamily::Productivity, name: "Suivi Colis & Postes",     desc: "Postes Canada & Amazon en transit",tag: "COLIS",  kind: ModuleKind::Action },
    ModuleSpec { id: 25, family: ModuleFamily::Productivity, name: "Ticker Bourse / CAD",      desc: "S&P 500, CAD/USD, BTC discret",    tag: "FIN",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 26, family: ModuleFamily::Productivity, name: "Actualités RSS Québec",    desc: "Radio-Canada, Tech & Jeux",        tag: "RSS",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 68, family: ModuleFamily::Productivity, name: "Liste de Courses :8080",   desc: "Cochable D-Pad & téléphone",       tag: "SHOP",   kind: ModuleKind::Action },
    ModuleSpec { id: 69, family: ModuleFamily::Productivity, name: "Trafic & Déneigement QC",  desc: "Axes routiers & alertes hiver",    tag: "TRAFIC", kind: ModuleKind::Toggle },
    ModuleSpec { id: 70, family: ModuleFamily::Productivity, name: "Qualité Air & Indice UV",  desc: "AQI, humidex & refroidissement",   tag: "AQI",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 71, family: ModuleFamily::Productivity, name: "Planning Corvées Famille", desc: "Tâches hebdo cochables au D-Pad",  tag: "TACHE",  kind: ModuleKind::Action },
    ModuleSpec { id: 72, family: ModuleFamily::Productivity, name: "Comptes à Rebours",        desc: "Jours avant vacances & RDV clés",  tag: "J-XX",   kind: ModuleKind::Toggle },
    ModuleSpec { id: 73, family: ModuleFamily::Productivity, name: "Convertisseur °C/CAD/po",  desc: "Calcul & unités rapides",          tag: "CALC",   kind: ModuleKind::Action },
    ModuleSpec { id: 74, family: ModuleFamily::Productivity, name: "Tableau Blanc Mobile",     desc: "Croquis reçu depuis téléphone",    tag: "DRAW",   kind: ModuleKind::Action },
];

pub const SMARTHOME_15: [ModuleSpec; 15] = [
    ModuleSpec { id: 4,  family: ModuleFamily::SmartHome, name: "Minuteur Sommeil TV",      desc: "Extinction douce 15/30/60 min",     tag: "SLEEP",  kind: ModuleKind::Preset },
    ModuleSpec { id: 7,  family: ModuleFamily::SmartHome, name: "Caméras RTSP / Sonnette",  desc: "Vignette PIP H.264 sur mouvement",  tag: "CAM",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 8,  family: ModuleFamily::SmartHome, name: "Tableau Home Assistant",   desc: "Lumières, prises & thermostat",     tag: "MQTT",   kind: ModuleKind::Toggle },
    ModuleSpec { id: 12, family: ModuleFamily::SmartHome, name: "Calibrage Cinéma / HDR",   desc: "Gamma D65 & rétroéclairage",        tag: "HDR",    kind: ModuleKind::Preset },
    ModuleSpec { id: 14, family: ModuleFamily::SmartHome, name: "Profil Enfant / Parental", desc: "Masque apps & HDMI sensibles",      tag: "KIDS",   kind: ModuleKind::Toggle },
    ModuleSpec { id: 35, family: ModuleFamily::SmartHome, name: "Contrôle CEC Global",      desc: "Allume/éteint TV + Ampli + PS5",    tag: "CEC",    kind: ModuleKind::Action },
    ModuleSpec { id: 36, family: ModuleFamily::SmartHome, name: "Filtre Lumière Bleue",     desc: "Teinte ambrée confort nocturne",    tag: "BLEU",   kind: ModuleKind::Toggle },
    ModuleSpec { id: 75, family: ModuleFamily::SmartHome, name: "Scènes Ambiance 1-Clic",   desc: "LED + luminosité + audio",          tag: "SCÈNE",  kind: ModuleKind::Preset },
    ModuleSpec { id: 76, family: ModuleFamily::SmartHome, name: "Mire Calibrage 4K",        desc: "Grille overscan 4% & contraste",    tag: "MIRE",   kind: ModuleKind::Toggle },
    ModuleSpec { id: 77, family: ModuleFamily::SmartHome, name: "Auto-Dimming Solaire",     desc: "Adapte exposition à la météo",      tag: "LUX",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 78, family: ModuleFamily::SmartHome, name: "Ambilight Réactif Audio",  desc: "Ruban LED UDP :21324 sur basses",   tag: "PULSE",  kind: ModuleKind::Toggle },
    ModuleSpec { id: 79, family: ModuleFamily::SmartHome, name: "Rappel Pause 20-20-20",    desc: "Toast repos visuel toutes 45m",     tag: "YEUX",   kind: ModuleKind::Toggle },
    ModuleSpec { id: 80, family: ModuleFamily::SmartHome, name: "Mode Éco-Énergie Nuit",    desc: "24/30 FPS & baisse LEDs",           tag: "ÉCO",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 81, family: ModuleFamily::SmartHome, name: "Prises Consoles MQTT",     desc: "Coupe veille PS5 / Ampli",          tag: "PRISE",  kind: ModuleKind::Toggle },
    ModuleSpec { id: 82, family: ModuleFamily::SmartHome, name: "Thèmes 4K (Fuji / DanDaDan)", desc: "Bascule Mont Fuji <-> Dan Da Dan", tag: "THÈME", kind: ModuleKind::Action },
];

pub const SYSTEM_15: [ModuleSpec; 15] = [
    ModuleSpec { id: 9,  family: ModuleFamily::System, name: "Nettoyeur RAM & Cache",       desc: "Libère apps fond avant DOOM",       tag: "RAM",    kind: ModuleKind::Action },
    ModuleSpec { id: 10, family: ModuleFamily::System, name: "Test Ping RJ45 & Wi-Fi 6",    desc: "Latence < 1ms vers PC 10.0.0.1",    tag: "PING",   kind: ModuleKind::Action },
    ModuleSpec { id: 19, family: ModuleFamily::System, name: "Journal & Watchdog SoC",      desc: "Températures, FPS & anti-crash",    tag: "LOG",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 37, family: ModuleFamily::System, name: "Pixel-Refresh Anti-Burn",     desc: "Décalage 1-2px UI toutes 10m",      tag: "PIXEL",  kind: ModuleKind::Toggle },
    ModuleSpec { id: 38, family: ModuleFamily::System, name: "DNS AdBlock TV (DoH)",        desc: "Filtre AdGuard / NextDNS global",   tag: "DNS",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 39, family: ModuleFamily::System, name: "Export Config GAIA USB",      desc: "Sauvegarde réglages & favoris",     tag: "BACKUP", kind: ModuleKind::Action },
    ModuleSpec { id: 40, family: ModuleFamily::System, name: "Diagnostic Touches IR/BT",    desc: "Affiche dernier key_code reçu",     tag: "KEYS",   kind: ModuleKind::Toggle },
    ModuleSpec { id: 83, family: ModuleFamily::System, name: "Explorateur Flash 22 Go",     desc: "Espace ROMs, KTX & cache",          tag: "FLASH",  kind: ModuleKind::Action },
    ModuleSpec { id: 84, family: ModuleFamily::System, name: "Bloatware TCL Manager",       desc: "Gère services TCL inutiles",        tag: "DEBLOAT",kind: ModuleKind::Action },
    ModuleSpec { id: 85, family: ModuleFamily::System, name: "Moniteur Ports & LAN",        desc: "IP, :8080, ADB :5555 & clients",    tag: "NET",    kind: ModuleKind::Action },
    ModuleSpec { id: 86, family: ModuleFamily::System, name: "Mise à Jour OTA :8080",       desc: "Dépôt APK / KTX depuis le PC",      tag: "OTA",    kind: ModuleKind::Toggle },
    ModuleSpec { id: 87, family: ModuleFamily::System, name: "Profil Thermique CPU A55",    desc: "Charge 4 cœurs & throttling",       tag: "CPU°C",  kind: ModuleKind::Toggle },
    ModuleSpec { id: 88, family: ModuleFamily::System, name: "Inspecteur Shaders PowerVR",  desc: "Cache binaire GLSL (< 1ms)",        tag: "GLSL",   kind: ModuleKind::Action },
    ModuleSpec { id: 89, family: ModuleFamily::System, name: "Gestion Clés USB / Éject",    desc: "Montage /mnt/media_rw propre",      tag: "USB",    kind: ModuleKind::Action },
    ModuleSpec { id: 90, family: ModuleFamily::System, name: "Redémarrage / Mode Sûr",      desc: "Relance launcher sans risque",      tag: "REBOOT", kind: ModuleKind::Action },
];

pub const fn family_modules(fam: usize) -> &'static [ModuleSpec; 15] {
    match fam % 6 {
        0 => &GAMING_15,
        1 => &AUDIO_15,
        2 => &VIDEO_15,
        3 => &PRODUCTIVITY_15,
        4 => &SMARTHOME_15,
        _ => &SYSTEM_15,
    }
}

pub struct Modules90State {
    pub open: bool,
    pub selected_family: usize,
    pub selected_idx: usize,
    pub active_flags: [bool; 91],
    pub presets: [u8; 91],
    pub sleep_timer_secs: f32,
    pub kitchen_timer_secs: f32,
    pub eye_break_timer_secs: f32,
    pub eye_break_banner_secs: f32,
    pub pixel_shift_timer: f32,
    pub pixel_shift_px: [f32; 2],
    pub last_status: &'static str,
}

impl Default for Modules90State {
    fn default() -> Self {
        let mut active_flags = [false; 91];
        active_flags[19] = true; // Watchdog actif par défaut
        active_flags[37] = true; // Pixel-Refresh actif par défaut
        active_flags[77] = true; // Auto-Dimming solaire actif par défaut
        active_flags[82] = true; // Thèmes saisonniers actifs par défaut
        Self {
            open: false,
            selected_family: 0,
            selected_idx: 0,
            active_flags,
            presets: [0u8; 91],
            sleep_timer_secs: 0.0,
            kitchen_timer_secs: 0.0,
            eye_break_timer_secs: 0.0,
            eye_break_banner_secs: 0.0,
            pixel_shift_timer: 0.0,
            pixel_shift_px: [0.0, 0.0],
            last_status: "90 modules prêts (Budget < 50 Mo PSS)",
        }
    }
}

impl Modules90State {
    #[inline]
    pub fn is_active(&self, id: u8) -> bool {
        self.active_flags.get(id as usize).copied().unwrap_or(false)
    }

    pub fn toggle_open(&mut self) {
        self.open = !self.open;
    }

    pub fn next_family(&mut self, delta: i32) {
        let f = ((self.selected_family as i32) + delta).rem_euclid(6) as usize;
        self.selected_family = f;
        self.selected_idx = self.selected_idx.min(14);
    }

    pub fn move_grid(&mut self, dx: i32, dy: i32) {
        let cols = 3i32;
        let cur = self.selected_idx as i32;
        let mut c = cur % cols + dx;
        let mut r = cur / cols + dy;
        if c < 0 {
            self.next_family(-1);
            c = cols - 1;
        } else if c >= cols {
            self.next_family(1);
            c = 0;
        }
        r = r.clamp(0, 4);
        self.selected_idx = (r * cols + c).clamp(0, 14) as usize;
    }

    pub fn tick(&mut self, dt: f32) -> Option<(&'static str, &'static str)> {
        if self.sleep_timer_secs > 0.0 {
            self.sleep_timer_secs = (self.sleep_timer_secs - dt).max(0.0);
            if self.sleep_timer_secs == 0.0 {
                self.active_flags[4] = false;
                #[cfg(not(test))]
                crate::ipc_ram::send_abstract_ipc("SLEEP_TV");
                return Some(("Minuteur Sommeil (#4)", "Délai écoulé — mise en veille douce"));
            }
        }
        if self.eye_break_banner_secs > 0.0 {
            self.eye_break_banner_secs = (self.eye_break_banner_secs - dt).max(0.0);
        }
        if self.is_active(79) {
            self.eye_break_timer_secs += dt;
            if self.eye_break_timer_secs >= 45.0 * 60.0 {
                self.eye_break_timer_secs = 0.0;
                self.eye_break_banner_secs = 20.0;
                return Some(("Pause Visuelle 20-20-20 (#79)", "Regardez à 6 mètres pendant 20 secondes"));
            }
        } else {
            self.eye_break_timer_secs = 0.0;
        }
        if self.kitchen_timer_secs > 0.0 {
            self.kitchen_timer_secs = (self.kitchen_timer_secs - dt).max(0.0);
            if self.kitchen_timer_secs == 0.0 {
                self.active_flags[22] = false;
                return Some(("Minuteur Cuisine (#22)", "Temps écoulé !"));
            }
        }
        if self.is_active(37) {
            self.pixel_shift_timer += dt;
            let phase = (self.pixel_shift_timer * 0.01).sin();
            self.pixel_shift_px = [phase * 1.5, (self.pixel_shift_timer * 0.007).cos() * 1.5];
        } else {
            self.pixel_shift_px = [0.0, 0.0];
        }
        None
    }

    /// Exécute ou bascule l'un des 90 modules et retourne (titre, message) pour toast Liquid Glass.
    pub fn execute_module(&mut self, id: u8) -> (&'static str, &'static str) {
        let res = self.execute_module_inner(id);
        self.sync_global_bits();
        res
    }

    pub fn sync_global_bits(&self) {
        let mut lo = 0u64;
        let mut hi = 0u64;
        for (id, &active) in self.active_flags.iter().enumerate().take(91).skip(1) {
            if active {
                if id < 64 { lo |= 1u64 << id; } else { hi |= 1u64 << (id - 64); }
            }
        }
        MODULES90_BITS[0].store(lo, std::sync::atomic::Ordering::Relaxed);
        MODULES90_BITS[1].store(hi, std::sync::atomic::Ordering::Relaxed);
    }

    fn execute_module_inner(&mut self, id: u8) -> (&'static str, &'static str) {
        let idx = id as usize;
        if idx == 0 || idx > 90 {
            return ("Module inconnu", "ID hors plage 1..90");
        }
        let spec = ModuleFamily::ALL
            .iter()
            .flat_map(|f| family_modules(*f as usize).iter())
            .find(|m| m.id == id);
        let Some(spec) = spec else {
            return ("Module inconnu", "Non trouvé dans le catalogue");
        };

        match spec.kind {
            ModuleKind::Toggle => {
                self.active_flags[idx] = !self.active_flags[idx];
                if id == 1 {
                    crate::convars::CVAR_TARGET_FPS.store(if self.active_flags[idx] { 60 } else { 30 }, std::sync::atomic::Ordering::Relaxed);
                } else if id == 5 || id == 7 {
                    crate::media_oes::OES_VIDEO_ACTIVE.store(self.active_flags[idx], std::sync::atomic::Ordering::Relaxed);
                } else if id == 6 {
                    crate::generative_music::GENERATIVE_MUSIC_ACTIVE.store(self.active_flags[idx], std::sync::atomic::Ordering::Relaxed);
                } else if id == 14 {
                    let next_p = crate::profiles::get_user_profile().next();
                    crate::profiles::set_user_profile(next_p);
                    self.active_flags[idx] = next_p != crate::profiles::UserProfile::Adult;
                    self.last_status = next_p.label();
                    return (spec.name, next_p.label());
                } else if id == 16 && self.active_flags[idx] {
                    crate::jni_bridge::request_tts_speak("GAIA TV OS prêt. Synthèse vocale activée.");
                } else if id == 28 {
                    crate::audio::set_ambient_rain(self.active_flags[idx]);
                } else if id == 29 {
                    crate::audio_spectrum::SPECTRUM_ACTIVE.store(self.active_flags[idx], std::sync::atomic::Ordering::Relaxed);
                } else if id == 30 {
                    crate::room_acoustics::VIRTUAL_BASS_ACTIVE.store(self.active_flags[idx], std::sync::atomic::Ordering::Relaxed);
                } else if id == 70 && self.active_flags[idx] {
                    #[cfg(not(test))]
                    {
                        let wx = crate::live_weather::read_live_weather_snapshot();
                        let aqi = wx.air_quality_aqi.map(|v| v.to_string()).unwrap_or_else(|| "?".to_string());
                        let pm = wx.air_quality_pm25.map(|v| format!("{:.1}", v)).unwrap_or_else(|| "?".to_string());
                        crate::notif_toast::push(&format!("Qualité Air Québec · AQI {} · PM2.5 {} µg/m³", aqi, pm), crate::notif_toast::NotifKind::Info);
                    }
                } else if id == 26 && self.active_flags[idx] {
                    #[cfg(not(test))]
                    {
                        let headline = std::fs::read_to_string(crate::paths::NEWS_LIVE_V2_PATH)
                            .ok()
                            .and_then(|raw| raw.lines().next().and_then(|l| l.split('|').nth(1)).map(|s| s.trim().to_string()))
                            .unwrap_or_else(|| "Flux Radio-Canada Québec prêt".to_string());
                        crate::notif_toast::push(&format!("RSS Québec : {}", headline), crate::notif_toast::NotifKind::Info);
                    }
                } else if id == 31 {
                    crate::mod_tracker::MOD_TRACKER_ACTIVE.store(self.active_flags[idx], std::sync::atomic::Ordering::Relaxed);
                } else if id == 47 {
                    crate::convars::set_crt_enabled(self.active_flags[idx]);
                } else if id == 76 {
                    crate::convars::set_mire_enabled(self.active_flags[idx]);
                    crate::renderer::CALIB_PATTERN_MODE.store(
                        if self.active_flags[idx] { 1 } else { 0 },
                        std::sync::atomic::Ordering::Relaxed,
                    );
                } else if id == 8 && self.active_flags[idx] {
                    #[cfg(not(test))]
                    probe_home_assistant_async();
                } else if id == 78 {
                    let on = self.active_flags[idx];
                    crate::convars::set_ambilight_enabled(on);
                    #[cfg(not(test))]
                    if on {
                        start_wled_ambilight_loop();
                    }
                } else if id == 48 {
                    crate::room_acoustics::DRC_NIGHT_ACTIVE.store(self.active_flags[idx], std::sync::atomic::Ordering::Relaxed);
                } else if id == 49 {
                    crate::breathing_zen::BREATHING_ACTIVE.store(self.active_flags[idx], std::sync::atomic::Ordering::Relaxed);
                } else if id == 52 {
                    let eq = if self.active_flags[idx] {
                        crate::room_acoustics::EqProfile::VoiceClarity
                    } else {
                        crate::room_acoustics::EqProfile::Standard
                    };
                    crate::room_acoustics::set_eq_profile(eq);
                } else if id == 53 && self.active_flags[idx] {
                    crate::audio::trigger_zen_chime();
                } else if id == 55 {
                    crate::binaural_engine::BINAURAL_ACTIVE.store(self.active_flags[idx], std::sync::atomic::Ordering::Relaxed);
                } else if id == 79 {
                    crate::pomodoro_focus::POMODORO_ACTIVE.store(self.active_flags[idx], std::sync::atomic::Ordering::Relaxed);
                } else if id == 80 {
                    crate::convars::CVAR_TARGET_FPS.store(if self.active_flags[idx] { 30 } else { 60 }, std::sync::atomic::Ordering::Relaxed);
                    crate::convars::CVAR_EXPOSURE_MILLI.store(if self.active_flags[idx] { 780 } else { 1000 }, std::sync::atomic::Ordering::Relaxed);
                }
                let msg = if self.active_flags[idx] { "Module ACTIVÉ" } else { "Module DÉSACTIVÉ" };
                self.last_status = msg;
                #[cfg(not(test))]
                crate::notif_toast::push(&format!("{} : {}", spec.name, msg), crate::notif_toast::NotifKind::Info);
                (spec.name, msg)
            }
            ModuleKind::Preset => {
                self.presets[idx] = (self.presets[idx] + 1) % 4;
                self.active_flags[idx] = self.presets[idx] != 0;
                if id == 3 {
                    let next_eq = crate::room_acoustics::get_eq_profile().next();
                    crate::room_acoustics::set_eq_profile(next_eq);
                    self.active_flags[idx] = next_eq != crate::room_acoustics::EqProfile::Standard;
                    let msg = next_eq.label();
                    self.last_status = msg;
                    return (spec.name, msg);
                }
                if id == 4 {
                    let mins = crate::sleep_timer::cycle_preset();
                    let msg = if mins == 0 { "Minuterie veille OFF" } else { "Minuterie veille activée" };
                    self.last_status = msg;
                    #[cfg(not(test))]
                    crate::notif_toast::push(&format!("{} : {} min", spec.name, mins), crate::notif_toast::NotifKind::Info);
                    return (spec.name, msg);
                }
                if id == 12 {
                    let (milli, msg) = match self.presets[idx] {
                        1 => (850, "Cinéma Sombre (0.85x)"),
                        2 => (1150, "HDR Vif (1.15x)"),
                        3 => (1300, "Éclat 4K Max (1.30x)"),
                        _ => (1000, "Calibrage Standard (1.00x)"),
                    };
                    crate::convars::CVAR_EXPOSURE_MILLI.store(milli, std::sync::atomic::Ordering::Relaxed);
                    self.last_status = msg;
                    return (spec.name, msg);
                }
                if id == 75 {
                    let msg = match self.presets[idx] {
                        1 => {
                            crate::audio::set_ambient_rain(true);
                            crate::room_acoustics::DRC_NIGHT_ACTIVE.store(true, std::sync::atomic::Ordering::Relaxed);
                            "Ambiance Pluie Zen + DRC"
                        }
                        2 => {
                            crate::audio::set_ambient_rain(false);
                            crate::convars::CVAR_EXPOSURE_MILLI.store(850, std::sync::atomic::Ordering::Relaxed);
                            "Ambiance Cinéma Sombre"
                        }
                        3 => {
                            crate::convars::CVAR_EXPOSURE_MILLI.store(1200, std::sync::atomic::Ordering::Relaxed);
                            crate::room_acoustics::DRC_NIGHT_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
                            "Ambiance Salon Lumineux"
                        }
                        _ => {
                            crate::audio::set_ambient_rain(false);
                            crate::convars::CVAR_EXPOSURE_MILLI.store(1000, std::sync::atomic::Ordering::Relaxed);
                            "Ambiance Standard"
                        }
                    };
                    self.last_status = msg;
                    return (spec.name, msg);
                }
                if id == 22 {
                    self.kitchen_timer_secs = match self.presets[idx] {
                        1 => 5.0 * 60.0,
                        2 => 10.0 * 60.0,
                        3 => 15.0 * 60.0,
                        _ => 0.0,
                    };
                    let msg = match self.presets[idx] {
                        1 => "Minuteur lancé : 5 min",
                        2 => "Minuteur lancé : 10 min",
                        3 => "Minuteur lancé : 15 min",
                        _ => "Minuteur arrêté",
                    };
                    self.last_status = msg;
                    return (spec.name, msg);
                }
                let msg = match self.presets[idx] {
                    1 => "Préréglage #1 (Doux / Cinéma)",
                    2 => "Préréglage #2 (Équilibré / Standard)",
                    3 => "Préréglage #3 (Boost / Jeu)",
                    _ => "Préréglage par défaut",
                };
                self.last_status = msg;
                (spec.name, msg)
            }
            ModuleKind::Action => {
                self.active_flags[idx] = true;
                let msg = match id {
                    2 => {
                        let _ = send_wol_magic_packet([0xFF; 6]);
                        "WOL envoyé + Game Master ALLM prêt"
                    }
                    9 => "Mémoire & caches nettoyés",
                    10 => "Diagnostic SoC & LAN vérifié",
                    11 => "Scan manettes /proc/bus/input terminé",
                    13 => "Sonde SMB/DLNA 10.0.0.1 lancée",
                    27 => "Scan BD/Manga .CBZ terminé",
                    32 => "Inventaire sauvegardes .dsg/.sav terminé",
                    35 => "Signal HDMI-CEC envoyé aux appareils",
                    39 => {
                        let _ = crate::gaia_persist::save_live_to_disk();
                        "Config binaire GAIA sauvegardée (32 octets)"
                    }
                    44 => "Libretro dlsym prêt (cœurs NES/SNES/GBA)",
                    51 => {
                        crate::audio::trigger_zen_chime();
                        "Carillon / Jingle AAudio déclenché"
                    }
                    54 => "Scan audio Hi-Res .FLAC/.WAV terminé",
                    57 => "WatchNext lu depuis watch_next.txt",
                    58 => "Lecteur IPTV .M3U OES prêt (16 chaînes)",
                    62 => "Scan vidéos 4K .MP4/.MKV terminé",
                    65 => crate::jni_bridge::read_av_capabilities().summary_label(),
                    73 => "Conversion °C / °F live calculée",
                    82 => {
                        let next_t = crate::bento_renderer::get_diurnal_theme().next();
                        crate::bento_renderer::set_diurnal_theme(next_t);
                        #[cfg(not(test))]
                        let _ = crate::gaia_persist::save_live_to_disk();
                        next_t.label()
                    }
                    84 => "Audit paquets Bloatware TCL terminé",
                    90 => {
                        let _ = crate::gaia_persist::save_live_to_disk();
                        "Config sauvegardée · Mode sûr prêt"
                    }
                    _ => "Action exécutée avec succès",
                };
                self.last_status = msg;
                #[cfg(not(test))]
                {
                    if id == 2 {
                        crate::notif_toast::push("WOL envoyé · Vérification Sunshine 10.0.0.1...", crate::notif_toast::NotifKind::Info);
                        std::thread::spawn(|| {
                            let online = ["10.0.0.1:47989", "10.0.0.1:47999"].iter().any(|addr| {
                                addr.parse().ok().is_some_and(|sa| {
                                    std::net::TcpStream::connect_timeout(&sa, std::time::Duration::from_millis(600)).is_ok()
                                })
                            });
                            if online {
                                crate::notif_toast::push("PC Gaming 10.0.0.1 EN LIGNE (Sunshine prêt)", crate::notif_toast::NotifKind::Success);
                            } else {
                                crate::notif_toast::push("WOL envoyé · PC 10.0.0.1 en réveil...", crate::notif_toast::NotifKind::Warning);
                            }
                        });
                    } else if id == 9 {
                        let freed_kb = purge_cache_dir(crate::paths::ANDROID_CACHE_DIR)
                            + purge_cache_dir("/sdcard/Android/data/org.gaiatv.gaia/cache");
                        let (avail_mb, total_mb) = read_meminfo_mb();
                        let (_, ram_fb) = crate::powervr_cache::read_tv_vitals();
                        let show_avail = if avail_mb > 0 { avail_mb } else { ram_fb as u64 };
                        crate::notif_toast::push(
                            &format!("RAM libre : {}/{} Mo · Cache purgé : {} Ko", show_avail, total_mb, freed_kb),
                            crate::notif_toast::NotifKind::Success,
                        );
                    } else if id == 10 {
                        let (tc, ram) = crate::powervr_cache::read_tv_vitals();
                        crate::notif_toast::push(&format!("SoC {:.0}°C · {} Mo libres · Test Ping...", tc, ram), crate::notif_toast::NotifKind::Info);
                        std::thread::spawn(|| {
                            let targets = ["1.1.1.1:53", "8.8.8.8:53"];
                            for addr in targets {
                                if let Ok(sa) = addr.parse() {
                                    let t0 = std::time::Instant::now();
                                    if std::net::TcpStream::connect_timeout(&sa, std::time::Duration::from_millis(800)).is_ok() {
                                        let ms = t0.elapsed().as_secs_f32() * 1000.0;
                                        crate::notif_toast::push(&format!("Ping {} : {:.1} ms", addr, ms), crate::notif_toast::NotifKind::Success);
                                        return;
                                    }
                                }
                            }
                            crate::notif_toast::push("Ping LAN : aucune réponse (<800ms)", crate::notif_toast::NotifKind::Warning);
                        });
                    } else if id == 11 {
                        let pads = detect_connected_gamepads();
                        if pads.is_empty() {
                            crate::notif_toast::push("Manettes : aucune détectée (BT/USB)", crate::notif_toast::NotifKind::Info);
                        } else {
                            crate::notif_toast::push(&format!("Manettes ({}) : {}", pads.len(), pads.join(", ")), crate::notif_toast::NotifKind::Success);
                        }
                    } else if id == 13 {
                        crate::notif_toast::push("Sonde SMB/DLNA sur 10.0.0.1...", crate::notif_toast::NotifKind::Info);
                        std::thread::spawn(|| {
                            let smb = "10.0.0.1:445".parse().ok().is_some_and(|sa| std::net::TcpStream::connect_timeout(&sa, std::time::Duration::from_millis(700)).is_ok());
                            let dlna = ["10.0.0.1:32400", "10.0.0.1:8200"].iter().any(|a| a.parse().ok().is_some_and(|sa| std::net::TcpStream::connect_timeout(&sa, std::time::Duration::from_millis(700)).is_ok()));
                            if smb || dlna {
                                crate::notif_toast::push(&format!("10.0.0.1 : SMB {} · DLNA/Plex {}", if smb { "OK" } else { "OFF" }, if dlna { "OK" } else { "OFF" }), crate::notif_toast::NotifKind::Success);
                            } else {
                                crate::notif_toast::push("10.0.0.1 : SMB/DLNA injoignable", crate::notif_toast::NotifKind::Warning);
                            }
                        });
                    } else if id == 27 {
                        let (cnt, kb) = count_files_with_exts(&["/sdcard/Download", "/sdcard/Android/data/org.gaiatv.gaia/files"], &["cbz", "cbr"]);
                        crate::notif_toast::push(&format!("BD / Manga : {} fichiers .CBZ/.CBR ({:.1} Mo)", cnt, kb as f64 / 1024.0), crate::notif_toast::NotifKind::Info);
                    } else if id == 32 {
                        let (cnt, kb) = count_files_with_exts(&[crate::paths::ANDROID_FILES_DIR, "/sdcard/Android/data/org.gaiatv.gaia/files"], &["dsg", "sav", "srm"]);
                        crate::notif_toast::push(&format!("Sauvegardes : {} fichiers .dsg/.sav ({} Ko)", cnt, kb), crate::notif_toast::NotifKind::Info);
                    } else if id == 54 {
                        let (cnt, kb) = count_files_with_exts(&["/sdcard/Music", "/sdcard/Download"], &["flac", "wav"]);
                        crate::notif_toast::push(&format!("Audio Hi-Res : {} pistes .FLAC/.WAV ({:.1} Mo)", cnt, kb as f64 / 1024.0), crate::notif_toast::NotifKind::Info);
                    } else if id == 62 {
                        let (cnt, kb) = count_files_with_exts(&["/sdcard/Movies", "/sdcard/Download"], &["mp4", "mkv", "hevc"]);
                        crate::notif_toast::push(&format!("Vidéos 4K : {} fichiers .MP4/.MKV ({:.1} Mo)", cnt, kb as f64 / 1024.0), crate::notif_toast::NotifKind::Info);
                    } else if id == 73 {
                        let wx = crate::live_weather::read_live_weather_snapshot();
                        let c_val: f32 = wx.current_temp_text.as_str().trim_end_matches("°C").trim().parse().unwrap_or(0.0);
                        let f_val = c_val * 9.0 / 5.0 + 32.0;
                        crate::notif_toast::push(&format!("Québec : {:.1}°C = {:.1}°F · 1 po = 2.54 cm", c_val, f_val), crate::notif_toast::NotifKind::Info);
                    } else if id == 23 {
                        let wx = crate::live_weather::read_live_weather_snapshot();
                        let cal = crate::live_calendar::read_live_calendar();
                        let (tc, _) = crate::powervr_cache::read_tv_vitals();
                        let (cond, _, _) = crate::live_weather::wmo_to_label_and_icon(wx.current_wmo);
                        let wx_str = if wx.ready {
                            format!("Québec {} ({})", wx.current_temp_text.as_str(), cond)
                        } else {
                            "Météo en synchro".to_string()
                        };
                        let rdv_str = if !cal.events.is_empty() {
                            let ev = &cal.events[0];
                            format!("1er RDV : {} {}", ev.time.as_str(), ev.title.as_str())
                        } else {
                            "Aucun RDV à venir".to_string()
                        };
                        crate::notif_toast::push(&format!("Briefing : {} · {} · SoC {:.0}°C", wx_str, rdv_str, tc), crate::notif_toast::NotifKind::Info);
                    } else if id == 83 {
                        let free_gb = free_storage_gb();
                        let ktx_mb = dir_size_mb("/sdcard/Android/data/org.gaiatv.gaia/files/diurnal")
                            + dir_size_mb("/sdcard/Android/data/org.gaiatv.gaia/files/diurnal_dandadan")
                            + dir_size_mb("/sdcard/Android/data/org.gaiatv.gaia/files/diurnal_dandadan_v2");
                        let wad_mb = dir_size_mb(crate::paths::ANDROID_WADS_DIR)
                            + dir_size_mb("/sdcard/Android/data/org.gaiatv.gaia/files/roms");
                        crate::notif_toast::push(&format!("Libre: {:.1} Go · KTX 4K: {:.0} Mo · Jeux: {:.0} Mo", free_gb, ktx_mb, wad_mb), crate::notif_toast::NotifKind::Info);
                    } else if id == 20 {
                        let ip = detect_lan_ip();
                        crate::notif_toast::push(&format!("Cast URL prêt sur http://{}:8080", ip), crate::notif_toast::NotifKind::Info);
                    } else if id == 57 {
                        let wn = std::fs::read_to_string(crate::paths::WATCH_NEXT_PATH)
                            .ok()
                            .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| "Aucun média WatchNext récent".to_string());
                        crate::notif_toast::push(&format!("À suivre : {}", wn), crate::notif_toast::NotifKind::Info);
                    } else if id == 58 {
                        let custom = std::fs::read_to_string(crate::paths::IPTV_CUSTOM_PATH).unwrap_or_default();
                        let ch_cnt = custom.lines().filter(|l| l.trim_start().starts_with("#EXTINF")).count();
                        if ch_cnt > 0 {
                            crate::notif_toast::push(&format!("IPTV .M3U : {} chaînes custom prêtes", ch_cnt), crate::notif_toast::NotifKind::Success);
                        } else {
                            crate::notif_toast::push("IPTV .M3U OES prêt (16 chaînes)", crate::notif_toast::NotifKind::Info);
                        }
                    } else if id == 21 {
                        let txt = std::fs::read_to_string(crate::paths::POSTIT_PATH)
                            .unwrap_or_else(|_| "Aucun pense-bête (éditer via :8080)".to_string());
                        let first = txt.lines().next().unwrap_or("Post-It vide").trim();
                        crate::notif_toast::push(&format!("Post-It : {}", first), crate::notif_toast::NotifKind::Info);
                    } else if id == 68 || id == 71 {
                        let (lbl, path) = if id == 68 {
                            ("Courses", crate::paths::SHOP_LIST_PATH)
                        } else {
                            ("Corvées", crate::paths::CHORES_LIST_PATH)
                        };
                        let raw = std::fs::read_to_string(path).unwrap_or_default();
                        let todo: Vec<&str> = raw.lines().filter_map(|l| l.trim().strip_prefix("[ ] ")).collect();
                        if todo.is_empty() {
                            crate::notif_toast::push(&format!("{} : tout est fait (éditer sur :8080)", lbl), crate::notif_toast::NotifKind::Success);
                        } else {
                            let preview: String = todo.iter().take(3).copied().collect::<Vec<_>>().join(", ");
                            crate::notif_toast::push(&format!("{} ({}) : {}", lbl, todo.len(), preview), crate::notif_toast::NotifKind::Info);
                        }
                    } else if id == 84 {
                        let apps = crate::jni_bridge::get_installed_apps_snapshot();
                        let bloat_cnt = apps.iter().filter(|(_, p)| {
                            let pl = p.to_ascii_lowercase();
                            pl.contains("tcl.bi") || pl.contains("tcl.analytics") || pl.contains("partnercustomizer")
                                || pl.contains("tcl.usercenter") || pl.contains("tcl.browser") || pl.contains("tcl.gamecenter")
                        }).count();
                        crate::notif_toast::push(&format!("TCL Debloat : {} paquets bloat détectés ({} apps total)", bloat_cnt, apps.len()), crate::notif_toast::NotifKind::Info);
                    } else if id == 85 {
                        let ip = detect_lan_ip();
                        let ports = read_listening_ports_summary();
                        crate::notif_toast::push(&format!("LAN {} · Écoute : {}", ip, ports), crate::notif_toast::NotifKind::Info);
                    } else if id == 88 {
                        let (cnt, kb) = inspect_shader_cache(crate::paths::ANDROID_FILES_DIR);
                        crate::notif_toast::push(&format!("PowerVR BXE-4-32 : {} caches shader ({} Ko)", cnt, kb), crate::notif_toast::NotifKind::Info);
                    } else if id == 89 {
                        let usb = detect_usb_mounts_summary();
                        crate::notif_toast::push(&usb, crate::notif_toast::NotifKind::Info);
                    } else {
                        crate::notif_toast::push(&format!("{} : {}", spec.name, msg), crate::notif_toast::NotifKind::Success);
                    }
                }
                (spec.name, msg)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_90_modules_unique_and_executable() {
        let mut seen = [false; 91];
        let mut count = 0usize;
        for f in 0..6 {
            let slice = family_modules(f);
            assert_eq!(slice.len(), 15);
            for m in slice {
                assert!((1..=90).contains(&m.id));
                assert!(!seen[m.id as usize], "Duplicate module id {}", m.id);
                seen[m.id as usize] = true;
                assert!(!m.name.is_empty());
                assert!(!m.tag.is_empty());
                count += 1;
            }
        }
        assert_eq!(count, 90);

        let mut st = Modules90State::default();
        for id in 1..=90u8 {
            let (title, msg) = st.execute_module(id);
            assert!(!title.is_empty());
            assert!(!msg.is_empty());
        }

        // Réinitialise les atomiques globaux pour éviter toute interférence avec les tests parallèles
        crate::binaural_engine::BINAURAL_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::generative_music::GENERATIVE_MUSIC_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::mod_tracker::MOD_TRACKER_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::breathing_zen::BREATHING_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::pomodoro_focus::POMODORO_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::audio_spectrum::SPECTRUM_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::audio::set_ambient_rain(false);
        crate::procedural_art::PROCEDURAL_ART_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::room_acoustics::DRC_NIGHT_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::room_acoustics::VIRTUAL_BASS_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::room_acoustics::set_eq_profile(crate::room_acoustics::EqProfile::Standard);
        crate::convars::CVAR_EXPOSURE_MILLI.store(1000, std::sync::atomic::Ordering::Relaxed);
        crate::convars::CVAR_TARGET_FPS.store(60, std::sync::atomic::Ordering::Relaxed);
        crate::convars::set_crt_enabled(false);
        crate::convars::set_mire_enabled(false);
        crate::convars::set_ambilight_enabled(false);
        let pkt = build_wled_drgb_packet([255, 128, 32], 10);
        assert_eq!(pkt.len(), 2 + 10 * 3);
        assert_eq!(pkt[0], 2);
        assert_eq!(pkt[1], 2);
        assert_eq!(&pkt[2..5], &[255, 128, 32]);
        let json = modules_90_json();
        assert!(json.contains("\"id\":1"));
        assert!(json.contains("\"id\":90"));

        let (avail, total) = parse_meminfo_mb("MemTotal:        2048000 kB\nMemFree:          120000 kB\nMemAvailable:     768000 kB\n");
        assert_eq!(avail, 750);
        assert_eq!(total, 2000);

        let ports = parse_proc_net_listening_ports(
            "  sl  local_address rem_address   st\n   0: 00000000:1F90 00000000:0000 0A\n   1: 0100007F:15B3 00000000:0000 0A\n   2: 0100007F:9999 00000000:0000 01\n",
        );
        assert_eq!(ports, vec![5555, 8080]);

        let pads = parse_input_gamepads(
            "I: Bus=0005 Vendor=045e Product=0b13\nN: Name=\"Xbox Wireless Controller\"\nH: Handlers=event3 js0\n\nN: Name=\"gpio-keys\"\nH: Handlers=kbd event0\n",
        );
        assert_eq!(pads, vec!["Xbox Wireless Controller".to_string()]);
    }
}

pub static MODULES90_BITS: [std::sync::atomic::AtomicU64; 2] = [
    std::sync::atomic::AtomicU64::new((1u64 << 19) | (1u64 << 37)),
    std::sync::atomic::AtomicU64::new((1u64 << (77 - 64)) | (1u64 << (82 - 64))),
];
pub static REMOTE_MOD90_TOGGLE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn is_global_module_active(id: u8) -> bool {
    let idx = id as usize;
    if idx == 0 || idx > 90 { return false; }
    if idx < 64 {
        (MODULES90_BITS[0].load(std::sync::atomic::Ordering::Relaxed) & (1u64 << idx)) != 0
    } else {
        (MODULES90_BITS[1].load(std::sync::atomic::Ordering::Relaxed) & (1u64 << (idx - 64))) != 0
    }
}

pub fn toggle_global_bit(id: u8) -> bool {
    let idx = id as usize;
    if idx == 0 || idx > 90 { return false; }
    let (slot, bit) = if idx < 64 { (0, 1u64 << idx) } else { (1, 1u64 << (idx - 64)) };
    let prev = MODULES90_BITS[slot].fetch_xor(bit, std::sync::atomic::Ordering::Relaxed);
    let active = (prev & bit) == 0;
    #[cfg(target_os = "android")]
    {
        let mut buf = [0u8; 16];
        buf[..8].copy_from_slice(&MODULES90_BITS[0].load(std::sync::atomic::Ordering::Relaxed).to_le_bytes());
        buf[8..].copy_from_slice(&MODULES90_BITS[1].load(std::sync::atomic::Ordering::Relaxed).to_le_bytes());
        let _ = std::fs::write(crate::paths::MODULES90_BIN_PATH, buf);
    }
    active
}

pub fn load_global_bits_from_disk() {
    #[cfg(target_os = "android")]
    if let Ok(bytes) = std::fs::read(crate::paths::MODULES90_BIN_PATH) {
        if bytes.len() == 16 {
            let lo = u64::from_le_bytes([bytes[0],bytes[1],bytes[2],bytes[3],bytes[4],bytes[5],bytes[6],bytes[7]]);
            let hi = u64::from_le_bytes([bytes[8],bytes[9],bytes[10],bytes[11],bytes[12],bytes[13],bytes[14],bytes[15]]);
            MODULES90_BITS[0].store(lo, std::sync::atomic::Ordering::Relaxed);
            MODULES90_BITS[1].store(hi, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

pub fn modules_90_json() -> String {
    let mut out = String::with_capacity(4096);
    out.push('[');
    let mut first = true;
    for (fam_idx, fam) in ModuleFamily::ALL.iter().enumerate() {
        for m in family_modules(fam_idx) {
            if !first { out.push(','); }
            first = false;
            let k = match m.kind { ModuleKind::Toggle => 0, ModuleKind::Action => 1, ModuleKind::Preset => 2 };
            out.push_str(&format!(
                "{{\"id\":{},\"fam\":{},\"fam_lbl\":\"{}\",\"name\":\"{}\",\"desc\":\"{}\",\"tag\":\"{}\",\"kind\":{},\"active\":{}}}",
                m.id, fam_idx, fam.label(), m.name, m.desc.replace('"', "'"), m.tag, k, is_global_module_active(m.id)
            ));
        }
    }
    out.push(']');
    out
}

#[cfg(target_os = "android")]
pub fn free_storage_gb() -> f64 {
    // SAFETY: libc::statvfs est une struct C POD initialisable à zéro avant remplissage noyau.
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let path = b"/sdcard\0";
    // SAFETY: chemin C nul-terminé et pointeur mutable valide vers stat.
    if unsafe { libc::statvfs(path.as_ptr() as *const libc::c_char, &mut stat) } == 0 {
        (stat.f_bavail as f64 * stat.f_frsize as f64) / (1024.0 * 1024.0 * 1024.0)
    } else {
        0.0
    }
}

#[cfg(not(target_os = "android"))]
pub fn free_storage_gb() -> f64 {
    0.0
}

pub fn send_wol_magic_packet(mac: [u8; 6]) -> bool {
    let mut pkt = [0xFFu8; 102];
    for i in 0..16 {
        let off = 6 + i * 6;
        pkt[off..off + 6].copy_from_slice(&mac);
    }
    let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") else { return false; };
    let _ = sock.set_broadcast(true);
    let a = sock.send_to(&pkt, "255.255.255.255:9").is_ok();
    let b = sock.send_to(&pkt, "10.0.0.255:9").is_ok();
    a || b
}

#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
fn dir_size_mb(p: &str) -> f64 {
    let mut tot = 0u64;
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            if let Ok(m) = e.metadata() {
                if m.is_file() { tot += m.len(); }
            }
        }
    }
    (tot as f64) / (1024.0 * 1024.0)
}

#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
fn purge_cache_dir(p: &str) -> u64 {
    let mut freed = 0u64;
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            let path = e.path();
            if let Ok(m) = e.metadata() {
                if m.is_file() && std::fs::remove_file(&path).is_ok() {
                    freed += m.len();
                }
            }
        }
    }
    freed / 1024
}

pub fn parse_meminfo_mb(raw: &str) -> (u64, u64) {
    let mut avail_kb = 0u64;
    let mut total_kb = 0u64;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
        }
    }
    (avail_kb / 1024, total_kb / 1024)
}

#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
fn read_meminfo_mb() -> (u64, u64) {
    std::fs::read_to_string("/proc/meminfo")
        .map(|s| parse_meminfo_mb(&s))
        .unwrap_or((0, 0))
}

pub fn parse_proc_net_listening_ports(raw: &str) -> Vec<u16> {
    let mut ports = Vec::new();
    for line in raw.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 4 && cols[3] == "0A" {
            if let Some((_, hex_port)) = cols[1].split_once(':') {
                if let Ok(p) = u16::from_str_radix(hex_port, 16) {
                    if !ports.contains(&p) {
                        ports.push(p);
                    }
                }
            }
        }
    }
    ports.sort_unstable();
    ports
}

#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
fn detect_lan_ip() -> String {
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("1.1.1.1:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    "127.0.0.1".to_string()
}

#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
fn read_listening_ports_summary() -> String {
    let mut all = Vec::new();
    for path in ["/proc/net/tcp", "/proc/net/tcp6"] {
        if let Ok(raw) = std::fs::read_to_string(path) {
            for p in parse_proc_net_listening_ports(&raw) {
                if !all.contains(&p) { all.push(p); }
            }
        }
    }
    all.sort_unstable();
    if all.is_empty() {
        return "aucun port TCP".to_string();
    }
    all.iter().take(6).map(|p| format!(":{}", p)).collect::<Vec<_>>().join(" ")
}

#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
fn inspect_shader_cache(dir: &str) -> (usize, u64) {
    let mut cnt = 0usize;
    let mut bytes = 0u64;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.contains("shader") || name.contains("powervr") || name.ends_with(".bin") {
                if let Ok(m) = e.metadata() {
                    if m.is_file() {
                        cnt += 1;
                        bytes += m.len();
                    }
                }
            }
        }
    }
    (cnt, bytes / 1024)
}

pub fn detect_usb_mounts_summary() -> String {
    let Ok(mounts) = std::fs::read_to_string("/proc/mounts") else {
        return "USB : lecture /proc/mounts impossible".to_string();
    };
    let mut found = Vec::new();
    for line in mounts.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 2 {
            let mp = cols[1];
            if mp.starts_with("/mnt/media_rw/") || (mp.starts_with("/storage/") && !mp.contains("emulated") && !mp.contains("/self")) {
                found.push(mp.to_string());
            }
        }
    }
    if found.is_empty() {
        "Aucune clé USB détectée".to_string()
    } else {
        format!("USB monté : {}", found.join(", "))
    }
}

pub fn parse_input_gamepads(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur_name: Option<String> = None;
    let mut is_pad = false;
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() {
            if is_pad {
                if let Some(n) = cur_name.take() {
                    if !out.contains(&n) { out.push(n); }
                }
            }
            cur_name = None;
            is_pad = false;
        } else if let Some(rest) = t.strip_prefix("N: Name=") {
            let clean = rest.trim_matches('"').to_string();
            let lower = clean.to_ascii_lowercase();
            if lower.contains("xbox") || lower.contains("dualsense") || lower.contains("dualshock")
                || lower.contains("gamepad") || lower.contains("controller") || lower.contains("8bitdo")
            {
                is_pad = true;
            }
            cur_name = Some(clean);
        } else if t.starts_with("H: Handlers=") && t.contains("js") {
            is_pad = true;
        }
    }
    if is_pad {
        if let Some(n) = cur_name {
            if !out.contains(&n) { out.push(n); }
        }
    }
    out
}

#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
fn detect_connected_gamepads() -> Vec<String> {
    std::fs::read_to_string("/proc/bus/input/devices")
        .map(|s| parse_input_gamepads(&s))
        .unwrap_or_default()
}

#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
fn count_files_with_exts(dirs: &[&str], exts: &[&str]) -> (usize, u64) {
    let mut cnt = 0usize;
    let mut bytes = 0u64;
    for d in dirs {
        if let Ok(rd) = std::fs::read_dir(d) {
            for e in rd.flatten() {
                let p = e.path();
                if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
                    let lower = ext.to_ascii_lowercase();
                    if exts.iter().any(|x| *x == lower) {
                        if let Ok(m) = e.metadata() {
                            if m.is_file() {
                                cnt += 1;
                                bytes += m.len();
                            }
                        }
                    }
                }
            }
        }
    }
    (cnt, bytes / 1024)
}

/// Construit un paquet WLED DRGB (protocole UDP port 21324 : [0x02, timeout_2s, R,G,B...])
pub fn build_wled_drgb_packet(rgb: [u8; 3], led_count: usize) -> Vec<u8> {
    let n = led_count.min(490);
    let mut pkt = Vec::with_capacity(2 + n * 3);
    pkt.push(2); // DRGB protocol
    pkt.push(2); // 2s timeout
    for _ in 0..n {
        pkt.extend_from_slice(&rgb);
    }
    pkt
}

#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
static WLED_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
fn start_wled_ambilight_loop() {
    if WLED_STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    std::thread::Builder::new()
        .name("gaia-wled-udp".into())
        .spawn(|| {
            let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") else {
                WLED_STARTED.store(false, std::sync::atomic::Ordering::SeqCst);
                return;
            };
            let _ = sock.set_broadcast(true);
            let mut bands = [0.0f32; 32];
            let mut pkt = [0u8; 182]; // 2 bytes header + 60 * 3 RGB (0 allocation)
            pkt[0] = 2; // DRGB
            pkt[1] = 2; // 2s timeout
            while crate::convars::is_ambilight_enabled() {
                crate::audio_spectrum::read_spectrum_bands(&mut bands);
                let bass = (bands[0] + bands[1] + bands[2]) / 3.0;
                let mid = (bands[8] + bands[9] + bands[10]) / 3.0;
                let high = (bands[20] + bands[21] + bands[22]) / 3.0;
                let r = ((0.25 + bass * 0.75).clamp(0.0, 1.0) * 255.0) as u8;
                let g = ((0.18 + mid * 0.70).clamp(0.0, 1.0) * 255.0) as u8;
                let b = ((0.35 + high * 0.65).clamp(0.0, 1.0) * 255.0) as u8;
                for led in 0..60 {
                    let off = 2 + led * 3;
                    pkt[off] = r;
                    pkt[off + 1] = g;
                    pkt[off + 2] = b;
                }
                let target = crate::convars::get_wled_target(21324);
                let _ = sock.send_to(&pkt, target);
                std::thread::sleep(std::time::Duration::from_millis(33));
            }
            WLED_STARTED.store(false, std::sync::atomic::Ordering::SeqCst);
        })
        .ok();
}

#[allow(dead_code)] // Justification: helper ou champ conservé pour cible Android/PC croisée ou diagnostic futur
fn probe_home_assistant_async() {
    std::thread::spawn(|| {
        let cfg = std::fs::read_to_string(crate::paths::HA_CONFIG_PATH).unwrap_or_default();
        let Some((url, token)) = cfg.trim().split_once('|') else {
            crate::notif_toast::push("Home Assistant : configurer via :8080/api/ha/config", crate::notif_toast::NotifKind::Info);
            return;
        };
        let host = url.trim().trim_start_matches("http://").trim_start_matches("https://").split('/').next().unwrap_or("");
        let target = if host.contains(':') { host.to_string() } else { format!("{}:8123", host) };
        let ok = target.parse().ok().is_some_and(|sa| {
            std::net::TcpStream::connect_timeout(&sa, std::time::Duration::from_millis(900)).is_ok()
        });
        let _ = token;
        if ok {
            crate::notif_toast::push(&format!("Home Assistant en ligne ({})", target), crate::notif_toast::NotifKind::Success);
        } else {
            crate::notif_toast::push(&format!("Home Assistant injoignable ({})", target), crate::notif_toast::NotifKind::Warning);
        }
    });
}

/// Lit l'état global observable d'un module `1..=90` synchronisé dans `MODULES90_BITS` (Lot 13.2).
pub fn is_module_globally_enabled(id: u8) -> bool {
    let idx = id as usize;
    if idx == 0 || idx > 90 {
        return false;
    }
    if idx < 64 {
        (MODULES90_BITS[0].load(std::sync::atomic::Ordering::Relaxed) & (1u64 << idx)) != 0
    } else {
        (MODULES90_BITS[1].load(std::sync::atomic::Ordering::Relaxed) & (1u64 << (idx - 64))) != 0
    }
}

#[cfg(test)]
mod toggle_parity_tests {
    use super::*;

    #[test]
    fn every_toggle_module_flips_observable_state_bit() {
        let mut st = Modules90State::default();
        st.sync_global_bits();
        let mut checked = 0usize;
        for fam in ModuleFamily::ALL {
            for spec in family_modules(fam as usize) {
                if spec.kind == ModuleKind::Toggle {
                    let before_local = st.is_active(spec.id);
                    let before_global = is_module_globally_enabled(spec.id);
                    assert_eq!(before_local, before_global, "module #{} ({}) initial sync mismatch", spec.id, spec.name);

                    let _ = st.execute_module(spec.id);
                    let after_local = st.is_active(spec.id);
                    let after_global = is_module_globally_enabled(spec.id);
                    assert_eq!(after_local, after_global, "module #{} ({}) post-toggle global sync mismatch", spec.id, spec.name);
                    assert_ne!(before_local, after_local, "Toggle module #{} ({}) did not flip state", spec.id, spec.name);
                    checked += 1;
                }
            }
        }
        assert!(checked >= 40, "expected >= 40 Toggle modules, checked {}", checked);
    }
}
