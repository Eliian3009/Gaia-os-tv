//! GAIA-TV OS — S6.4 / Lot 10.7 Validateur Statique de Shaders GLSL ES 3.00 (PowerVR-safe)
//! Ignore les commentaires GLSL (`//` et `/* ... */`) puis rejette tout `discard`,
//! boucle `while` non bornée ou version non ES 3.00 avant compilation GPU.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderRejectReason {
    MissingVersion300Es,
    ForbiddenDiscard,
    UnboundedWhileLoop,
    EmptySource,
}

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

pub fn validate_community_shader(src: &str) -> Result<(), ShaderRejectReason> {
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
}
