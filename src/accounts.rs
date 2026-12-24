//! GAIA-TV OS — Gestionnaire Multi-Comptes (Calendriers ICS / Google / Courriels).
//! Permet de connecter plusieurs comptes (Perso, Travail, Famille) sans exposer les secrets sur l'API.

use std::sync::{Mutex, OnceLock};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AccountKind {
    GoogleCalendar,
    IcsFeed,
    EmailImap,
}

impl AccountKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GoogleCalendar => "google_cal",
            Self::IcsFeed => "ics_feed",
            Self::EmailImap => "email",
        }
    }
    #[allow(clippy::should_implement_trait)] // Justification: méthode from_str dédiée retournant Self (API historique sans Err)
    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "ics" | "ics_feed" => Self::IcsFeed,
            "email" | "imap" => Self::EmailImap,
            _ => Self::GoogleCalendar,
        }
    }
}

#[derive(Clone, Debug)]
pub struct AccountEntry {
    pub id: u32,
    pub label: String,
    pub email: String,
    pub kind: AccountKind,
    pub url_or_host: String,
    pub enabled: bool,
}

static ACCOUNTS: OnceLock<Mutex<Vec<AccountEntry>>> = OnceLock::new();

fn accounts_path() -> &'static str {
    if cfg!(target_os = "android") {
        crate::paths::ACCOUNTS_PATH
    } else {
        "accounts.txt"
    }
}

fn parse_accounts(raw: &str) -> Vec<AccountEntry> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let p: Vec<&str> = line.split('|').collect();
        if p.len() >= 6 {
            if let Ok(id) = p[0].trim().parse::<u32>() {
                out.push(AccountEntry {
                    id,
                    label: p[1].trim().to_string(),
                    email: p[2].trim().to_string(),
                    kind: AccountKind::from_str(p[3]),
                    url_or_host: p[4].trim().to_string(),
                    enabled: p[5].trim() == "1",
                });
            }
        }
    }
    out
}

