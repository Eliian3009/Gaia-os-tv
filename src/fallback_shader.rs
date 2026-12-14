use glow::HasContext;

pub const FALLBACK_VS_SRC: &str = r#"#version 300 es
precision mediump float;

layout(location = 0) in vec3 a_pos;
layout(location = 1) in float a_surface;

uniform mat4 u_view_proj;

out mediump float v_surface;

void main() {
    v_surface = a_surface;
    gl_Position = u_view_proj * vec4(a_pos, 1.0);
}
"#;

/// Shader fragment de secours ultra-léger : zéro discard, zéro boucle, préserve le HSR TBDR
pub const FALLBACK_FS_SRC: &str = r#"#version 300 es
precision mediump float;

in mediump float v_surface;

uniform mediump float u_night_mode;

out vec4 frag_color;

void main() {
    vec3 base = mix(vec3(0.06, 0.08, 0.11), vec3(0.16, 0.19, 0.25), clamp(v_surface * 0.04, 0.0, 1.0));
    vec3 night_mul = mix(vec3(1.0), vec3(0.75, 0.64, 0.56), clamp(u_night_mode, 0.0, 1.0));
    frag_color = vec4(base * night_mul, 1.0);
}
"#;

/// Tente de compiler et lier le programme principal ; bascule automatiquement
/// sur le shader de secours sans `discard` en cas d'échec, en journalisant l'erreur.
pub unsafe fn link_program_with_fallback(
    gl: &glow::Context,
    primary_vs: &str,
    primary_fs: &str,
    log_diag: &mut impl FnMut(&str),
) -> Option<glow::Program> {
    if let Some(prog) = try_compile_and_link(gl, primary_vs, primary_fs, log_diag) {
        return Some(prog);
    }

    log_diag("FALLBACK GLSL ES 3.2 (no discard) active");
    try_compile_and_link(gl, FALLBACK_VS_SRC, FALLBACK_FS_SRC, log_diag)
}

unsafe fn try_compile_and_link(
    gl: &glow::Context,
    vs_src: &str,
    fs_src: &str,
    log_diag: &mut impl FnMut(&str),
) -> Option<glow::Program> {
    let vs = gl.create_shader(glow::VERTEX_SHADER).ok()?;
    gl.shader_source(vs, vs_src);
    gl.compile_shader(vs);
    if !gl.get_shader_compile_status(vs) {
        let info = gl.get_shader_info_log(vs);
        log_diag(&info);
        gl.delete_shader(vs);
        return None;
    }

    let fs = gl.create_shader(glow::FRAGMENT_SHADER).ok()?;
    gl.shader_source(fs, fs_src);
    gl.compile_shader(fs);
    if !gl.get_shader_compile_status(fs) {
        let info = gl.get_shader_info_log(fs);
        log_diag(&info);
        gl.delete_shader(vs);
        gl.delete_shader(fs);
        return None;
    }

    let program = match gl.create_program() {
        Ok(p) => p,
        Err(_) => {
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            return None;
        }
    };

    gl.attach_shader(program, vs);
    gl.attach_shader(program, fs);
    gl.link_program(program);

    gl.detach_shader(program, vs);
    gl.detach_shader(program, fs);
    gl.delete_shader(vs);
    gl.delete_shader(fs);

    if !gl.get_program_link_status(program) {
        let info = gl.get_program_info_log(program);
        log_diag(&info);
        gl.delete_program(program);
        return None;
    }

    Some(program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_shaders_pass_strict_powervr_sgx_guard() {
        assert!(gaia_core::shader_guard::validate_shader_for_stage(
            FALLBACK_VS_SRC,
            gaia_core::shader_guard::ShaderStage::Vertex
        )
        .is_ok());
        assert!(gaia_core::shader_guard::validate_shader_for_stage(
            FALLBACK_FS_SRC,
            gaia_core::shader_guard::ShaderStage::Fragment
        )
        .is_ok());
    }
}
