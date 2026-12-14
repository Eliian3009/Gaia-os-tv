//! GAIA-TV OS — Mode Veille Tableau d'École Sombre ("Écrit à la Craie")
//! 6 Continents · 45 Nouvelles Sélectionnables et Consultables
//! Compatible GPU PowerVR BXE-4-32 (TBDR, 0-discard, 0-allocation par frame)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContinentId {
    Africa = 0,
    Asia = 1,
    Europe = 2,
    Americas = 3,
    Oceania = 4,
    Antarctica = 5,
}

impl ContinentId {
    pub const ALL: [ContinentId; 6] = [
        ContinentId::Africa,
        ContinentId::Asia,
        ContinentId::Europe,
        ContinentId::Americas,
        ContinentId::Oceania,
        ContinentId::Antarctica,
    ];

    pub fn chalk_header(self) -> &'static str {
        match self {
            ContinentId::Africa => "I. AFRIQUE",
            ContinentId::Asia => "II. ASIE",
            ContinentId::Europe => "III. EUROPE",
            ContinentId::Americas => "IV. AMERIQUE",
            ContinentId::Oceania => "V. OCEANIE",
            ContinentId::Antarctica => "VI. ANTARCTIQUE",
        }
    }
    pub const fn recommend_media_for_hour(hour: u8) -> (&'static str, &'static str) {
        match hour {
            6..=11 => ("Matinée Zen & Info", "Ambiance Mont Fuji · Café & Brève Monde"),
            12..=17 => ("Session Rétro & Découverte", "36 Jeux Rétro · Globe Solaire 3D"),
            18..=21 => ("Soirée Cinéma & Anime", "Dan Da Dan 4K · Stremio / Jellyfin"),
            _ => ("Veille Nocturne Douce", "Bruit Rose Pluie + Mode Nuit DRC"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ChalkNewsItem {
    pub code: &'static str,
    pub continent: ContinentId,
    pub headline: &'static str,
    pub summary: &'static str,
    pub detail: &'static str,
}

pub const CHALK_NEWS_45: [ChalkNewsItem; 45] = [
    // AFRIQUE (8)
    ChalkNewsItem { code: "AF-01", continent: ContinentId::Africa, headline: "Cap-Vert: second mandat provisoire", summary: "José Maria Neves en tête selon les résultats provisoires.", detail: "Suivi électoral et continuité institutionnelle en Afrique de l'Ouest." },
    ChalkNewsItem { code: "AF-02", continent: ContinentId::Africa, headline: "Santé mondiale et science", summary: "Lancement du mouvement Together for Science and Health avec 240+ acteurs.", detail: "Renforcement de la confiance scientifique et de la coopération sanitaire." },
    ChalkNewsItem { code: "AF-03", continent: ContinentId::Africa, headline: "Financement climatique en débat", summary: "Appels à élargir la contribution des acteurs énergétiques.", detail: "Enjeux de financement de l'adaptation et de la résilience climatique." },
    ChalkNewsItem { code: "AF-04", continent: ContinentId::Africa, headline: "Énergie et marchés mondiaux", summary: "Impact durable des tensions énergétiques sur les approvisionnements.", detail: "Analyse des coûts énergétiques et de la sécurité d'approvisionnement." },
    ChalkNewsItem { code: "AF-05", continent: ContinentId::Africa, headline: "Liaisons numériques et satcom", summary: "Extension des accès de données dans les zones éloignées.", detail: "Soutien aux services locaux et aux communications distantes." },
    ChalkNewsItem { code: "AF-06", continent: ContinentId::Africa, headline: "Eau et agriculture sobre", summary: "Adaptation des cultures aux variations saisonnières.", detail: "Gestion des bassins versants et pratiques agricoles durables." },
    ChalkNewsItem { code: "AF-07", continent: ContinentId::Africa, headline: "Archives et langues locales", summary: "Sauvegarde numérique du patrimoine et des récits régionaux.", detail: "Consultation locale sobre et lisible sur grand écran." },
    ChalkNewsItem { code: "AF-08", continent: ContinentId::Africa, headline: "Ressources éducatives légères", summary: "Diffusion de fiches d'étude accessibles hors-ligne.", detail: "Format texte à fort contraste adapté aux modes veille." },

    // ASIE (8)
    ChalkNewsItem { code: "AS-01", continent: ContinentId::Asia, headline: "Sommet régional à Manille", summary: "Commerce, sécurité et énergie au coeur des discussions.", detail: "Rencontres régionales sur fond de tensions énergétiques et maritimes." },
    ChalkNewsItem { code: "AS-02", continent: ContinentId::Asia, headline: "Échanges diplomatiques à Shenzhen", summary: "Discussions bilatérales et trilatérales en novembre 2026.", detail: "Suivi des négociations diplomatiques et des équilibres régionaux." },
    ChalkNewsItem { code: "AS-03", continent: ContinentId::Asia, headline: "Décision de la CIJ sur le Myanmar", summary: "La Cour statue sur un génocide visant la minorité rohingya.", detail: "Portée juridique internationale et réactions diplomatiques." },
    ChalkNewsItem { code: "AS-04", continent: ContinentId::Asia, headline: "Puces et restrictions export", summary: "Les mesures d'exportation stimulent l'industrie locale des puces.", detail: "Évolution des chaînes de semi-conducteurs et de calcul." },
    ChalkNewsItem { code: "AS-05", continent: ContinentId::Asia, headline: "Corée du Sud: grand examen", summary: "Plus de 550 000 élèves mobilisés pour l'épreuve universitaire.", detail: "Organisation des centres d'examen et vigilance sur l'usage de l'IA." },
    ChalkNewsItem { code: "AS-06", continent: ContinentId::Asia, headline: "Bangladesh: tensions politiques", summary: "Incidents signales autour des partisans de Sheikh Hasina.", detail: "Suivi de la situation interieure et des mesures de securite." },
    ChalkNewsItem { code: "AS-07", continent: ContinentId::Asia, headline: "Turquie: alerte a Antalya", summary: "Evacuation sans incident apres une fausse alerte a la bombe.", detail: "Verification des procedures de surete aeroportuaire." },
    ChalkNewsItem { code: "AS-08", continent: ContinentId::Asia, headline: "Reseaux electriques urbains", summary: "Equilibrage de la charge et stockage dans les grandes villes.", detail: "Optimisation de la distribution electrique en periode de pointe." },

    // EUROPE (8)
    ChalkNewsItem { code: "EU-01", continent: ContinentId::Europe, headline: "Menace cyber jugee inedite", summary: "Alerte elevee face aux attaques informatiques ciblees.", detail: "Renforcement de la resilience numerique et des sauvegardes." },
    ChalkNewsItem { code: "EU-02", continent: ContinentId::Europe, headline: "Pont de Crimee et ripostes", summary: "Nouvelles frappes signalees et avertissements de represaille.", detail: "Suivi de la situation strategique en mer Noire et en Ukraine." },
    ChalkNewsItem { code: "EU-03", continent: ContinentId::Europe, headline: "Visite en Ukraine et defence", summary: "Le prince Harry evoque sa disponibilite a servir dans l'armee.", detail: "Initiatives d'aide et suivi des engagements militaires." },
    ChalkNewsItem { code: "EU-04", continent: ContinentId::Europe, headline: "Proces Zecler: requisitions", summary: "Quatre a six ans de prison requis contre trois policiers.", detail: "Dernieres etapes d'audience et suivi judiciaire." },
    ChalkNewsItem { code: "EU-05", continent: ContinentId::Europe, headline: "Angleterre: quatre coupables", summary: "Quatre hommes reconnus coupables de violences sexuelles.", detail: "Suites judiciaires et dispositifs d'accompagnement." },
    ChalkNewsItem { code: "EU-06", continent: ContinentId::Europe, headline: "Vendange mondiale 2026 en baisse", summary: "Recul attendu de la production viticole cette annee.", detail: "Impact des conditions meteorologiques sur les vignobles." },
    ChalkNewsItem { code: "EU-07", continent: ContinentId::Europe, headline: "Travaux du GIEC et COP31", summary: "Debats sur le calendrier et le financement des rapports climat.", detail: "Enjeux de coordination scientifique internationale." },
    ChalkNewsItem { code: "EU-08", continent: ContinentId::Europe, headline: "Scenes culturelles et debats", summary: "Actualite des arts vivants et dossiers judiciaires culturels.", detail: "Programmation automnale et suivi mediatique." },

    // AMERIQUE (8)
    ChalkNewsItem { code: "AM-01", continent: ContinentId::Americas, headline: "Floride: fortes pluies et crues", summary: "Plus de 30 cm de pluie depuis mardi et inondations locales.", detail: "Suivi des niveaux d'eau, circulation et prevention." },
    ChalkNewsItem { code: "AM-02", continent: ContinentId::Americas, headline: "Haiti: operations et proces", summary: "Operation policiere a Port-au-Prince et verdict lie a 2021.", detail: "Suivi securitaire et procedures liees au dossier Moise." },
    ChalkNewsItem { code: "AM-03", continent: ContinentId::Americas, headline: "Panama: financement climat", summary: "Appel a elargir la contribution des pays petroliers.", detail: "Debats sur la repartition des efforts financiers climatiques." },
    ChalkNewsItem { code: "AM-04", continent: ContinentId::Americas, headline: "Marches et capitaux IA", summary: "Fortes leves et mouvements sur les valeurs technologiques.", detail: "Surveillance des valorisations et des infrastructures de calcul." },
    ChalkNewsItem { code: "AM-05", continent: ContinentId::Americas, headline: "Quebec: lumiere et veille", summary: "Ajustement de la luminosite et des horaires en novembre.", detail: "Confort visuel nocturne sur dalle TV au salon." },
    ChalkNewsItem { code: "AM-06", continent: ContinentId::Americas, headline: "Trafic aerien et logistique", summary: "Retards et reprises progressives sur certains axes.", detail: "Coordination des vols et information des voyageurs." },
    ChalkNewsItem { code: "AM-07", continent: ContinentId::Americas, headline: "Mort de l'hippopotame Fiona", summary: "Deces a 9 ans apres avoir ingere un bonnet tombe dans l'enclos.", detail: "Rappel sur la securite des enclos et des abords." },
    ChalkNewsItem { code: "AM-08", continent: ContinentId::Americas, headline: "Modeles demographiques revus", summary: "La baisse des taux de natalite change les projections de 1960.", detail: "Lecture critique des modeles mathematiques face aux faits." },

    // OCEANIE (8)
    ChalkNewsItem { code: "OC-01", continent: ContinentId::Oceania, headline: "Accord de defence renforce", summary: "Signature avec les Philippines lors du sommet regional.", detail: "Cooperation securitaire et maritime dans l'Indo-Pacifique." },
    ChalkNewsItem { code: "OC-02", continent: ContinentId::Oceania, headline: "Echanges commerciaux regionaux", summary: "Discussions sur l'energie et les flux avec l'Asie du Sud-Est.", detail: "Stabilite des echanges et partenariats regionaux." },
    ChalkNewsItem { code: "OC-03", continent: ContinentId::Oceania, headline: "Observation du Pacifique", summary: "Suivi des courants marins et des variations cotieres.", detail: "Donnees hydrographiques et prevention des risques." },
    ChalkNewsItem { code: "OC-04", continent: ContinentId::Oceania, headline: "Micro-reseaux insulaires", summary: "Solaire et stockage local pour les collectivites insulaires.", detail: "Reduction de la dependance aux importations energetiques." },
    ChalkNewsItem { code: "OC-05", continent: ContinentId::Oceania, headline: "Protection de la biodiversite", summary: "Suivi des habitats sensibles et programmes de conservation.", detail: "Inventaires ecologiques et restauration des milieux." },
    ChalkNewsItem { code: "OC-06", continent: ContinentId::Oceania, headline: "Cables sous-marins et reseau", summary: "Maintien de la connectivite internationale vers l'Oceanie.", detail: "Redondance des liaisons et prevention des coupures." },
    ChalkNewsItem { code: "OC-07", continent: ContinentId::Oceania, headline: "Debut de l'ete austral", summary: "Hausse saisonniere des temperatures dans l'hemisphere Sud.", detail: "Suivi meteorologique et prevention estivale." },
    ChalkNewsItem { code: "OC-08", continent: ContinentId::Oceania, headline: "Creation et jeux independants", summary: "Nouvelles productions numeriques et culturelles de la region.", detail: "Interfaces legeres et accessibles depuis le canape." },

    // ANTARCTIQUE (5)
    ChalkNewsItem { code: "AN-01", continent: ContinentId::Antarctica, headline: "Nouvelle carte sous la glace", summary: "Decouverte d'une vallee et de nombreuses collines enfouies.", detail: "Nouvelle lecture du relief subglaciaire de l'Antarctique." },
    ChalkNewsItem { code: "AN-02", continent: ContinentId::Antarctica, headline: "Nouvelle ile en mer de Weddell", summary: "Reperee pres de l'ile Joinville lors d'une expedition polaire.", detail: "Leves cartographiques et suivi de l'environnement polaire." },
    ChalkNewsItem { code: "AN-03", continent: ContinentId::Antarctica, headline: "Releve des bases polaires", summary: "Arrivee d'equipes saisonnieres a Dumont d'Urville et Concordia.", detail: "Soutien scientifique et maintenance des stations de recherche." },
    ChalkNewsItem { code: "AN-04", continent: ContinentId::Antarctica, headline: "Satellites et science polaire", summary: "Appui spatial pour l'etude du climat et de la faune.", detail: "Collecte et transmission de donnees depuis les regions polaires." },
    ChalkNewsItem { code: "AN-05", continent: ContinentId::Antarctica, headline: "Voyager 1 a un jour-lumiere", summary: "La sonde atteint un jour-lumiere de la Terre apres pres de 50 ans.", detail: "Jalon historique d'exploration spatiale lointaine." },
];

#[derive(Clone, Debug)]
pub struct ChalkboardScreensaverState {
    pub active: bool,
    pub selected_index: usize,
    pub detail_open: bool,
    pub chalk_dust_phase: f32,
    pub wipe_progress: f32,
    pub last_news_index: usize,
    pub last_detail_open: bool,
    pub auto_rotate: bool,
    pub rotate_timer: f32,
    pub rotate_interval_secs: f32,
    pub top_line_cache: String,
    pub bot_line_cache: String,
}

impl Default for ChalkboardScreensaverState {
    fn default() -> Self {
        Self {
            active: false,
            selected_index: 0,
            detail_open: false,
            chalk_dust_phase: 0.0,
            wipe_progress: 1.0,
            last_news_index: 999,
            last_detail_open: false,
            auto_rotate: true,
            rotate_timer: 0.0,
            rotate_interval_secs: 15.0,
            top_line_cache: String::new(),
            bot_line_cache: String::new(),
        }
    }
}

impl ChalkboardScreensaverState {
    pub fn open(&mut self) {
        self.active = true;
        self.detail_open = false;
        self.rotate_timer = 0.0;
        self.wipe_progress = 0.0;
        self.last_news_index = 999;
    }

    pub fn close_and_reset(&mut self) {
        self.active = false;
        self.detail_open = false;
        self.rotate_timer = 0.0;
        self.wipe_progress = 1.0;
    }

    pub fn move_item(&mut self, delta: isize) {
        let len = CHALK_NEWS_45.len() as isize;
        self.selected_index = ((self.selected_index as isize + delta).rem_euclid(len)) as usize;
        self.rotate_timer = -15.0; // Pause de 30s après sélection manuelle pour laisser lire
        self.wipe_progress = 0.0;
    }

    pub fn jump_continent(&mut self, dir: isize) {
        let current = self.current_item().continent as isize;
        let next_c = ((current + dir).rem_euclid(6)) as usize;
        if let Some((idx, _)) = CHALK_NEWS_45
            .iter()
            .enumerate()
            .find(|(_, item)| item.continent as usize == next_c)
        {
            self.selected_index = idx;
            self.rotate_timer = -15.0; // Pause de 30s après saut de continent
            self.wipe_progress = 0.0;
        }
    }

    pub fn toggle_detail(&mut self) {
        if self.active {
            self.detail_open = !self.detail_open;
            self.rotate_timer = 0.0;
            self.wipe_progress = 0.0;
        }
    }

    /// Retour B / Retour : ferme d'abord la fiche détail, puis quitte le tableau si déjà sur la liste.
    pub fn handle_back(&mut self) -> bool {
        if !self.active {
            return false;
        }
        if self.detail_open {
            self.detail_open = false;
            self.rotate_timer = 0.0;
            self.wipe_progress = 0.0;
        } else {
            self.close_and_reset();
        }
        true
    }

    pub fn tick(&mut self, dt_secs: f32) -> bool {
        if !self.active {
            return false;
        }
        self.chalk_dust_phase = (self.chalk_dust_phase + dt_secs.clamp(0.0, 0.1) * 0.8) % std::f32::consts::TAU;
        if self.wipe_progress < 1.0 {
            self.wipe_progress = (self.wipe_progress + dt_secs.clamp(0.0, 0.1) / 0.70).min(1.0);
        }
        // Rotation automatique toutes les 15 secondes
        if !self.detail_open && self.auto_rotate {
            self.rotate_timer += dt_secs;
            if self.rotate_timer >= self.rotate_interval_secs {
                self.rotate_timer = 0.0;
                self.wipe_progress = 0.0;
                let len = CHALK_NEWS_45.len() as isize;
                self.selected_index = ((self.selected_index as isize + 1).rem_euclid(len)) as usize;
                return true;
            }
        }
        false
    }

    #[inline]
    pub fn current_item(&self) -> ChalkNewsItem {
        CHALK_NEWS_45[self.selected_index % CHALK_NEWS_45.len()]
    }

    pub fn sync_hud_lines(&mut self) -> bool {
        if !self.active {
            return false;
        }
        if self.last_news_index != self.selected_index || self.last_detail_open != self.detail_open {
            self.last_news_index = self.selected_index;
            self.last_detail_open = self.detail_open;
            let item = self.current_item();
            let mode = if self.detail_open { "FICHE" } else { "TABLEAU" };

            self.top_line_cache = format!(
                "[CRAIE-{}] {} {} : {}",
                mode,
                item.code,
                item.continent.chalk_header(),
                item.headline.to_ascii_uppercase()
            );

            if self.detail_open {
                self.bot_line_cache = format!("DETAIL : {} | [B] LISTE", item.detail);
            } else {
                self.bot_line_cache = format!("{} | [OK] FICHE  [B] SALON", item.summary);
            }
            true
        } else {
            false
        }
    }

    pub fn hud_lines(&self) -> (&str, &str) {
        (&self.top_line_cache, &self.bot_line_cache)
    }

    pub fn consulted_sheet(&self) -> String {
        let item = self.current_item();
        format!(
            "=== {} · {} ===\nTitre : {}\nResume : {}\nDetails : {}",
            item.code,
            item.continent.chalk_header(),
            item.headline,
            item.summary,
            item.detail
        )
    }
}

// ============================================================================
// RemoteIdleWatcher — Déclenchement automatique de l'économiseur d'écran
// ============================================================================

pub struct RemoteIdleWatcher {
    pub last_activity: std::time::Instant,
    pub idle_timeout_secs: f32,
}

impl RemoteIdleWatcher {
    pub fn new(idle_timeout_secs: f32) -> Self {
        Self {
            last_activity: std::time::Instant::now(),
            idle_timeout_secs: idle_timeout_secs.max(5.0),
        }
    }

    #[inline]
    pub fn notify_remote_input(&mut self) {
        self.last_activity = std::time::Instant::now();
    }

    pub fn tick_auto_screensaver(
        &mut self,
        now: std::time::Instant,
        in_game: bool,
        chalkboard: &mut ChalkboardScreensaverState,
    ) -> bool {
        if chalkboard.active || in_game {
            return false;
        }
        let elapsed = now.saturating_duration_since(self.last_activity).as_secs_f32();
        if elapsed >= self.idle_timeout_secs {
            chalkboard.open();
            log::info!("GAIA-CRAIE -> Activation automatique après {:.1}s d'inactivité", elapsed);
            return true;
        }
        false
    }
}

// ============================================================================
// Routage des Touches Télécommande pour le Mode Veille
// ============================================================================

pub fn handle_chalkboard_key_code(
    chalk: &mut ChalkboardScreensaverState,
    key_code: i32,
    pressed: bool,
) -> bool {
    if !pressed || !chalk.active {
        return false;
    }
    match key_code {
        // Haut / Bas : nouvelle précédente / suivante
        19 => {
            chalk.move_item(-1);
            true
        }
        20 => {
            chalk.move_item(1);
            true
        }
        // Gauche / Droite : continent précédent / suivant
        21 => {
            chalk.jump_continent(-1);
            true
        }
        22 => {
            chalk.jump_continent(1);
            true
        }
        // OK / Entrée / A : consulter ou fermer la fiche détaillée
        23 | 66 | 96 | 188 => {
            chalk.toggle_detail();
            if chalk.detail_open {
                log::info!("GAIA-CRAIE -> Fiche ouverte :\n{}", chalk.consulted_sheet());
            } else {
                log::info!("GAIA-CRAIE -> Retour à la liste des 45 nouvelles");
            }
            true
        }
        // Retour / B / Échap : ferme la fiche ou quitte le mode veille
        4 | 97 | 111 | 189 => {
            chalk.handle_back();
            true
        }
        _ => false,
    }
}

// ============================================================================
// Source Fragment Shader GLSL ES 3.2 (Ardoise sombre & poussière de craie)
// 0-discard pour préserver l'accélération TBDR Early-Z PowerVR BXE-4-32
// ============================================================================

pub const CHALKBOARD_FRAG_SRC: &str = r#"#version 300 es
precision mediump float;

in highp vec2 v_uv;
in highp vec3 v_world;

uniform mediump float u_time;
uniform mediump float u_quality_mode; // 0.0 = Fluide, 1.0 = Détaillé
uniform mediump float u_night_mode;   // 0.0 = Jour,   1.0 = Nuit
uniform mediump float u_chalk_dust;   // Phase douce de poussière / ambiance craie

out vec4 frag_color;

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float value_noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);

    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));

    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

