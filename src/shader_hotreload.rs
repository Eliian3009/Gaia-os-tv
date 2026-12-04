//! GAIA-TV OS — Hot-Reload Réseau des Shaders GLSL (Mode Dev Zéro-Crash)
//! Recompile à chaud les shaders sans interrompre la boucle de rendu.
//! En cas d'erreur de compilation, conserve le programme actif et renvoie le log d'erreur GLSL.

use glow::HasContext;

pub struct ShaderHotReloader {
    pub last_error: Option<String>,
}

impl ShaderHotReloader {
    pub fn new() -> Self {
        Self { last_error: None }
    }

    /// Tente de compiler et lier un programme shader à chaud.
    /// Retourne `Ok(glow::Program)` si succès, ou `Err(String)` contenant le `glGetProgramInfoLog`.
    pub unsafe fn try_compile_program(
        &mut self,
        gl: &glow::Context,
        vert_src: &str,
        frag_src: &str,
    ) -> Result<glow::Program, String> {
        let vert = gl.create_shader(glow::VERTEX_SHADER).map_err(|e| e.to_string())?;
        gl.shader_source(vert, vert_src);
        gl.compile_shader(vert);
        if !gl.get_shader_compile_status(vert) {
            let log = gl.get_shader_info_log(vert);
            gl.delete_shader(vert);
            self.last_error = Some(log.clone());
            return Err(format!("Vertex shader error: {}", log));
        }

        let frag = gl.create_shader(glow::FRAGMENT_SHADER).map_err(|e| e.to_string())?;
        gl.shader_source(frag, frag_src);
        gl.compile_shader(frag);
        if !gl.get_shader_compile_status(frag) {
            let log = gl.get_shader_info_log(frag);
            gl.delete_shader(vert);
            gl.delete_shader(frag);
            self.last_error = Some(log.clone());
            return Err(format!("Fragment shader error: {}", log));
        }

        let prog = gl.create_program().map_err(|e| e.to_string())?;
        gl.attach_shader(prog, vert);
        gl.attach_shader(prog, frag);
        gl.link_program(prog);

        gl.delete_shader(vert);
        gl.delete_shader(frag);

        if !gl.get_program_link_status(prog) {
            let log = gl.get_program_info_log(prog);
            gl.delete_program(prog);
            self.last_error = Some(log.clone());
            return Err(format!("Link error: {}", log));
        }

        self.last_error = None;
        log::info!("GAIA-SHADER-HOTRELOAD-OK : Programme recompilé avec succès");
        Ok(prog)
    }
}

impl Default for ShaderHotReloader {
    fn default() -> Self {
        Self::new()
    }
}
