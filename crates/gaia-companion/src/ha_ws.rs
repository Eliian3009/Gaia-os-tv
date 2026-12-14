//! GAIA-TV OS — Home Assistant WebSocket bidirectionnel & garde RTSP PiP LAN (Lots 18.2 & 18.3)

/// Messages sortants conformes à l'API WebSocket Home Assistant.
pub fn build_ha_auth_msg(token: &str) -> String {
    format!(
        "{{\"type\":\"auth\",\"access_token\":\"{}\"}}",
        token.replace('"', "")
    )
}

pub fn build_ha_subscribe_events_msg(id: u32) -> String {
    format!(
        "{{\"id\":{},\"type\":\"subscribe_events\",\"event_type\":\"state_changed\"}}",
        id
    )
}

pub fn build_ha_call_service_msg(id: u32, domain: &str, service: &str, entity_id: &str) -> String {
    format!(
        "{{\"id\":{},\"type\":\"call_service\",\"domain\":\"{}\",\"service\":\"{}\",\"service_data\":{{\"entity_id\":\"{}\"}}}}",
        id,
        domain.replace('"', ""),
        service.replace('"', ""),
        entity_id.replace('"', "")
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HaStateChange {
    pub entity_id: String,
    pub new_state: String,
}

fn find_json_field(s: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\":\"", key);
    let pos = s.find(&pat)? + pat.len();
    let end = s[pos..].find('"')?;
    Some(s[pos..pos + end].to_string())
}

/// Parse un événement WebSocket Home Assistant `state_changed`.
pub fn parse_ha_state_changed(msg_json: &str) -> Option<HaStateChange> {
    if !msg_json.contains("\"state_changed\"") {
        return None;
    }
    let entity_id = find_json_field(msg_json, "entity_id")?;
    let new_sec = msg_json.find("\"new_state\"").map(|i| &msg_json[i..])?;
    let new_state = find_json_field(new_sec, "state")?;
    Some(HaStateChange {
        entity_id,
        new_state,
    })
}

/// Vérifie qu'une URL de caméra PiP est bien `rtsp://` ou `rtsps://` sur une IP LAN RFC 1918 (anti-SSRF, Lot 18.3).
pub fn is_safe_lan_rtsp_url(url: &str) -> bool {
    let t = url.trim();
    let rest = if let Some(r) = t.strip_prefix("rtsp://") {
        r
    } else if let Some(r) = t.strip_prefix("rtsps://") {
        r
    } else {
        return false;
    };
    let host_port = rest.split('/').next().unwrap_or("");
    let without_creds = host_port.rsplit('@').next().unwrap_or("");
    let host = without_creds.split(':').next().unwrap_or("");
    let Ok(ip) = host.parse::<std::net::Ipv4Addr>() else {
        return host.ends_with(".local");
    };
    let o = ip.octets();
    o[0] == 10 || (o[0] == 192 && o[1] == 168) || (o[0] == 172 && (16..=31).contains(&o[1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_parses_home_assistant_ws_events() {
        assert!(build_ha_auth_msg("tok123").contains("\"access_token\":\"tok123\""));
        assert!(build_ha_subscribe_events_msg(1).contains("\"state_changed\""));
        let svc = build_ha_call_service_msg(2, "light", "toggle", "light.salon");
        assert!(svc.contains("\"entity_id\":\"light.salon\""));

        let ev = r#"{"type":"event","event":{"event_type":"state_changed","data":{"entity_id":"light.salon","new_state":{"state":"on"}}}}"#;
        let parsed = parse_ha_state_changed(ev).expect("state_changed parsed");
        assert_eq!(parsed.entity_id, "light.salon");
        assert_eq!(parsed.new_state, "on");
    }

    #[test]
    fn rtsp_guard_allows_only_lan_cameras() {
        assert!(is_safe_lan_rtsp_url("rtsp://cam:pass@192.168.2.40:554/stream1"));
        assert!(is_safe_lan_rtsp_url("rtsp://10.0.0.15/live"));
        assert!(is_safe_lan_rtsp_url("rtsps://doorbell.local/h264"));
        assert!(!is_safe_lan_rtsp_url("rtsp://8.8.8.8/stream"));
        assert!(!is_safe_lan_rtsp_url("http://192.168.2.40/stream"));
    }
}