void main() {
    // Grain d'ardoise sombre et légères traces de craie
    vec2 slate_uv = v_uv * 18.0 + v_world.xz * 0.25;
    float slate_grain = value_noise(slate_uv);
    float fine_dust = value_noise(v_uv * 64.0 + vec2(u_chalk_dust * 0.35, -u_chalk_dust * 0.2));

    // Teinte de base ardoise sombre (lisible et reposante au salon)
    vec3 slate_dark = vec3(0.055, 0.068, 0.082);
    vec3 slate_mid  = vec3(0.095, 0.112, 0.132);
    vec3 col = mix(slate_dark, slate_mid, slate_grain);

    // Voile de craie discret en surface
    vec3 chalk_tint = vec3(0.86, 0.88, 0.90);
    float dust_mask = smoothstep(0.58, 0.92, fine_dust) * 0.08;
    col = mix(col, chalk_tint, dust_mask);

    // Détails supplémentaires uniquement en mode Détaillé (u_quality_mode > 0.5)
    if (u_quality_mode > 0.5) {
        float micro_stroke = smoothstep(0.62, 0.95, value_noise(v_uv * 110.0 + u_time * 0.04));
        col += chalk_tint * micro_stroke * 0.035;
    }

    // Encadrement subtil de tableau d'école et vignettage doux
    vec2 centered = v_uv * 2.0 - 1.0;
    float edge_dist = max(abs(centered.x), abs(centered.y));
    float frame_border = smoothstep(0.92, 0.96, edge_dist) * (1.0 - smoothstep(0.96, 0.99, edge_dist));
    col = mix(col, vec3(0.36, 0.27, 0.18), frame_border * 0.45);

    float vignette = clamp(1.0 - dot(centered, centered) * 0.32, 0.65, 1.0);
    col *= vignette;

    // Adaptation douce au mode Nuit
    vec3 night_scale = mix(vec3(1.0), vec3(0.75, 0.64, 0.56), clamp(u_night_mode, 0.0, 1.0));
    col *= night_scale;

    frag_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;

// Helper pour découper un texte en deux lignes équilibrées sans couper les mots
fn split_two_lines(prefix: &str, text: &str, max_len: usize) -> (String, String) {
    let full = format!("{}{}", prefix, text);
    if full.chars().count() <= max_len {
        return (full, String::new());
    }
    let target = max_len.saturating_sub(2);
    let mut best_split = 0;
    for (count, (idx, ch)) in full.char_indices().enumerate() {
        if count > target {
            break;
        }
        if ch == ' ' && count >= prefix.len() + 6 {
            best_split = idx;
        }
    }
    if best_split > prefix.len() {
        let line1 = full[..best_split].trim().to_string();
        let rest = full[best_split..].trim();
        let line2 = if rest.chars().count() <= max_len {
            rest.to_string()
        } else {
            let mut cut = 0;
            for (c2, (idx, ch)) in rest.char_indices().enumerate() {
                if c2 > max_len.saturating_sub(3) { break; }
                if ch == ' ' { cut = idx; }
            }
            if cut > 0 {
                format!("{}...", &rest[..cut])
            } else {
                let s: String = rest.chars().take(max_len.saturating_sub(3)).collect();
                format!("{}...", s)
            }
        };
        (line1, line2)
    } else {
        let s: String = full.chars().take(max_len).collect();
        (s, String::new())
    }
}

// ============================================================================
// ChalkboardHudOverlay — Mise en cache 0-allocation par frame pour l'affichage
// ============================================================================

#[derive(Clone, Debug, Default)]
pub struct ChalkboardHudOverlay {
    pub cached_index: usize,
    pub cached_detail_open: bool,
    pub header_line: String,
    pub title_line: String,
    pub facts_line1: String,
    pub facts_line2: String,
    pub detail_line1: String,
    pub detail_line2: String,
    pub context_line: String,
    pub nav_line: String,
}

impl ChalkboardHudOverlay {
    pub fn sync_from_state(&mut self, chalk: &ChalkboardScreensaverState) {
        if !chalk.active {
            return;
        }
        if self.cached_index == chalk.selected_index
            && self.cached_detail_open == chalk.detail_open
            && !self.header_line.is_empty()
        {
            return;
        }
        let item = chalk.current_item();
        self.cached_index = chalk.selected_index;
        self.cached_detail_open = chalk.detail_open;

        let continent_name = match item.continent {
            ContinentId::Africa => "AFRIQUE",
            ContinentId::Americas => "AMERIQUES",
            ContinentId::Asia => "ASIE",
            ContinentId::Europe => "EUROPE",
            ContinentId::Oceania => "OCEANIE",
            ContinentId::Antarctica => "ANTARCTIQUE",
        };

        if chalk.detail_open {
            self.header_line = format!(
                "{} - {} [{:02}/45] · DOSSIER ANALYSE",
                continent_name, item.code, self.cached_index + 1
            );
            self.title_line = format!("FICHE : {}", item.headline);
            let (f1, f2) = split_two_lines("RESUME: ", item.summary, 46);
            self.facts_line1 = f1;
            self.facts_line2 = f2;
            let (d1, d2) = split_two_lines("ANALYSE: ", item.detail, 46);
            self.detail_line1 = d1;
            self.detail_line2 = d2;
            self.context_line = format!("ARCHIVES : {} - VEILLE GAIA", continent_name);
            self.nav_line = "[OK] FERMER FICHE          [B] SALON".to_string();
        } else {
            self.header_line = format!(
                "{} - {} [{:02}/45] - AUTO 15S",
                continent_name, item.code, self.cached_index + 1
            );
            self.title_line = item.headline.to_string();
            let (f1, f2) = split_two_lines("FAITS: ", item.summary, 46);
            self.facts_line1 = f1;
            self.facts_line2 = f2;
            let (d1, d2) = split_two_lines("ENJEUX: ", item.detail, 46);
            self.detail_line1 = d1;
            self.detail_line2 = d2;
            let tag = match item.continent {
                ContinentId::Africa => "GEOPOLITIQUE - INSTITUTIONS - PAIX",
                ContinentId::Asia => "INDUSTRIE - TECH - EQUILIBRES D'ASIE",
                ContinentId::Europe => "STRATEGIE - CYBER - MARCHE ET ENERGIE",
                ContinentId::Americas => "SOCIETE - CLIMAT - ECONOMIE GLOBALE",
                ContinentId::Oceania => "DEFENSE - OCEANOGRAPHIE - RESEAUX",
                ContinentId::Antarctica => "SCIENCES POLAIRES - GLACIOLOGIE",
            };
            self.context_line = format!("REP: {}", tag);
            self.nav_line = "[D-PAD] NOUVELLE   [OK] FICHE   [B] SALON".to_string();
        }
    }

    pub fn status_line<'a>(
        &'a self,
        chalk: &ChalkboardScreensaverState,
        fallback: &'a str,
    ) -> &'a str {
        if !chalk.active || self.header_line.is_empty() {
            fallback
        } else {
            &self.header_line
        }
    }

    pub fn detail_lines(&self) -> [&str; 6] {
        [
            &self.title_line,
            &self.facts_line1,
            &self.facts_line2,
            &self.detail_line1,
            &self.detail_line2,
            &self.context_line,
        ]
    }

    pub fn nav_line(&self) -> &str {
        &self.nav_line
    }
}

