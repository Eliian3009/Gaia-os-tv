//! GAIA-TV OS — S6.4 / Lot 10.7 Validateur Statique de Shaders GLSL ES 3.00 (PowerVR-safe)
//! Ignore les commentaires GLSL (`//` et `/* ... */`) puis rejette tout `discard`,
//! boucle `while` non bornée ou version non ES 3.00 avant compilation GPU.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderRejectReason {
    MissingVersion300Es,
    ForbiddenDiscard,
    UnboundedWhileLoop,
    ExcessiveForLoop,
    FragmentHighpOnSgx,
    TooManySamplers,
    EmptySource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderStage {
    Vertex,
    Fragment,
}

/// Plafond d'itérations pour les boucles `for` sur PowerVR SGX (Lot 13.18).
pub const MAX_FOR_LOOP_ITERATIONS: u32 = 64;
/// Plafond d'unités de texture `uniform sampler*` par shader sur PowerVR SGX (Lot 13.18).
pub const MAX_SAMPLER_UNIFORMS: usize = 8;

/// Retire les commentaires `// ...` et `/* ... */` d'une source GLSL en préservant les sauts de ligne.
pub fn strip_glsl_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                if bytes[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            out.push(' ');
            continue;
        }
        let ch = src[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn count_sampler_uniforms(stripped: &str) -> usize {
    stripped
        .lines()
        .filter(|line| {
            let l = line.trim();
            l.starts_with("uniform ")
                && (l.contains("sampler2D")
                    || l.contains("sampler3D")
                    || l.contains("samplerCube")
                    || l.contains("samplerExternalOES"))
        })
        .count()
}

fn has_excessive_for_loop(stripped: &str) -> bool {
    let mut rest = stripped;
    while let Some(pos) = rest.find("for") {
        let before_ok = pos == 0
            || !rest.as_bytes()[pos - 1].is_ascii_alphanumeric()
                && rest.as_bytes()[pos - 1] != b'_';
        let after = &rest[pos + 3..];
        let trimmed_after = after.trim_start();
        if before_ok && trimmed_after.starts_with('(') {
            if let Some(close) = trimmed_after.find(')') {
                let header = &trimmed_after[1..close];
                let parts: Vec<&str> = header.split(';').collect();
                if parts.len() >= 2 {
                    let cond = parts[1];
                    if let Some(bound) = extract_max_uint(cond) {
                        if bound > MAX_FOR_LOOP_ITERATIONS {
                            return true;
                        }
                    }
                }
            }
        }
        rest = after;
    }
    false
}

fn extract_max_uint(s: &str) -> Option<u32> {
    let mut max_val: Option<u32> = None;
    let mut cur: Option<u32> = None;
    for b in s.bytes() {
        if b.is_ascii_digit() {
            let d = (b - b'0') as u32;
            cur = Some(cur.unwrap_or(0).saturating_mul(10).saturating_add(d));
        } else if let Some(v) = cur.take() {
            max_val = Some(max_val.map_or(v, |m| m.max(v)));
        }
    }
    if let Some(v) = cur {
        max_val = Some(max_val.map_or(v, |m| m.max(v)));
    }
    max_val
}

fn has_fragment_highp(stripped: &str) -> bool {
    for line in stripped.lines() {
        let l = line.trim();
        if l.starts_with('#') {
            continue;
        }
        for tok in l.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
            if tok == "highp" {
                return true;
            }
        }
    }
    false
}

pub fn validate_community_shader(src: &str) -> Result<(), ShaderRejectReason> {
    validate_shader_for_stage(src, ShaderStage::Vertex)
}