fn serialize_accounts(list: &[AccountEntry]) -> String {
    list.iter()
        .map(|a| {
            format!(
                "{}|{}|{}|{}|{}|{}",
                a.id,
                a.label.replace(['|', '\n', '\r'], " "),
                a.email.replace(['|', '\n', '\r'], " "),
                a.kind.as_str(),
                a.url_or_host.replace(['|', '\n', '\r'], ""),
                if a.enabled { 1 } else { 0 }
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn with_accounts<R>(f: impl FnOnce(&mut Vec<AccountEntry>) -> R) -> R {
    let lock = ACCOUNTS.get_or_init(|| {
        let loaded = std::fs::read_to_string(accounts_path())
            .map(|s| parse_accounts(&s))
            .unwrap_or_default();
        Mutex::new(loaded)
    });
    let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut g)
}

pub fn add_account(label: &str, email: &str, kind: AccountKind, url_or_host: &str) -> Result<u32, &'static str> {
    let clean_email = email.trim();
    if clean_email.is_empty() || !clean_email.contains('@') {
        return Err("Adresse courriel invalide");
    }
    let clean_url = url_or_host.trim();
    if kind == AccountKind::IcsFeed && !(clean_url.starts_with("http://") || clean_url.starts_with("https://")) {
        return Err("URL .ics http(s):// requise");
    }
    with_accounts(|list| {
        if list.len() >= 8 {
            return Err("Maximum 8 comptes atteint");
        }
        let next_id = list.iter().map(|a| a.id).max().unwrap_or(0) + 1;
        list.push(AccountEntry {
            id: next_id,
            label: if label.trim().is_empty() { "Compte".to_string() } else { label.trim().chars().take(20).collect() },
            email: clean_email.chars().take(48).collect(),
            kind,
            url_or_host: clean_url.chars().take(256).collect(),
            enabled: true,
        });
        let _ = std::fs::write(accounts_path(), serialize_accounts(list));
        Ok(next_id)
    })
}

pub fn remove_account(id: u32) -> bool {
    with_accounts(|list| {
        let before = list.len();
        list.retain(|a| a.id != id);
        if list.len() != before {
            let _ = std::fs::write(accounts_path(), serialize_accounts(list));
            true
        } else {
            false
        }
    })
}

pub fn summary_label() -> String {
    with_accounts(|list| {
        let active: Vec<&AccountEntry> = list.iter().filter(|a| a.enabled).collect();
        match active.len() {
            0 => {
                let mail = crate::city_config::get().email().trim().to_string();
                if mail.is_empty() || mail == crate::city_config::DEFAULT_EMAIL {
                    "Agenda local".to_string()
                } else {
                    mail
                }
            }
            1 => active[0].email.clone(),
            n => format!("{} ({} comptes)", active[0].email, n),
        }
    })
}

/// Masque la partie sensible des URLs (ex. tokens secrets dans les liens iCal privés).
fn mask_url(url: &str) -> String {
    if url.is_empty() { return String::new(); }
    if let Some(idx) = url.find("://") {
        let rest = &url[idx + 3..];
        let host = rest.split('/').next().unwrap_or("");
        return format!("{}://{}/***", &url[..idx], host);
    }
    "***".to_string()
}

pub fn accounts_json() -> String {
    with_accounts(|list| {
        let items: Vec<String> = list
            .iter()
            .map(|a| {
                format!(
                    "{{\"id\":{},\"label\":\"{}\",\"email\":\"{}\",\"kind\":\"{}\",\"source\":\"{}\",\"enabled\":{}}}",
                    a.id,
                    a.label.replace('"', "'"),
                    a.email.replace('"', "'"),
                    a.kind.as_str(),
                    mask_url(&a.url_or_host).replace('"', "'"),
                    a.enabled
                )
            })
            .collect();
        format!("[{}]", items.join(","))
    })
}

/// Parseur minimal iCalendar (`BEGIN:VEVENT` ... `END:VEVENT`) vers `(date_fr, heure, titre, lieu)`.
pub fn parse_ics_events(ics: &str, account_label: &str) -> Vec<(String, String, String, String)> {
    let mut events = Vec::new();
    let mut in_ev = false;
    let mut dtstart = String::new();
    let mut summary = String::new();
    let mut location = String::new();

    for raw_line in ics.lines() {
        let line = raw_line.trim();
        if line == "BEGIN:VEVENT" {
            in_ev = true;
            dtstart.clear();
            summary.clear();
            location.clear();
        } else if line == "END:VEVENT" {
            if in_ev && !summary.is_empty() && dtstart.len() >= 8 {
                let d_part = &dtstart[..8];
                if let (Ok(m), Ok(d)) = (d_part[4..6].parse::<u32>(), d_part[6..8].parse::<u32>()) {
                    let m_str = match m {
                        1 => "Jan", 2 => "Fév", 3 => "Mar", 4 => "Avr",
                        5 => "Mai", 6 => "Juin", 7 => "Juil", 8 => "Aoû",
                        9 => "Sep", 10 => "Oct", 11 => "Nov", _ => "Déc",
                    };
                    let date_lbl = format!("{:02} {}", d, m_str);
                    let time_lbl = if let Some(tpos) = dtstart.find('T') {
                        let ts = &dtstart[tpos + 1..];
                        if ts.len() >= 4 { format!("{}:{}", &ts[..2], &ts[2..4]) } else { String::new() }
                    } else {
                        String::new()
                    };
                    let loc = if location.is_empty() { account_label.to_string() } else { location.clone() };
                    events.push((date_lbl, time_lbl, summary.clone(), loc));
                }
            }
            in_ev = false;
        } else if in_ev {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.split(';').next().unwrap_or("").trim();
                match key {
                    "DTSTART" => dtstart = v.trim().to_string(),
                    "SUMMARY" => summary = v.trim().replace("\\,", ",").chars().take(48).collect(),
                    "LOCATION" => location = v.trim().replace("\\,", ",").chars().take(36).collect(),
                    _ => {}
                }
            }
        }
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_ics_events() {
        let sample = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20261215T143000Z\nSUMMARY:Réunion GAIA\nLOCATION:Salon\nEND:VEVENT\nEND:VCALENDAR";
        let evs = parse_ics_events(sample, "Perso");
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].0, "15 Déc");
        assert_eq!(evs[0].1, "14:30");
        assert_eq!(evs[0].2, "Réunion GAIA");
        assert_eq!(evs[0].3, "Salon");
    }

    #[test]
    fn test_mask_url_hides_secret_token() {
        let masked = mask_url("https://calendar.google.com/calendar/ical/secret-token-123/basic.ics");
        assert_eq!(masked, "https://calendar.google.com/***");
        assert!(!masked.contains("secret-token"));
    }

    #[test]
    fn summary_label_hides_default_placeholder_email() {
        let lbl = summary_label();
        assert_ne!(lbl, crate::city_config::DEFAULT_EMAIL);
    }
}
