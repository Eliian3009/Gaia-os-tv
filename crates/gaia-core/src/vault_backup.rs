//! GAIA-TV OS — Sauvegarde / Restauration Chiffrée Authentifiée (`GAIAVAULT1:`, Lot 20.3)
//! Chiffrement par flux SHA-256 CTR + étiquette d'authentification 128 bits vérifiée en temps constant.
//! Zéro dépendance externe : la sauvegarde complète (config, règles, favoris, thèmes) est illisible en clair.

use crate::auth_pin::{ct_eq, hex_decode, hex_encode, random_128_bytes, sha256};

pub const VAULT_PREFIX: &str = "GAIAVAULT1:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultError {
    BadFormat,
    InvalidHex,
    Truncated,
    AuthenticationFailed,
    InvalidUtf8,
}

fn derive_vault_key(passphrase: &str, salt: &[u8; 16]) -> [u8; 32] {
    let mut material = Vec::with_capacity(64 + passphrase.len());
    material.extend_from_slice(b"gaia-vault-kdf-v1:");
    material.extend_from_slice(salt);
    material.extend_from_slice(passphrase.as_bytes());
    let mut k = sha256(&material);
    // 256 tours d'étirement léger compatibles ARMv7 (< 1 ms)
    for round in 0u32..256 {
        let mut next = [0u8; 36];
        next[..32].copy_from_slice(&k);
        next[32..36].copy_from_slice(&round.to_be_bytes());
        k = sha256(&next);
    }
    k
}

/// Scelle un profil JSON/texte dans une enveloppe chiffrée `GAIAVAULT1:<hex>`.
pub fn seal_vault(plaintext: &str, passphrase: &str) -> String {
    let salt = random_128_bytes();
    let nonce = random_128_bytes();
    let key = derive_vault_key(passphrase, &salt);
    let plain = plaintext.as_bytes();

    let mut ct = Vec::with_capacity(plain.len());
    for (blk, chunk) in plain.chunks(32).enumerate() {
        let mut ks_in = [0u8; 52];
        ks_in[0..32].copy_from_slice(&key);
        ks_in[32..48].copy_from_slice(&nonce);
        ks_in[48..52].copy_from_slice(&(blk as u32).to_be_bytes());
        let ks = sha256(&ks_in);
        for (i, &b) in chunk.iter().enumerate() {
            ct.push(b ^ ks[i]);
        }
    }

    let mut mac_in = Vec::with_capacity(64 + ct.len());
    mac_in.extend_from_slice(&key);
    mac_in.extend_from_slice(&salt);
    mac_in.extend_from_slice(&nonce);
    mac_in.extend_from_slice(&ct);
    let mac = sha256(&mac_in);

    let mut blob = Vec::with_capacity(48 + ct.len());
    blob.extend_from_slice(&salt);
    blob.extend_from_slice(&nonce);
    blob.extend_from_slice(&mac[..16]);
    blob.extend_from_slice(&ct);
    format!("{}{}", VAULT_PREFIX, hex_encode(&blob))
}

/// Déchiffre et vérifie l'intégrité d'une enveloppe `GAIAVAULT1:`.
pub fn unseal_vault(envelope: &str, passphrase: &str) -> Result<String, VaultError> {
    let hex_part = envelope.trim().strip_prefix(VAULT_PREFIX).ok_or(VaultError::BadFormat)?;
    let blob = hex_decode(hex_part).ok_or(VaultError::InvalidHex)?;
    if blob.len() < 48 {
        return Err(VaultError::Truncated);
    }
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 16];
    salt.copy_from_slice(&blob[0..16]);
    nonce.copy_from_slice(&blob[16..32]);
    let expected_mac = &blob[32..48];
    let ct = &blob[48..];

    let key = derive_vault_key(passphrase, &salt);
    let mut mac_in = Vec::with_capacity(64 + ct.len());
    mac_in.extend_from_slice(&key);
    mac_in.extend_from_slice(&salt);
    mac_in.extend_from_slice(&nonce);
    mac_in.extend_from_slice(ct);
    let actual_mac = sha256(&mac_in);
    if !ct_eq(&actual_mac[..16], expected_mac) {
        return Err(VaultError::AuthenticationFailed);
    }

    let mut plain = Vec::with_capacity(ct.len());
    for (blk, chunk) in ct.chunks(32).enumerate() {
        let mut ks_in = [0u8; 52];
        ks_in[0..32].copy_from_slice(&key);
        ks_in[32..48].copy_from_slice(&nonce);
        ks_in[48..52].copy_from_slice(&(blk as u32).to_be_bytes());
        let ks = sha256(&ks_in);
        for (i, &b) in chunk.iter().enumerate() {
            plain.push(b ^ ks[i]);
        }
    }
    String::from_utf8(plain).map_err(|_| VaultError::InvalidUtf8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_backup_encrypts_restores_and_rejects_tampering_or_wrong_key() {
        let secret = r#"{"theme":2,"pin":"hidden","favorites":["SmartTube","DOOM"]}"#;
        let sealed = seal_vault(secret, "Salon-2026!");
        assert!(sealed.starts_with(VAULT_PREFIX));
        assert!(!sealed.contains("SmartTube"));
        assert!(!sealed.contains("hidden"));

        assert_eq!(unseal_vault(&sealed, "Salon-2026!"), Ok(secret.to_string()));
        assert_eq!(unseal_vault(&sealed, "MauvaisMotDePasse"), Err(VaultError::AuthenticationFailed));

        // 1 caractère altéré -> rejeté immédiatement
        let mut tampered = sealed.clone().into_bytes();
        let last = tampered.len() - 1;
        tampered[last] = if tampered[last] == b'0' { b'1' } else { b'0' };
        let tampered_str = String::from_utf8(tampered).expect("ascii hex");
        assert_eq!(unseal_vault(&tampered_str, "Salon-2026!"), Err(VaultError::AuthenticationFailed));
    }
}
