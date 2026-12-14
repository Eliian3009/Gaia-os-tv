//! GAIA-TV OS — Vérification cryptographique OTA in-app (Lot 14.3)
//! Vérifie avant toute installation APK :
//! 1. Borne de taille et en-tête ZIP valide (`PK\x03\x04`) contenant `AndroidManifest.xml`
//! 2. Empreinte SHA-256 exacte comparée en temps constant (`auth_pin::ct_eq`)
//! 3. Empreinte SHA-256 du certificat de signature release GAIA (si fournie)

use crate::auth_pin::{ct_eq, hex_encode, sha256};
use std::path::Path;

/// Empreinte SHA-256 officielle du certificat de signature release GAIA-TV OS.
pub const GAIA_RELEASE_CERT_SHA256: &str =
    "6fd81e71aa67b5602221e646bae6f46b758ac2963fd1484ba7d01cef2b0fb9b0";

/// Taille minimale d'un véritable APK GAIA (1 Mio) et plafond anti-OOM (128 Mio).
pub const OTA_MIN_APK_BYTES: usize = 1024 * 1024;
pub const OTA_MAX_APK_BYTES: usize = 128 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OtaVerifyError {
    TooSmall,
    TooLarge,
    InvalidApkArchive,
    MissingManifestEntry,
    InvalidExpectedHash,
    Sha256Mismatch,
    SignerCertMismatch,
    Io(String),
}

/// Parse un fichier `SHA256SUMS` (format `<64hex>  <filename>`) en paires `(filename, sha256_lower)`.
pub fn parse_sha256sums(content: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        let Some(name_raw) = parts.next() else { continue };
        let name = name_raw.trim_start_matches('*');
        if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && !name.is_empty() {
            out.push((name.to_string(), hash.to_ascii_lowercase()));
        }
    }
    out
}

/// Vérifie intégralement un tampon APK OTA (archive ZIP + manifeste + SHA-256 + certificat optionnel).
pub fn verify_apk_bytes(
    apk_bytes: &[u8],
    expected_sha256_hex: &str,
    signer_cert_sha256: Option<&str>,
    min_bytes: usize,
) -> Result<String, OtaVerifyError> {
    if apk_bytes.len() < min_bytes.max(32) {
        return Err(OtaVerifyError::TooSmall);
    }
    if apk_bytes.len() > OTA_MAX_APK_BYTES {
        return Err(OtaVerifyError::TooLarge);
    }
    // Signature ZIP Local File Header `PK\x03\x04`
    if &apk_bytes[0..4] != b"PK\x03\x04" {
        return Err(OtaVerifyError::InvalidApkArchive);
    }
    // Présence de l'entrée AndroidManifest.xml dans l'archive APK
    let needle = b"AndroidManifest.xml";
    if !apk_bytes.windows(needle.len()).any(|w| w == needle) {
        return Err(OtaVerifyError::MissingManifestEntry);
    }

    let exp = expected_sha256_hex.trim().to_ascii_lowercase();
    if exp.len() != 64 || !exp.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(OtaVerifyError::InvalidExpectedHash);
    }
    let actual_hex = hex_encode(&sha256(apk_bytes));
    if !ct_eq(actual_hex.as_bytes(), exp.as_bytes()) {
        return Err(OtaVerifyError::Sha256Mismatch);
    }

    if let Some(cert_raw) = signer_cert_sha256 {
        let cert = cert_raw
            .trim()
            .replace(':', "")
            .to_ascii_lowercase();
        if cert.len() != 64
            || !ct_eq(cert.as_bytes(), GAIA_RELEASE_CERT_SHA256.as_bytes())
        {
            return Err(OtaVerifyError::SignerCertMismatch);
        }
    }

    Ok(actual_hex)
}

/// Vérifie un fichier APK OTA sur disque.
pub fn verify_apk_file(
    path: &Path,
    expected_sha256_hex: &str,
    signer_cert_sha256: Option<&str>,
) -> Result<String, OtaVerifyError> {
    let meta = std::fs::metadata(path).map_err(|e| OtaVerifyError::Io(e.to_string()))?;
    let sz = meta.len() as usize;
    if sz < OTA_MIN_APK_BYTES {
        return Err(OtaVerifyError::TooSmall);
    }
    if sz > OTA_MAX_APK_BYTES {
        return Err(OtaVerifyError::TooLarge);
    }
    let bytes = std::fs::read(path).map_err(|e| OtaVerifyError::Io(e.to_string()))?;
    verify_apk_bytes(&bytes, expected_sha256_hex, signer_cert_sha256, OTA_MIN_APK_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_apk_zip() -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(b"PK\x03\x04\x14\x00\x00\x00\x00\x00");
        v.extend_from_slice(b"AndroidManifest.xml");
        v.extend_from_slice(&[0x42u8; 64]);
        v
    }

    #[test]
    fn parses_sha256sums_lines_cleanly() {
        let txt = "# GAIA\n6ec30e27ecea70fbb60db52e1c14d2c1cf0b0578c62f2cd7bd6232795b67fcfb  app-release.apk\n";
        let rows = parse_sha256sums(txt);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, "app-release.apk");
        assert_eq!(
            rows[0].1,
            "6ec30e27ecea70fbb60db52e1c14d2c1cf0b0578c62f2cd7bd6232795b67fcfb"
        );
    }

    #[test]
    fn verifies_valid_apk_and_rejects_tampering_or_wrong_signer() {
        let apk = fake_apk_zip();
        let digest = hex_encode(&sha256(&apk));
        assert_eq!(
            verify_apk_bytes(&apk, &digest, Some(GAIA_RELEASE_CERT_SHA256), 32),
            Ok(digest.clone())
        );

        // 1 bit altéré -> Sha256Mismatch
        let mut tampered = apk.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert_eq!(
            verify_apk_bytes(&tampered, &digest, Some(GAIA_RELEASE_CERT_SHA256), 32),
            Err(OtaVerifyError::Sha256Mismatch)
        );

        // Mauvais certificat signataire -> SignerCertMismatch
        assert_eq!(
            verify_apk_bytes(&apk, &digest, Some(&"0".repeat(64)), 32),
            Err(OtaVerifyError::SignerCertMismatch)
        );

        // Archive non-ZIP -> InvalidApkArchive
        assert_eq!(
            verify_apk_bytes(&vec![b'X'; 80], &digest, None, 32),
            Err(OtaVerifyError::InvalidApkArchive)
        );

        // ZIP sans AndroidManifest.xml -> MissingManifestEntry
        let mut no_mf = b"PK\x03\x04".to_vec();
        no_mf.extend_from_slice(&[0u8; 64]);
        assert_eq!(
            verify_apk_bytes(&no_mf, &digest, None, 32),
            Err(OtaVerifyError::MissingManifestEntry)
        );
    }
}
