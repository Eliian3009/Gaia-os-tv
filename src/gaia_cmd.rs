//! GAIA-TV OS — Protocole IPC Rust → Java versionné (`src/gaia_cmd.rs`, Lot 10.5)
//! Les constantes de préfixes et commandes exactes sont générées par `build.rs`
//! simultanément pour Rust (`$OUT_DIR/gaia_cmd_gen.rs`) et Java (`GaiaCmd.java`).

include!(concat!(env!("OUT_DIR"), "/gaia_cmd_gen.rs"));

/// Vérifie qu'une commande brute correspond à un préfixe ou une commande exacte déclarée du protocole.
pub fn is_valid_java_cmd(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    if ALL_EXACT.contains(&trimmed) {
        return true;
    }
    ALL_PREFIXES.iter().any(|p| trimmed.starts_with(p))
}

/// Formate une commande à préfixe typé (`PREFIX_*` + argument).
#[inline]
pub fn format_prefixed(prefix: &'static str, payload: &str) -> String {
    debug_assert!(ALL_PREFIXES.contains(&prefix), "Undeclared IPC prefix: {}", prefix);
    let mut out = String::with_capacity(prefix.len() + payload.len());
    out.push_str(prefix);
    out.push_str(payload);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_protocol_validates_all_declared_commands_and_rejects_unknown() {
        assert_eq!(GAIA_CMD_PROTOCOL_VERSION, 1);
        for &exact in ALL_EXACT {
            assert!(is_valid_java_cmd(exact), "Exact cmd rejected: {}", exact);
        }
        for &prefix in ALL_PREFIXES {
            let sample = format_prefixed(prefix, "test_arg");
            assert!(is_valid_java_cmd(&sample), "Prefixed cmd rejected: {}", sample);
        }
        assert!(!is_valid_java_cmd(""));
        assert!(!is_valid_java_cmd("UNDECLARED_CMD:foo"));
    }
}
