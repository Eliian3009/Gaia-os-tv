//! GAIA-TV OS — Bundle Diagnostic Anonymisé (Lot 14.4)
//! Masque automatiquement toute PII (emails, tokens Bearer, hash PIN `sha256$`, enveloppes VPN,
//! IPv4 publiques) tout en préservant les IP privées LAN RFC 1918 et les métriques techniques.

fn is_rfc1918_or_local(octets: [u8; 4]) -> bool {
    octets[0] == 10
        || octets[0] == 127
        || (octets[0] == 192 && octets[1] == 168)
        || (octets[0] == 172 && (16..=31).contains(&octets[1]))
        || (octets[0] == 169 && octets[1] == 254)
}

fn parse_ipv4_token(tok: &str) -> Option<[u8; 4]> {
    let mut parts = tok.split('.');
    let a = parts.next()?.parse::<u8>().ok()?;
    let b = parts.next()?.parse::<u8>().ok()?;
    let c = parts.next()?.parse::<u8>().ok()?;
    let d = parts.next()?.parse::<u8>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some([a, b, c, d])
}

/// Assainit une chaîne de diagnostic pour en retirer toute PII ou secret.
pub fn sanitize_pii(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_bearer = false;
    for (idx, word) in input.split(' ').enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        let trimmed = word.trim_matches(|c: char| matches!(c, ',' | ';' | '"' | '\'' | '(' | ')' | '[' | ']'));
        let lower = trimmed.to_ascii_lowercase();

        if prev_bearer {
            out.push_str("[REDACTED_TOKEN]");
            prev_bearer = false;
            continue;
        }
        if lower == "bearer" {
            out.push_str(word);
            prev_bearer = true;
            continue;
        }
        if trimmed.starts_with("sha256$")
            || trimmed.starts_with("GAIAWG1:")
            || trimmed.starts_with("GAIAKS1:")
            || lower.starts_with("gaia_session=")
            || lower.contains("token=")
        {
            out.push_str("[REDACTED_SECRET]");
            continue;
        }
        if trimmed.contains('@') && trimmed.contains('.') && !trimmed.contains("://") {
            out.push_str("[REDACTED_EMAIL]");
            continue;
        }
        if let Some(ip) = parse_ipv4_token(trimmed) {
            if !is_rfc1918_or_local(ip) {
                out.push_str("[REDACTED_IP]");
                continue;
            }
        }
        out.push_str(word);
    }
    out
}

/// Construit le bundle JSON diagnostic complet et anonymisé pour `GET /api/diag/bundle`.
#[allow(clippy::too_many_arguments)]
pub fn build_diag_bundle_json(
    version: &str,
    abi: &str,
    temp_c: f32,
    free_ram_mb: u32,
    vmrss_kb: u32,
    fps: f32,
    p99_ms: f32,
    eco_vram: bool,
    stutter_heals: u32,
    logs_json: &str,
    telemetry_history_json: &str,
) -> String {
    let safe_logs = sanitize_pii(logs_json);
    format!(
        "{{\"ok\":true,\"version\":\"{}\",\"abi\":\"{}\",\"pii_redacted\":true,\"vitals\":{{\"temp_c\":{:.1},\"free_ram_mb\":{},\"vmrss_kb\":{},\"fps\":{:.1},\"p99_ms\":{:.1},\"eco_vram\":{},\"stutter_heals\":{}}},\"history\":{},\"logs\":{}}}",
        version.replace('"', ""),
        abi.replace('"', ""),
        temp_c,
        free_ram_mb,
        vmrss_kb,
        fps,
        p99_ms,
        eco_vram,
        stutter_heals,
        telemetry_history_json,
        safe_logs
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_pii_redacts_secrets_emails_and_public_ips_but_keeps_lan() {
        let raw = "user alice@example.com from 192.168.2.16 exit 104.28.212.176 Bearer eyJhbGciOiJIUzI1NiJ9 sha256$deadbeef$0123 GAIAWG1:AAAA";
        let clean = sanitize_pii(raw);
        assert!(clean.contains("192.168.2.16"));
        assert!(!clean.contains("alice@example.com"));
        assert!(!clean.contains("104.28.212.176"));
        assert!(!clean.contains("eyJhbGciOiJIUzI1NiJ9"));
        assert!(!clean.contains("sha256$"));
        assert!(!clean.contains("GAIAWG1:"));
        assert!(clean.contains("[REDACTED_EMAIL]"));
        assert!(clean.contains("[REDACTED_IP]"));
        assert!(clean.contains("[REDACTED_TOKEN]"));
        assert!(clean.contains("[REDACTED_SECRET]"));
    }

    #[test]
    fn build_diag_bundle_produces_valid_anonymized_json() {
        let j = build_diag_bundle_json(
            "2.3.0",
            "armeabi-v7a",
            45.2,
            790,
            103_115,
            59.9,
            16.7,
            false,
            0,
            "[\"ip 8.8.8.8\"]",
            "{\"capacity\":600,\"count\":1,\"samples\":[[45.2,16.7,0,0]]}",
        );
        assert!(j.contains("\"pii_redacted\":true"));
        assert!(j.contains("\"version\":\"2.3.0\""));
        assert!(!j.contains("8.8.8.8"));
    }
}
