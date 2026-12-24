//! GAIA-TV OS — Interface Web **NetStream** (`:8080/netstream`).
//! Le gabarit HTML/CSS/JS autonome (zéro CDN externe) réside dans `assets/netstream.html`.

const NETSTREAM_HTML: &str = include_str!("../assets/netstream.html");

/// Retourne la page HTML autonome NetStream prête à être servie sur `/netstream`.
pub fn render_netstream_page() -> &'static str {
    NETSTREAM_HTML
}