/// Validation complète incluant l'interdiction de `highp` en fragment shader sur PowerVR SGX (Lot 13.18).
pub fn validate_shader_for_stage(src: &str, stage: ShaderStage) -> Result<(), ShaderRejectReason> {
    let stripped = strip_glsl_comments(src);
    let trimmed = stripped.trim();
    if trimmed.is_empty() {
        return Err(ShaderRejectReason::EmptySource);
    }
    if !trimmed.contains("#version 300 es") {
        return Err(ShaderRejectReason::MissingVersion300Es);
    }
    if trimmed.contains("discard;") || trimmed.contains("discard ") || trimmed.contains("discard\n") {
        return Err(ShaderRejectReason::ForbiddenDiscard);
    }
    if trimmed.contains("while(") || trimmed.contains("while (") {
        return Err(ShaderRejectReason::UnboundedWhileLoop);
    }
    if has_excessive_for_loop(trimmed) {
        return Err(ShaderRejectReason::ExcessiveForLoop);
    }
    if count_sampler_uniforms(trimmed) > MAX_SAMPLER_UNIFORMS {
        return Err(ShaderRejectReason::TooManySamplers);
    }
    if stage == ShaderStage::Fragment && has_fragment_highp(trimmed) {
        return Err(ShaderRejectReason::FragmentHighpOnSgx);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_discard_and_unbounded_while_and_ignores_comments() {
        assert_eq!(
            validate_community_shader("#version 300 es\nvoid main(){ discard; }"),
            Err(ShaderRejectReason::ForbiddenDiscard)
        );
        assert_eq!(
            validate_community_shader("#version 300 es\nvoid main(){ while (true) {} }"),
            Err(ShaderRejectReason::UnboundedWhileLoop)
        );
        assert!(
            validate_community_shader(
                "#version 300 es\n// 0 discard PowerVR TBDR\n/* while(true) */\nprecision mediump float;\nvoid main(){}"
            )
            .is_ok()
        );
    }

    #[test]
    fn rejects_excessive_for_loop_over_64() {
        let bad = "#version 300 es\nprecision mediump float;\nvoid main(){ for (int i = 0; i < 128; i++) {} }";
        let ok = "#version 300 es\nprecision mediump float;\nvoid main(){ for (int i = 0; i < 64; i++) {} }";
        assert_eq!(validate_community_shader(bad), Err(ShaderRejectReason::ExcessiveForLoop));
        assert!(validate_community_shader(ok).is_ok());
    }

    #[test]
    fn rejects_fragment_highp_on_sgx_but_allows_vertex_highp() {
        let highp_src = "#version 300 es\nprecision highp float;\nvoid main(){}";
        let medp_src = "#version 300 es\nprecision mediump float;\nvoid main(){}";
        assert_eq!(
            validate_shader_for_stage(highp_src, ShaderStage::Fragment),
            Err(ShaderRejectReason::FragmentHighpOnSgx)
        );
        assert!(validate_shader_for_stage(highp_src, ShaderStage::Vertex).is_ok());
        assert!(validate_shader_for_stage(medp_src, ShaderStage::Fragment).is_ok());
    }

    #[test]
    fn rejects_too_many_sampler_uniforms() {
        let mut s = String::from("#version 300 es\nprecision mediump float;\n");
        for i in 0..9 {
            s.push_str(&format!("uniform sampler2D u_tex_{i};\n"));
        }
        s.push_str("void main(){}");
        assert_eq!(validate_community_shader(&s), Err(ShaderRejectReason::TooManySamplers));
    }

    #[test]
    fn comments_containing_highp_or_large_for_loops_are_ignored() {
        let src = "#version 300 es\n// precision highp float;\n/* for (int i = 0; i < 999; i++) {} */\nprecision mediump float;\nvoid main(){ for (int i = 0; i < 16; i++) {} }";
        assert!(validate_shader_for_stage(src, ShaderStage::Fragment).is_ok());
    }

    #[test]
    fn empty_or_missing_version_shaders_are_rejected() {
        assert_eq!(validate_community_shader("   // only comment "), Err(ShaderRejectReason::EmptySource));
        assert_eq!(validate_community_shader("void main(){}"), Err(ShaderRejectReason::MissingVersion300Es));
    }
}
