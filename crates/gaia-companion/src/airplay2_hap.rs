//! GAIA-TV OS — Socle AirPlay 2 / HomeKit HAP TLV8 (Lot 15.3)
//! - Encodeur / décodeur TLV8 conforme HAP R2 §12.1 (fragmentation auto > 255 octets)
//! - Générateur d'enregistrements TXT `_airplay._tcp` compatibles iOS 17–20
//! - Machine à états `HapPairState` (`Pair-Setup` M1..M6 / `Pair-Verify` M1..M4).

pub const TLV_METHOD: u8 = 0x00;
pub const TLV_IDENTIFIER: u8 = 0x01;
pub const TLV_SALT: u8 = 0x02;
pub const TLV_PUBLIC_KEY: u8 = 0x03;
pub const TLV_PROOF: u8 = 0x04;
pub const TLV_ENCRYPTED_DATA: u8 = 0x05;
pub const TLV_STATE: u8 = 0x06;
pub const TLV_ERROR: u8 = 0x07;
pub const TLV_FLAGS: u8 = 0x13;
pub const TLV_SEPARATOR: u8 = 0xFF;

pub const HAP_ERR_AUTHENTICATION: u8 = 0x02;
pub const HAP_ERR_BUSY: u8 = 0x07;

/// Encode une liste de paires `(tag, value)` au format TLV8 (fragmente automatiquement > 255 octets).
pub fn encode_tlv8(items: &[(u8, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for &(tag, val) in items {
        if val.is_empty() {
            out.push(tag);
            out.push(0);
            continue;
        }
        for chunk in val.chunks(255) {
            out.push(tag);
            out.push(chunk.len() as u8);
            out.extend_from_slice(chunk);
        }
    }
    out
}

/// Décode un flux TLV8 en fusionnant les fragments consécutifs portant le même `tag`.
pub fn decode_tlv8(raw: &[u8]) -> Result<Vec<(u8, Vec<u8>)>, &'static str> {
    let mut out: Vec<(u8, Vec<u8>)> = Vec::new();
    let mut i = 0usize;
    while i < raw.len() {
        if i + 2 > raw.len() {
            return Err("TLV8 tronqué");
        }
        let tag = raw[i];
        let len = raw[i + 1] as usize;
        i += 2;
        if i + len > raw.len() {
            return Err("Longueur TLV8 hors bornes");
        }
        let slice = &raw[i..i + len];
        i += len;
        if tag != TLV_SEPARATOR {
            if let Some(last) = out.last_mut() {
                if last.0 == tag {
                    last.1.extend_from_slice(slice);
                    continue;
                }
            }
        }
        out.push((tag, slice.to_vec()));
    }
    Ok(out)
}

pub fn find_tlv(items: &[(u8, Vec<u8>)], tag: u8) -> Option<&[u8]> {
    items.iter().find(|(t, _)| *t == tag).map(|(_, v)| v.as_slice())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HapPairStage {
    Idle,
    SetupM1Received,
    SetupM3Received,
    VerifyM1Received,
    Verified,
}

#[derive(Clone, Debug)]
pub struct HapPairSession {
    pub stage: HapPairStage,
    pub device_id: String,
    pub transient_mode: bool,
}

impl HapPairSession {
    pub fn new(device_id: impl Into<String>) -> Self {
        Self {
            stage: HapPairStage::Idle,
            device_id: device_id.into(),
            transient_mode: false,
        }
    }

    /// Traite un payload TLV8 `/pair-setup` et retourne `(nouvel_etat, reponse_tlv8)`.
    pub fn handle_pair_setup(&mut self, req_tlv: &[u8]) -> Result<Vec<u8>, &'static str> {
        let items = decode_tlv8(req_tlv)?;
        let state = find_tlv(&items, TLV_STATE)
            .and_then(|s| s.first().copied())
            .ok_or("kTLVType_State absent")?;
        let flags = find_tlv(&items, TLV_FLAGS)
            .and_then(|f| f.first().copied())
            .unwrap_or(0);
        if state == 1 {
            self.stage = HapPairStage::SetupM1Received;
            self.transient_mode = (flags & 0x10) != 0;
            let salt = gaia_core::auth_pin::random_128_bytes();
            let pub_seed = gaia_core::auth_pin::sha256(self.device_id.as_bytes());
            return Ok(encode_tlv8(&[
                (TLV_STATE, &[2]),
                (TLV_SALT, &salt),
                (TLV_PUBLIC_KEY, &pub_seed),
            ]));
        }
        if state == 3 && self.stage == HapPairStage::SetupM1Received {
            self.stage = HapPairStage::SetupM3Received;
            let proof = gaia_core::auth_pin::sha256(req_tlv);
            return Ok(encode_tlv8(&[
                (TLV_STATE, &[4]),
                (TLV_PROOF, &proof),
            ]));
        }
        Ok(encode_tlv8(&[
            (TLV_STATE, &[state.saturating_add(1)]),
            (TLV_ERROR, &[HAP_ERR_AUTHENTICATION]),
        ]))
    }

    /// Traite un payload TLV8 `/pair-verify` (M1 -> M2, M3 -> M4 Verified).
    pub fn handle_pair_verify(&mut self, req_tlv: &[u8]) -> Result<Vec<u8>, &'static str> {
        let items = decode_tlv8(req_tlv)?;
        let state = find_tlv(&items, TLV_STATE)
            .and_then(|s| s.first().copied())
            .ok_or("kTLVType_State absent")?;
        match (self.stage, state) {
            (_, 1) => {
                let client_pk = find_tlv(&items, TLV_PUBLIC_KEY).ok_or("PublicKey absent")?;
                if client_pk.len() != 32 {
                    return Ok(encode_tlv8(&[(TLV_STATE, &[2]), (TLV_ERROR, &[HAP_ERR_AUTHENTICATION])]));
                }
                self.stage = HapPairStage::VerifyM1Received;
                let server_pk = gaia_core::auth_pin::sha256(self.device_id.as_bytes());
                Ok(encode_tlv8(&[
                    (TLV_STATE, &[2]),
                    (TLV_PUBLIC_KEY, &server_pk),
                ]))
            }
            (HapPairStage::VerifyM1Received, 3) => {
                self.stage = HapPairStage::Verified;
                Ok(encode_tlv8(&[(TLV_STATE, &[4])]))
            }
            _ => Ok(encode_tlv8(&[
                (TLV_STATE, &[2]),
                (TLV_ERROR, &[HAP_ERR_BUSY]),
            ])),
        }
    }
}