// ============================================================================
// Périodes de la Journée & Rotation Temporelle Circadienne
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayPeriod {
    Morning,   // 05h - 11h
    Afternoon, // 12h - 17h
    Evening,   // 18h - 22h
    Night,     // 23h - 04h
}

impl DayPeriod {
    pub fn from_hour(hour: u8) -> Self {
        match hour % 24 {
            5..=11 => DayPeriod::Morning,
            12..=17 => DayPeriod::Afternoon,
            18..=22 => DayPeriod::Evening,
            _ => DayPeriod::Night,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DayPeriod::Morning => "MATIN",
            DayPeriod::Afternoon => "APRES-MIDI",
            DayPeriod::Evening => "SOIREE",
            DayPeriod::Night => "NUIT",
        }
    }

    /// Teinte/facteur d'ambiance selon le moment de la journée (0.0 = jour plein, 1.0 = nuit douce)
    pub fn night_factor(self) -> f32 {
        match self {
            DayPeriod::Morning => 0.10,
            DayPeriod::Afternoon => 0.0,
            DayPeriod::Evening => 0.45,
            DayPeriod::Night => 0.85,
        }
    }
}

/// Calcule l'index de nouvelle actif à partir de l'heure (0..23), de la minute (0..59)
/// et d'un éventuel décalage manuel au D-Pad.
pub fn compute_scheduled_news_index(hour: u8, minute: u8, manual_delta: isize) -> usize {
    let h = (hour % 24) as usize;
    let period_slot = match DayPeriod::from_hour(hour) {
        DayPeriod::Morning => 0,
        DayPeriod::Afternoon => 11,
        DayPeriod::Evening => 22,
        DayPeriod::Night => 33,
    };
    let half_hour_step = (minute / 30) as usize; // rotation toutes les 30 min
    let base = (period_slot + h + half_hour_step) % 45;
    ((base as isize + manual_delta).rem_euclid(45)) as usize
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DailyNewsEntry {
    pub code: String,
    pub country: String,
    pub headline: String,
    pub summary: String,
    pub detail: String,
}

/// Détecte le pays concerné à partir du titre/description si non fourni explicitement.
pub fn infer_country_label(title: &str, desc: &str, default_country: &str) -> String {
    let text = format!("{} {}", title, desc).to_lowercase();
    let rules: &[(&str, &str)] = &[
        ("québec", "CANADA · QUÉBEC"),
        ("quebec", "CANADA · QUÉBEC"),
        ("montréal", "CANADA · QUÉBEC"),
        ("montreal", "CANADA · QUÉBEC"),
        ("ottawa", "CANADA"),
        ("canada", "CANADA"),
        ("toronto", "CANADA"),
        ("états-unis", "ÉTATS-UNIS"),
        ("etats-unis", "ÉTATS-UNIS"),
        ("washington", "ÉTATS-UNIS"),
        ("new york", "ÉTATS-UNIS"),
        ("floride", "ÉTATS-UNIS"),
        ("californie", "ÉTATS-UNIS"),
        ("trump", "ÉTATS-UNIS"),
        ("france", "FRANCE"),
        ("paris", "FRANCE"),
        ("lyon", "FRANCE"),
        ("marseille", "FRANCE"),
        ("ukraine", "UKRAINE"),
        ("kyiv", "UKRAINE"),
        ("kiev", "UKRAINE"),
        ("russie", "RUSSIE"),
        ("moscou", "RUSSIE"),
        ("chine", "CHINE"),
        ("pékin", "CHINE"),
        ("beijing", "CHINE"),
        ("shenzhen", "CHINE"),
        ("japon", "JAPON"),
        ("tokyo", "JAPON"),
        ("corée", "CORÉE DU SUD"),
        ("séoul", "CORÉE DU SUD"),
        ("allemagne", "ALLEMAGNE"),
        ("berlin", "ALLEMAGNE"),
        ("royaume-uni", "ROYAUME-UNI"),
        ("londres", "ROYAUME-UNI"),
        ("angleterre", "ROYAUME-UNI"),
        ("italie", "ITALIE"),
        ("rome", "ITALIE"),
        ("espagne", "ESPAGNE"),
        ("madrid", "ESPAGNE"),
        ("brésil", "BRÉSIL"),
        ("bresil", "BRÉSIL"),
        ("mexique", "MEXIQUE"),
        ("haïti", "HAÏTI"),
        ("haiti", "HAÏTI"),
        ("panama", "PANAMA"),
        ("inde", "INDE"),
        ("new delhi", "INDE"),
        ("israël", "ISRAËL"),
        ("israel", "ISRAËL"),
        ("gaza", "PROCHE-ORIENT"),
        ("liban", "LIBAN"),
        ("iran", "IRAN"),
        ("syrie", "SYRIE"),
        ("turquie", "TURQUIE"),
        ("australie", "AUSTRALIE"),
        ("sydney", "AUSTRALIE"),
        ("maroc", "MAROC"),
        ("algérie", "ALGÉRIE"),
        ("tunisie", "TUNISIE"),
        ("sénégal", "SÉNÉGAL"),
        ("afrique du sud", "AFRIQUE DU SUD"),
        ("cap-vert", "CAP-VERT"),
        ("myanmar", "MYANMAR"),
        ("bangladesh", "BANGLADESH"),
        ("philippines", "PHILIPPINES"),
        ("antarctique", "ANTARCTIQUE"),
    ];
    for (kw, label) in rules {
        if text.contains(kw) {
            return (*label).to_string();
        }
    }
    default_country.to_string()
}

/// Découpe un texte proprement en 2 lignes équilibrées sans répéter la même phrase.
pub fn split_news_two_lines(text: &str, max_len: usize) -> (String, String) {
    split_two_lines("", text, max_len)
}

/// Découpe une synthèse complète en 4 lignes maximum sans couper les mots.
pub fn wrap_news_4_lines(text: &str, max_len: usize) -> [String; 4] {
    let mut lines: [String; 4] = Default::default();
    let mut rest = text.trim();
    for (idx, line_slot) in lines.iter_mut().enumerate() {
        if rest.is_empty() {
            break;
        }
        if rest.chars().count() <= max_len {
            *line_slot = rest.to_string();
            break;
        }
        if idx == 3 {
            // 4e ligne : tronquer proprement avec "..."
            let limit = max_len.saturating_sub(3);
            let mut cut = 0;
            for (b_idx, ch) in rest.char_indices() {
                if rest[..b_idx].chars().count() > limit { break; }
                if ch == ' ' { cut = b_idx; }
            }
            let end = if cut > 12 { cut } else { rest.char_indices().nth(limit).map(|(b, _)| b).unwrap_or(rest.len()) };
            *line_slot = format!("{}...", rest[..end].trim());
            break;
        }
        let mut cut = 0;
        for (b_idx, ch) in rest.char_indices() {
            if rest[..b_idx].chars().count() > max_len { break; }
            if ch == ' ' { cut = b_idx; }
        }
        let end = if cut > 10 { cut } else { rest.char_indices().nth(max_len).map(|(b, _)| b).unwrap_or(rest.len()) };
        *line_slot = rest[..end].trim().to_string();
        rest = rest[end..].trim();
    }
    lines
}

pub fn parse_live_news_text(raw: &str) -> Vec<DailyNewsEntry> {
    let mut out = Vec::new();
    for (i, line) in raw.lines().enumerate() {
        let cols: Vec<&str> = line.splitn(3, '|').collect();
        let (country_raw, title, desc) = if cols.len() == 3 {
            (cols[0].trim(), cols[1].trim(), cols[2].trim())
        } else if cols.len() == 2 {
            ("", cols[0].trim(), cols[1].trim())
        } else {
            continue;
        };
        let title = title.replace("&#x27;", "'").replace("&nbsp;", " ");
        let desc = desc.replace("&#x27;", "'").replace("&nbsp;", " ");
        if title.is_empty() { continue; }
        let country = if country_raw.is_empty() {
            infer_country_label(&title, &desc, "MONDE")
        } else {
            country_raw.to_uppercase()
        };
        // Description très courte (1re phrase ou ~76 caractères max)
        let first_sentence = desc.split(". ").next().unwrap_or(&desc).trim();
        let short_src = if first_sentence.len() >= 20 { first_sentence } else { desc.as_str() };
        let summary = if short_src.chars().count() > 76 {
            let mut cut = 0;
            for (idx, ch) in short_src.char_indices() {
                if short_src[..idx].chars().count() >= 73 { break; }
                if ch == ' ' { cut = idx; }
            }
            let end = if cut > 16 { cut } else { short_src.char_indices().nth(73).map(|(idx, _)| idx).unwrap_or(short_src.len()) };
            format!("{}...", short_src[..end].trim())
        } else {
            short_src.to_string()
        };
        // Synthèse complète sur 4 lignes
        let detail = if desc.chars().count() < 110 {
            format!("{} — Dépêche internationale ({}) issue de l'édition du jour, sélectionnée pour le mode veille GAIA-TV.", desc, country)
        } else {
            desc
        };
        out.push(DailyNewsEntry {
            code: format!("LIVE-{:02}", i + 1),
            country,
            headline: title,
            summary,
            detail,
        });
    }
    out
}

pub fn load_daily_news_entries() -> (Vec<DailyNewsEntry>, bool) {
    #[cfg(target_os = "android")]
    if let Ok(raw) = std::fs::read_to_string(crate::paths::NEWS_LIVE_V2_PATH) {
        let parsed = parse_live_news_text(&raw);
        if !parsed.is_empty() {
            return (parsed, true);
        }
    }
    let fallback = CHALK_NEWS_45
        .iter()
        .map(|n| {
            let default_c = match n.continent {
                ContinentId::Africa => "AFRIQUE",
                ContinentId::Asia => "ASIE",
                ContinentId::Europe => "EUROPE",
                ContinentId::Americas => "AMÉRIQUES",
                ContinentId::Oceania => "OCÉANIE",
                ContinentId::Antarctica => "ANTARCTIQUE",
            };
            let country = infer_country_label(n.headline, n.summary, default_c);
            DailyNewsEntry {
                code: n.code.to_string(),
                country: country.clone(),
                headline: n.headline.to_string(),
                summary: n.summary.to_string(),
                detail: format!("{} {} — Zone {} · Synthèse hors-ligne GAIA-TV.", n.summary, n.detail, country),
            }
        })
        .collect();
    (fallback, false)
}

#[cfg(test)]
mod daily_news_tests {
    use super::*;

    #[test]
    fn test_parse_live_news_text() {
        let sample = "Sommet climatique à Québec|Les maires adoptent un plan de transition énergétique sur 10 ans avec financement fédéral et provincial.\nTech ARMv7|Optimisation GLSL sur PowerVR.";
        let items = parse_live_news_text(sample);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].code, "LIVE-01");
        assert!(items[0].detail.contains("financement"));
        assert_eq!(items[1].headline, "Tech ARMv7");
    }
}

