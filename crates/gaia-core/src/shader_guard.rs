//! GAIA-TV OS — S6.4 Validateur Statique de Shaders Communautaires (PowerVR-safe)
//! Rejette tout `discard`, boucle `while` non bornée ou version non ES 3.00 avant compilation GPU.

#![allow(dead_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderRejectReason {
    MissingVersion300Es,
    ForbiddenDiscard,
    UnboundedWhileLoop,
    EmptySource,
}

pub fn validate_community_shader(src: &str) -> Result<(), ShaderRejectReason> {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return Err(ShaderRejectReason::EmptySource);
    }
    if !trimmed.contains("#version 300 es") {
        return Err(ShaderRejectReason::MissingVersion300Es);
    }
    if trimmed.contains("discard;") || trimmed.contains("discard ") {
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
    fn rejects_discard_and_unbounded_while() {
        assert_eq!(
            validate_community_shader("#version 300 es\nvoid main(){ discard; }"),
            Err(ShaderRejectReason::ForbiddenDiscard)
        );
        assert_eq!(
            validate_community_shader("#version 300 es\nvoid main(){ while (true) {} }"),
            Err(ShaderRejectReason::UnboundedWhileLoop)
        );
        assert!(validate_community_shader("#version 300 es\nprecision mediump float;\nvoid main(){}").is_ok());
    }
}
