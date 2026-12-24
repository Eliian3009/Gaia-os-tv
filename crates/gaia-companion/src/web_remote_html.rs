//! GAIA-TV OS — Interface Web Compagnon (`:8080`, Lot 10.6)
//! Le gabarit HTML/CSS/JS réside dans `assets/remote.html` (inclus via `include_str!`),
//! éliminant les accolades doublées `{{` / `}}` de `format!` au profit de jetons explicites.

const REMOTE_HTML_TEMPLATE: &str = include_str!("../assets/remote.html");
const DIAG_HTML_TEMPLATE: &str = include_str!("../assets/diag.html");
const STUDIO_HTML_TEMPLATE: &str = include_str!("../assets/studio.html");

pub fn render_diag_page(frame_ms: f32, eco: bool, heals: u32, logs_json: &str) -> String {
    DIAG_HTML_TEMPLATE
        .trim_end_matches('\n')
        .replace("{{FRAME_MS}}", &format!("{:.1}", frame_ms))
        .replace("{{ECO}}", if eco { "ON" } else { "OFF" })
        .replace("{{HEALS}}", &heals.to_string())
        .replace("{{LOGS_JSON}}", logs_json)
}

pub fn render_studio_page() -> &'static str {
    STUDIO_HTML_TEMPLATE.trim_end_matches('\n')
}

#[allow(clippy::too_many_arguments)] // Signature d'interface conservée pour les handlers HTTP
pub fn render_remote_page(
    h: u32,
    m: u32,
    temp: f32,
    free_ram: u32,
    sun_el: f32,
    rec_title: &str,
    rec_sub: &str,
    tv_ip: &str,
    game_buttons: &str,
) -> String {
    let clock = format!("{:02}:{:02}", h, m);
    let soc_temp = format!("{:.1}", temp);
    let free_ram_s = free_ram.to_string();
    let sun_el_s = format!("{:.1}", sun_el);

    REMOTE_HTML_TEMPLATE
        .trim_end_matches('\n')
        .replace("{{CLOCK}}", &clock)
        .replace("{{SOC_TEMP}}", &soc_temp)
        .replace("{{FREE_RAM}}", &free_ram_s)
        .replace("{{SUN_EL}}", &sun_el_s)
        .replace("{{REC_TITLE}}", rec_title)
        .replace("{{REC_SUB}}", rec_sub)
        .replace("{{TV_IP}}", tv_ip)
        .replace("{{GAME_BUTTONS}}", game_buttons)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_remote_page_contains_lot4_controls() {
        let html = render_remote_page(
            19,
            45,
            44.0,
            820,
            12.5,
            "Soirée",
            "Films",
            "192.168.2.16",
            "<button class='gbtn'>DOOM</button>",
        );
        assert!(!html.contains("</div>\\\\"));
        assert!(!html.contains("{{"));
        assert!(!html.contains("}}}}"));
        assert!(html.contains(">19:45<"));
        assert!(html.contains(">44.0°C<"));
        assert!(html.contains(">820 Mo<"));
        assert!(html.contains(">12.5°<"));
        assert!(html.contains("/api/queue"));
        assert!(html.contains("/api/backup/export"));
        assert!(html.contains("/api/backup/import"));
        assert!(html.contains("/api/rules"));
        assert!(html.contains("/api/saves/thumb"));
        assert!(html.contains("/api/themes/packs"));
        assert!(html.contains("/api/auth/login"));
        assert!(html.contains("/api/auth/logout"));
        assert!(html.contains("fetch('/api/pin'"));
        assert!(html.contains("/api/raop/status"));
        assert!(html.contains("/api/raop/artwork"));
        assert!(html.contains("applyUiLang"));
        assert!(html.contains("/api/i18n?lang="));
        assert!(html.contains("data-i18n='sec_telemetry'"));
        assert!(html.contains("/api/telemetry"));
        assert!(html.contains("id='telechart'"));
        assert!(html.contains("id='mp-ss'"));
        assert!(html.contains("/api/cloud/gamepass"));
        assert!(html.contains("/api/doom/status"));
        assert!(html.contains("/api/doom/mods"));
    }

    #[test]
    fn test_remote_html_critical_dom_ids_exist() {
        let html = render_remote_page(8, 5, 41.2, 790, -4.0, "Matin", "Zen", "192.168.2.16", "");
        let required_ids = [
            "soc_v",
            "ram_v",
            "sun_v",
            "tab-remote",
            "tab-games",
            "tab-mods",
            "tab-sys",
            "t-remote",
            "t-games",
            "t-mods",
            "t-sys",
            "ggrid",
            "toast",
            "queuelist",
            "themepacks",
            "ruleslist",
            "raopstat",
            "mp-ss",
            "touchpad",
        ];
        for id in required_ids {
            let single = format!("id='{}'", id);
            let double = format!("id=\"{}\"", id);
            assert!(
                html.contains(&single) || html.contains(&double),
                "Missing required DOM id `{}` in remote.html",
                id
            );
        }
        assert!(html.contains("/studio"));
        assert!(html.contains("id='prof-0'"));
        assert!(html.contains("gaia_profile"));
    }

    #[test]
    fn test_diag_and_studio_pages_render_cleanly() {
        let diag = render_diag_page(16.4, true, 2, "[{\"level\":\"INFO\",\"msg\":\"ok\"}]");
        assert!(!diag.contains("{{"));
        assert!(diag.contains("d3.min.js"));
        assert!(diag.contains("/api/diag/bundle"));
        assert!(diag.contains("/api/telemetry"));
        assert!(diag.contains("16.4 ms"));

        let studio = render_studio_page();
        assert!(!studio.contains("{{"));
        assert!(studio.contains("webgl2"));
        assert!(studio.contains("/api/theme/validate"));
        assert!(studio.contains("/api/shader/validate"));
    }
}