// ============================================================================
// Source Fragment Shader GLSL ES 3.2 : Rebord en Bois Massif Sculpté & Ardoise
// 0-discard pour préserver l'accélération TBDR Early-Z PowerVR BXE-4-32
// ============================================================================

pub const CHALKBOARD_WOOD_FRAG_SRC: &str = r#"#version 300 es
precision mediump float;

in highp vec2 v_uv;
in highp vec3 v_world;

uniform mediump float u_time;
uniform mediump float u_quality_mode;   // 0.0 = Fluide, 1.0 = Détaillé
uniform mediump float u_night_mode;     // 0.0 = Jour,   1.0 = Nuit
uniform mediump float u_chalk_dust;
uniform mediump float u_wood_thickness; // Ex. 0.06 (fin) à 0.22 (épais), défaut ~0.13
uniform mediump vec3  u_wood_tint;      // Ex. vec3(0.42, 0.24, 0.11) pour chêne chaud

out vec4 frag_color;

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float value_noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

void main() {
    vec2 centered = v_uv * 2.0 - 1.0;
    float edge_dist = max(abs(centered.x), abs(centered.y));

    // 1. Surface d'ardoise sombre
    float slate_grain = value_noise(v_uv * 18.0 + v_world.xz * 0.25);
    float fine_dust = value_noise(v_uv * 64.0 + vec2(u_chalk_dust * 0.35, -u_chalk_dust * 0.2));
    vec3 slate_col = mix(vec3(0.05, 0.065, 0.08), vec3(0.095, 0.115, 0.138), slate_grain);
    slate_col = mix(slate_col, vec3(0.86, 0.88, 0.90), smoothstep(0.60, 0.92, fine_dust) * 0.07);

    if (u_quality_mode > 0.5) {
        float micro = smoothstep(0.65, 0.96, value_noise(v_uv * 105.0 + u_time * 0.03));
        slate_col += vec3(0.85, 0.87, 0.90) * micro * 0.03;
    }

    // 2. Épaisseur dynamique du rebord en bois (bornée entre 0.04 et 0.28)
    float thickness = clamp(u_wood_thickness, 0.04, 0.28);
    float inner_edge = 1.0 - thickness;

    // Position normalisée dans l'épaisseur du rebord (0.0 = bord intérieur, 1.0 = bord extérieur)
    float band_pos = clamp((edge_dist - inner_edge) / max(thickness, 0.001), 0.0, 1.0);
    float frame_mask = smoothstep(inner_edge - 0.015, inner_edge + 0.010, edge_dist);

    // Moulures sculptées le long de l'épaisseur du rebord
    float groove = smoothstep(0.08, 0.18, band_pos) * (1.0 - smoothstep(0.18, 0.32, band_pos));
    float carving = 0.5 + 0.5 * sin(band_pos * 18.0 + value_noise(v_uv * 14.0) * 3.0);
    float bevel = smoothstep(0.35, 0.72, band_pos) * (1.0 - smoothstep(0.82, 0.99, band_pos));

    // Veines de bois massif modulées par la teinte u_wood_tint
    vec2 wood_coord = vec2(v_uv.x * 10.0 + v_uv.y * 10.0, v_uv.y * 28.0 - v_uv.x * 28.0);
    float fiber = value_noise(wood_coord + vec2(value_noise(v_uv * 6.0) * 2.2, 0.0));
    vec3 tint = max(u_wood_tint, vec3(0.05));
    vec3 wood_dark = tint * 0.45;
    vec3 wood_warm = tint * 1.15;
    vec3 wood_col = mix(wood_dark, wood_warm, fiber);

    // Application des sculptures et du relief
    wood_col *= (1.0 - groove * 0.45);
    wood_col += tint * 0.35 * carving * 0.5;
    wood_col += tint * 0.45 * bevel * 0.6;

    // Ombre portée douce du rebord sur l'ardoise
    float inner_shadow = smoothstep(inner_edge - 0.04, inner_edge + 0.005, edge_dist) * (1.0 - frame_mask);
    slate_col *= (1.0 - inner_shadow * 0.35);

    vec3 final_col = mix(slate_col, wood_col, frame_mask);

    // Vignettage et adaptation au mode nuit
    float vig = clamp(1.0 - dot(centered, centered) * 0.24, 0.72, 1.0);
    vec3 night_tint = mix(vec3(1.0), vec3(0.74, 0.63, 0.54), clamp(u_night_mode, 0.0, 1.0));
    final_col *= vig * night_tint;

    frag_color = vec4(clamp(final_col, 0.0, 1.0), 1.0);
}
"#;