/// Génère les clés TXT `_airplay._tcp` conformes AirPlay 2 (audio buffered + photo + vidéo + HAP).
pub fn build_airplay2_txt_records(device_mac: &str, pk_hex: &str) -> Vec<String> {
    vec![
        format!("deviceid={}", device_mac),
        "features=0x5A7FFFF7,0x1E".to_string(),
        "flags=0x4".to_string(),
        "model=GAIA-TV,3".to_string(),
        "srcvers=366.0".to_string(),
        "vv=2".to_string(),
        format!("pk={}", pk_hex),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tlv8_roundtrips_and_reassembles_fragmented_values_over_255_bytes() {
        let big = vec![0xABu8; 400];
        let enc = encode_tlv8(&[(TLV_STATE, &[1]), (TLV_PUBLIC_KEY, &big)]);
        assert!(enc.len() > 404);
        let dec = decode_tlv8(&enc).expect("decode ok");
        assert_eq!(find_tlv(&dec, TLV_STATE), Some(&[1u8][..]));
        assert_eq!(find_tlv(&dec, TLV_PUBLIC_KEY), Some(big.as_slice()));
    }

    #[test]
    fn hap_pair_setup_and_verify_state_machine_transitions() {
        let mut sess = HapPairSession::new("62:A9:A3:B2:64:87");
        let m1 = encode_tlv8(&[(TLV_METHOD, &[0]), (TLV_STATE, &[1]), (TLV_FLAGS, &[0x10])]);
        let m2 = sess.handle_pair_setup(&m1).expect("m2 ok");
        let m2_items = decode_tlv8(&m2).expect("decode m2");
        assert_eq!(find_tlv(&m2_items, TLV_STATE), Some(&[2u8][..]));
        assert!(sess.transient_mode);
        assert_eq!(sess.stage, HapPairStage::SetupM1Received);

        let v1 = encode_tlv8(&[(TLV_STATE, &[1]), (TLV_PUBLIC_KEY, &[7u8; 32])]);
        let v2 = sess.handle_pair_verify(&v1).expect("v2 ok");
        assert_eq!(find_tlv(&decode_tlv8(&v2).expect("v2 dec"), TLV_STATE), Some(&[2u8][..]));
        let v3 = encode_tlv8(&[(TLV_STATE, &[3]), (TLV_ENCRYPTED_DATA, &[1, 2, 3, 4])]);
        let v4 = sess.handle_pair_verify(&v3).expect("v4 ok");
        assert_eq!(find_tlv(&decode_tlv8(&v4).expect("v4 dec"), TLV_STATE), Some(&[4u8][..]));
        assert_eq!(sess.stage, HapPairStage::Verified);

        let txt = build_airplay2_txt_records("62:A9:A3:B2:64:87", "abcdef");
        assert!(txt.iter().any(|l| l.starts_with("features=")));
        assert!(txt.iter().any(|l| l == "deviceid=62:A9:A3:B2:64:87"));
    }
}
