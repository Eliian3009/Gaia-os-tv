//! GAIA-TV OS — Format de Packs de Thèmes `.gaiatheme` (Lot 17.1)
//! Valide un manifeste de thème (identifiant, nom, auteur, palette, chemins anti-traversal)
//! et impose la validation stricte `shader_guard` (`ShaderStage::Fragment`) sur tout shader tiers.

use crate::shader_guard::{validate_shader_for_stage, ShaderRejectReason, ShaderStage};

#[derive(Clone, Debug, PartialEq)]
pub struct ThemePackManifest {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub accent_hex: String,
    pub bg_asset: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemePackError {
    MissingField(&'static str),
    InvalidId,
    UnsafeAssetPath,
    InvalidShader(ShaderRejectReason),
}

fn extract_json_str(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\"", key);
    let pos = json.find(&pat)? + pat.len();
    let after_colon = json[pos..].split_once(':')?.1.trim_start();
    let rest = after_colon.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn is_safe_rel_asset(p: &str) -> bool {
    !p.is_empty()
        && !p.contains("..")
        && !p.starts_with('/')
        && !p.starts_with('\\')
        && !p.contains('\0')
}

/// Parse et valide un `manifest.json` de pack `.gaiatheme` + son shader fragment optionnel.
pub fn validate_theme_pack(
    manifest_json: &str,
    optional_frag_shader: Option<&str>,
) -> Result<ThemePackManifest, ThemePackError> {
    let id = extract_json_str(manifest_json, "id").ok_or(ThemePackError::MissingField("id"))?;
    if id.is_empty()
        || id.len() > 48
        || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(ThemePackError::InvalidId);
    }
    let name = extract_json_str(manifest_json, "name").ok_or(ThemePackError::MissingField("name"))?;
    let author = extract_json_str(manifest_json, "author").unwrap_or_else(|| "Community".to_string());
    let version = extract_json_str(manifest_json, "version").unwrap_or_else(|| "1.0.0".to_string());
    let accent_hex = extract_json_str(manifest_json, "accent_hex").unwrap_or_else(|| "#38bdf8".to_string());
    let bg_asset = extract_json_str(manifest_json, "bg_asset").ok_or(ThemePackError::MissingField("bg_asset"))?;
    if !is_safe_rel_asset(&bg_asset) {
        return Err(ThemePackError::UnsafeAssetPath);
    }
    if let Some(glsl) = optional_frag_shader {
        validate_shader_for_stage(glsl, ShaderStage::Fragment)
            .map_err(ThemePackError::InvalidShader)?;
    }
    Ok(ThemePackManifest {
        id,
        name,
        author,
        version,
        accent_hex,
        bg_asset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_good_theme_pack_and_rejects_traversal_or_unsafe_shader() {
        let ok_manifest = r##"{"id":"kyoto-autumn","name":"Kyoto Automne","author":"GAIA","version":"1.0","accent_hex":"#f97316","bg_asset":"textures/bg.ktx2"}"##;
        let ok_glsl = "#version 300 es\nprecision mediump float;\nout vec4 c;\nvoid main(){ c = vec4(1.0); }";
        let m = validate_theme_pack(ok_manifest, Some(ok_glsl)).expect("valid theme pack");
        assert_eq!(m.id, "kyoto-autumn");

        let bad_path = r#"{"id":"evil","name":"Evil","bg_asset":"../../etc/passwd"}"#;
        assert_eq!(validate_theme_pack(bad_path, None), Err(ThemePackError::UnsafeAssetPath));

        let bad_glsl = "#version 300 es\nprecision highp float;\nvoid main(){ discard; }";
        assert!(matches!(
            validate_theme_pack(ok_manifest, Some(bad_glsl)),
            Err(ThemePackError::InvalidShader(_))
        ));
    }
}
