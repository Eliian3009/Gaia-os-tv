//! GAIA-TV OS — Navigateur DLNA / UPnP LAN natif à la télécommande D-Pad (`src/dlna_tv.rs`, Lot 15.2).
//! Découvre les serveurs média (Jellyfin, Plex, Kodi, NAS) via SSDP et parcourt leurs dossiers
//! avec fil d'Ariane en arrière-plan sans bloquer la boucle de rendu 60 FPS.

use gaia_companion::dlna_browse::{self, DlnaMediaItem};
use gaia_companion::upnp_dlna::{self, DlnaServer};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DlnaMode {
    Servers,
    Browse {
        server_title: String,
        desc_url: String,
        /// Pile fil d'Ariane `(object_id, title)`, commence à `("0", server_title)`.
        stack: Vec<(String, String)>,
    },
}

#[derive(Clone, Debug)]
pub struct DlnaBrowserState {
    pub mode: DlnaMode,
    pub servers: Vec<DlnaServer>,
    pub items: Vec<DlnaMediaItem>,
    pub loading: bool,
    pub status_msg: String,
    pub generation: u64,
}

impl Default for DlnaBrowserState {
    fn default() -> Self {
        Self {
            mode: DlnaMode::Servers,
            servers: Vec::new(),
            items: Vec::new(),
            loading: false,
            status_msg: "Prêt à scanner le réseau LAN".to_string(),
            generation: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DlnaActivateResult {
    Refreshing,
    EnteredFolder,
    PlayMedia { title: String, url: String },
    Noop,
}

#[derive(Clone, Debug)]
pub struct DlnaUiEntry {
    pub title: String,
    pub subtitle: String,
    pub badge: &'static str,
    pub is_folder: bool,
    pub is_action: bool,
}

#[derive(Clone, Debug)]
pub struct DlnaViewSnapshot {
    pub breadcrumb: String,
    pub loading: bool,
    pub status_msg: String,
    pub entries: Vec<DlnaUiEntry>,
}

static STATE: OnceLock<Mutex<DlnaBrowserState>> = OnceLock::new();

fn global_state() -> &'static Mutex<DlnaBrowserState> {
    STATE.get_or_init(|| Mutex::new(DlnaBrowserState::default()))
}

fn spawn_server_scan(gen: u64) {
    let _ = std::thread::Builder::new()
        .name("gaia-dlna-scan".into())
        .stack_size(128 * 1024)
        .spawn(move || {
            let found = upnp_dlna::discover_media_servers(900);
            let mut st = global_state().lock().unwrap_or_else(|e| e.into_inner());
            if st.generation != gen {
                return;
            }
            st.loading = false;
            if found.is_empty() {
                st.status_msg = "Aucun serveur DLNA détecté · OK pour rescanner".to_string();
            } else {
                st.status_msg = format!("{} serveur(s) média LAN détecté(s)", found.len());
            }
            st.servers = found;
        });
}

fn spawn_browse_fetch(gen: u64, desc_url: String, object_id: String) {
    let _ = std::thread::Builder::new()
        .name("gaia-dlna-browse".into())
        .stack_size(128 * 1024)
        .spawn(move || {
            let res = dlna_browse::browse_lan_http(&desc_url, &object_id);
            let mut st = global_state().lock().unwrap_or_else(|e| e.into_inner());
            if st.generation != gen {
                return;
            }
            st.loading = false;
            match res {
                Ok(list) => {
                    if list.is_empty() {
                        st.status_msg = "Dossier vide · OK pour actualiser".to_string();
                    } else {
                        st.status_msg = format!("{} élément(s)", list.len());
                    }
                    st.items = list;
                }
                Err(err) => {
                    st.items.clear();
                    st.status_msg = format!("Erreur DLNA : {}", err.chars().take(48).collect::<String>());
                }
            }
        });
}

/// Ouvre le navigateur DLNA et lance immédiatement un scan SSDP en arrière-plan.
pub fn open_and_scan() {
    let gen = {
        let mut st = global_state().lock().unwrap_or_else(|e| e.into_inner());
        st.generation = st.generation.wrapping_add(1);
        if matches!(st.mode, DlnaMode::Servers) || st.servers.is_empty() {
            st.mode = DlnaMode::Servers;
            st.items.clear();
        }
        st.loading = true;
        st.status_msg = "Recherche des serveurs DLNA sur le LAN...".to_string();
        st.generation
    };
    spawn_server_scan(gen);
}

/// Retourne le nombre d'éléments navigables au D-Pad (au moins 1 carte action si vide).
pub fn item_count() -> usize {
    let st = global_state().lock().unwrap_or_else(|e| e.into_inner());
    match st.mode {
        DlnaMode::Servers => st.servers.len().max(1),
        DlnaMode::Browse { .. } => st.items.len().max(1),
    }
}

enum DlnaJob {
    Scan(u64),
    Browse {
        gen: u64,
        desc_url: String,
        object_id: String,
    },
}

fn activate_on_state(st: &mut DlnaBrowserState, idx: usize) -> (DlnaActivateResult, Option<DlnaJob>) {
    match &mut st.mode {
        DlnaMode::Servers => {
            if st.servers.is_empty() {
                st.generation = st.generation.wrapping_add(1);
                st.loading = true;
                st.status_msg = "Recherche des serveurs DLNA sur le LAN...".to_string();
                return (DlnaActivateResult::Refreshing, Some(DlnaJob::Scan(st.generation)));
            }
            let Some(srv) = st.servers.get(idx).cloned() else {
                return (DlnaActivateResult::Noop, None);
            };
            let title = clean_server_title(&srv.server);
            let desc_url = srv.location.clone();
            st.generation = st.generation.wrapping_add(1);
            st.mode = DlnaMode::Browse {
                server_title: title.clone(),
                desc_url: desc_url.clone(),
                stack: vec![("0".to_string(), title)],
            };
            st.items.clear();
            st.loading = true;
            st.status_msg = "Chargement du catalogue...".to_string();
            (
                DlnaActivateResult::EnteredFolder,
                Some(DlnaJob::Browse {
                    gen: st.generation,
                    desc_url,
                    object_id: "0".to_string(),
                }),
            )
        }
        DlnaMode::Browse { desc_url, stack, .. } => {
            if st.items.is_empty() {
                let obj_id = stack.last().map(|(id, _)| id.clone()).unwrap_or_else(|| "0".to_string());
                let url = desc_url.clone();
                st.generation = st.generation.wrapping_add(1);
                st.loading = true;
                st.status_msg = "Actualisation du dossier...".to_string();
                return (
                    DlnaActivateResult::Refreshing,
                    Some(DlnaJob::Browse {
                        gen: st.generation,
                        desc_url: url,
                        object_id: obj_id,
                    }),
                );
            }
            let Some(item) = st.items.get(idx).cloned() else {
                return (DlnaActivateResult::Noop, None);
            };
            if item.is_container {
                let next_id = item.url.clone();
                let url = desc_url.clone();
                stack.push((next_id.clone(), item.title));
                st.items.clear();
                st.generation = st.generation.wrapping_add(1);
                st.loading = true;
                st.status_msg = "Ouverture du dossier...".to_string();
                (
                    DlnaActivateResult::EnteredFolder,
                    Some(DlnaJob::Browse {
                        gen: st.generation,
                        desc_url: url,
                        object_id: next_id,
                    }),
                )
            } else if item.url.starts_with("http://") || item.url.starts_with("https://") {
                (
                    DlnaActivateResult::PlayMedia {
                        title: item.title,
                        url: item.url,
                    },
                    None,
                )
            } else {
                (DlnaActivateResult::Noop, None)
            }
        }
    }
}

/// Active la carte sélectionnée (scan, entrée dans serveur/dossier ou lecture média).
pub fn activate_index(idx: usize) -> DlnaActivateResult {
    let (res, job) = {
        let mut st = global_state().lock().unwrap_or_else(|e| e.into_inner());
        activate_on_state(&mut st, idx)
    };
    if let Some(j) = job {
        match j {
            DlnaJob::Scan(gen) => spawn_server_scan(gen),
            DlnaJob::Browse { gen, desc_url, object_id } => spawn_browse_fetch(gen, desc_url, object_id),
        }
    }
    res
}

fn back_on_state(st: &mut DlnaBrowserState) -> (bool, Option<(u64, String, String)>) {
    match &mut st.mode {
        DlnaMode::Servers => (false, None),
        DlnaMode::Browse { desc_url, stack, .. } => {
            if stack.len() > 1 {
                stack.pop();
                let obj_id = stack.last().map(|(id, _)| id.clone()).unwrap_or_else(|| "0".to_string());
                let url = desc_url.clone();
                st.items.clear();
                st.generation = st.generation.wrapping_add(1);
                st.loading = true;
                st.status_msg = "Retour au dossier parent...".to_string();
                (true, Some((st.generation, url, obj_id)))
            } else {
                st.mode = DlnaMode::Servers;
                st.items.clear();
                st.loading = false;
                st.generation = st.generation.wrapping_add(1);
                st.status_msg = format!("{} serveur(s) média LAN", st.servers.len());
                (true, None)
            }
        }
    }
}

/// Remonte d'un niveau dans le fil d'Ariane DLNA.
/// Retourne `true` si la modale doit rester ouverte, `false` s'il faut la fermer.
pub fn navigate_back() -> bool {
    let (handled, job) = {
        let mut st = global_state().lock().unwrap_or_else(|e| e.into_inner());
        back_on_state(&mut st)
    };
    if let Some((gen, desc_url, obj_id)) = job {
        spawn_browse_fetch(gen, desc_url, obj_id);
    }
    handled
}

fn clean_server_title(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "Serveur DLNA".to_string();
    }
    if let Some(last) = trimmed.split_whitespace().last() {
        if last.len() >= 3 && !last.starts_with("UPnP") {
            return last.chars().take(28).collect();
        }
    }
    trimmed.chars().take(28).collect()
}

/// Retourne un instantané prêt à afficher pour `panel_details::render_dlna_browser_detail`.
pub fn snapshot() -> DlnaViewSnapshot {
    let st = global_state().lock().unwrap_or_else(|e| e.into_inner());
    match &st.mode {
        DlnaMode::Servers => {
            let entries = if st.servers.is_empty() {
                vec![DlnaUiEntry {
                    title: if st.loading {
                        "Scan du réseau en cours...".to_string()
                    } else {
                        "Scanner le réseau LAN".to_string()
                    },
                    subtitle: "Jellyfin · Plex · Kodi · NAS".to_string(),
                    badge: "SCAN",
                    is_folder: false,
                    is_action: true,
                }]
            } else {
                st.servers
                    .iter()
                    .map(|s| DlnaUiEntry {
                        title: clean_server_title(&s.server),
                        subtitle: s.location.chars().take(36).collect(),
                        badge: "SERVEUR",
                        is_folder: true,
                        is_action: false,
                    })
                    .collect()
            };
            DlnaViewSnapshot {
                breadcrumb: "Serveurs LAN".to_string(),
                loading: st.loading,
                status_msg: st.status_msg.clone(),
                entries,
            }
        }
        DlnaMode::Browse { stack, .. } => {
            let crumb = stack
                .iter()
                .map(|(_, t)| t.as_str())
                .collect::<Vec<_>>()
                .join(" / ");
            let entries = if st.items.is_empty() {
                vec![DlnaUiEntry {
                    title: if st.loading {
                        "Chargement...".to_string()
                    } else {
                        "Actualiser ce dossier".to_string()
                    },
                    subtitle: st.status_msg.clone(),
                    badge: "SCAN",
                    is_folder: false,
                    is_action: true,
                }]
            } else {
                st.items
                    .iter()
                    .map(|it| DlnaUiEntry {
                        title: it.title.clone(),
                        subtitle: if it.is_container {
                            "Ouvrir le dossier".to_string()
                        } else {
                            "Lire le média".to_string()
                        },
                        badge: if it.is_container { "DOSSIER" } else { "MÉDIA" },
                        is_folder: it.is_container,
                        is_action: false,
                    })
                    .collect()
            };
            DlnaViewSnapshot {
                breadcrumb: crumb,
                loading: st.loading,
                status_msg: st.status_msg.clone(),
                entries,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_state_requests_rescan_and_out_of_bounds_is_noop() {
        let mut st = DlnaBrowserState::default();
        let (res, job) = activate_on_state(&mut st, 0);
        assert_eq!(res, DlnaActivateResult::Refreshing);
        assert!(job.is_some());
        assert!(!back_on_state(&mut st).0);

        // Serveur présent, index hors bornes
        st.servers.push(DlnaServer {
            location: "http://192.168.2.50:8096/dlna/desc.xml".to_string(),
            server: "Linux/6.1 UPnP/1.0 Jellyfin/10.9".to_string(),
            usn: "uuid:1".to_string(),
        });
        assert_eq!(activate_on_state(&mut st, 99).0, DlnaActivateResult::Noop);
    }

    #[test]
    fn navigates_server_folder_subfolder_play_and_back_stack() {
        let mut st = DlnaBrowserState::default();
        st.servers.push(DlnaServer {
            location: "http://192.168.2.50:8096/dlna/desc.xml".to_string(),
            server: "Linux/6.1 UPnP/1.0 Jellyfin/10.9".to_string(),
            usn: "uuid:1".to_string(),
        });

        // Entrer dans le serveur
        let (r1, j1) = activate_on_state(&mut st, 0);
        assert_eq!(r1, DlnaActivateResult::EnteredFolder);
        assert!(matches!(j1, Some(DlnaJob::Browse { ref object_id, .. }) if object_id == "0"));

        // Injecter un dossier + un média
        st.items = vec![
            DlnaMediaItem {
                title: "Films".to_string(),
                url: "0$1".to_string(),
                is_container: true,
            },
            DlnaMediaItem {
                title: "Demo.mp4".to_string(),
                url: "http://192.168.2.50:8096/demo.mp4".to_string(),
                is_container: false,
            },
        ];

        // Lecture directe d'un média
        let (r_play, j_play) = activate_on_state(&mut st, 1);
        assert_eq!(
            r_play,
            DlnaActivateResult::PlayMedia {
                title: "Demo.mp4".to_string(),
                url: "http://192.168.2.50:8096/demo.mp4".to_string(),
            }
        );
        assert!(j_play.is_none());

        // Entrer dans le sous-dossier "Films"
        let (r_dir, j_dir) = activate_on_state(&mut st, 0);
        assert_eq!(r_dir, DlnaActivateResult::EnteredFolder);
        assert!(matches!(j_dir, Some(DlnaJob::Browse { ref object_id, .. }) if object_id == "0$1"));

        // Retour -> revient à la racine serveur ("0")
        let (b1, bj1) = back_on_state(&mut st);
        assert!(b1);
        assert!(matches!(bj1, Some((_, _, ref oid)) if oid == "0"));

        // Retour -> revient à la liste des serveurs
        let (b2, bj2) = back_on_state(&mut st);
        assert!(b2);
        assert!(bj2.is_none());
        assert_eq!(st.mode, DlnaMode::Servers);

        // Retour depuis serveurs -> ferme la modale
        assert!(!back_on_state(&mut st).0);
    }
}