/// Liste blanche stricte d'hôtes RSS/Atom autorisés pour le flux optionnel (Lot 13.6).
pub const RSS_ALLOWED_HOSTS: &[&str] = &[
    "ici.radio-canada.ca",
    "feeds.bbci.co.uk",
    "www.lemonde.fr",
    "www.nasa.gov",
    "rss.cbc.ca",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RssHeadline {
    pub title: String,
    pub summary: String,
}

/// Vérifie qu'une URL RSS est en HTTPS et appartient à la liste blanche locale.
pub fn is_allowed_rss_url(url: &str) -> bool {
    let trimmed = url.trim();
    let Some(rest) = trimmed.strip_prefix("https://") else {
        return false;
    };
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    RSS_ALLOWED_HOSTS.iter().any(|&allowed| host == allowed)
}

fn strip_cdata_and_entities(raw: &str) -> String {
    let inner = raw
        .trim()
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
        .unwrap_or(raw.trim());
    inner
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .trim()
        .to_string()
}

fn extract_xml_tag(block: &str, tag: &str) -> Option<String> {
    let open_prefix = format!("<{}", tag);
    let close = format!("</{}>", tag);
    let start_tag = block.find(&open_prefix)?;
    let gt = block[start_tag..].find('>')? + start_tag + 1;
    let end_tag = block[gt..].find(&close)? + gt;
    Some(strip_cdata_and_entities(&block[gt..end_tag]))
}

/// Parse un flux RSS 2.0 (`<item>`) ou Atom (`<entry>`) en mémoire ; 0 dépendance externe (Lot 13.6).
pub fn parse_rss_or_atom(xml: &str, max_items: usize) -> Vec<RssHeadline> {
    let cap = max_items.clamp(1, 32);
    let mut out = Vec::new();
    for (open, close, desc_tag) in [
        ("<item", "</item>", "description"),
        ("<entry", "</entry>", "summary"),
    ] {
        let mut rest = xml;
        while let Some(pos) = rest.find(open) {
            let Some(end_rel) = rest[pos..].find(close) else {
                break;
            };
            let block = &rest[pos..pos + end_rel + close.len()];
            if let Some(title) = extract_xml_tag(block, "title") {
                if !title.is_empty() {
                    let summary = extract_xml_tag(block, desc_tag).unwrap_or_default();
                    out.push(RssHeadline { title, summary });
                    if out.len() >= cap {
                        return out;
                    }
                }
            }
            rest = &rest[pos + end_rel + close.len()..];
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}

/// Retourne les titres RSS s'ils sont valides, sinon repli automatique vers le corpus local `CHALK_NEWS_45`.
pub fn headlines_with_local_fallback(rss_xml: Option<&str>, max_items: usize) -> Vec<RssHeadline> {
    if let Some(xml) = rss_xml {
        let parsed = parse_rss_or_atom(xml, max_items);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    CHALK_NEWS_45
        .iter()
        .take(max_items.clamp(1, CHALK_NEWS_45.len()))
        .map(|it| RssHeadline {
            title: it.headline.to_string(),
            summary: it.summary.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod rss_tests {
    use super::*;

    #[test]
    fn rss_whitelist_and_parser_with_local_corpus_fallback() {
        assert!(is_allowed_rss_url("https://ici.radio-canada.ca/rss/4159"));
        assert!(is_allowed_rss_url("https://www.nasa.gov/rss/dyn/breaking_news.rss"));
        assert!(!is_allowed_rss_url("http://ici.radio-canada.ca/rss/4159"));
        assert!(!is_allowed_rss_url("https://evil.example.com/feed.xml"));

        let rss = r#"<rss><channel>
            <item><title><![CDATA[Québec & Science : Aurores boréales]]></title><description>Observation ce soir.</description></item>
            <item><title>Mission Artemis</title><description>Préparation lunaire.</description></item>
        </channel></rss>"#;
        let items = headlines_with_local_fallback(Some(rss), 5);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Québec & Science : Aurores boréales");
        assert_eq!(items[1].summary, "Préparation lunaire.");

        // Repli corpus local si RSS absent ou vide
        let fb = headlines_with_local_fallback(None, 3);
        assert_eq!(fb.len(), 3);
        assert_eq!(fb[0].title, CHALK_NEWS_45[0].headline);
    }

    #[test]
    fn parses_atom_entries_and_unescapes_html_entities() {
        let atom = r#"<feed><entry><title>Eau &amp; &quot;Énergie&quot;</title><summary>Détail &lt;ok&gt;</summary></entry></feed>"#;
        let items = parse_rss_or_atom(atom, 4);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Eau & \"Énergie\"");
        assert_eq!(items[0].summary, "Détail <ok>");
    }

    #[test]
    fn chalkboard_screensaver_navigation_and_back_flow() {
        let mut st = ChalkboardScreensaverState::default();
        st.open();
        assert!(st.active);
        let first_continent = st.current_item().continent;
        st.jump_continent(1);
        assert_ne!(st.current_item().continent, first_continent);
        st.toggle_detail();
        assert!(st.detail_open);
        assert!(st.sync_hud_lines());
        assert!(st.top_line_cache.contains("[CRAIE-FICHE]"));
        assert!(st.handle_back());
        assert!(!st.detail_open && st.active);
        assert!(st.handle_back());
        assert!(!st.active);
    }
}


