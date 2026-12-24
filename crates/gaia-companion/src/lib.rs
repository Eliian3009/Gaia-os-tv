//! GAIA-TV OS — `gaia-companion`
//! Couche réseau compagnon : mDNS (`gaia-tv.local`), MQTT, Wake-on-LAN,
//! QR Code télécommande, Second Écran et UI Web `:8080`.

pub mod airplay;
pub mod airplay2_hap;
pub mod airplay2_srp;
pub mod dlna_browse;
pub mod ha_ws;
pub mod intent;
pub mod local_drop;
pub mod mdns_responder;
pub mod mesh_sync;
pub mod mqtt_lite;
pub mod netstream;
pub mod netstream_auto;
pub mod netstream_html;
pub mod qr_remote;
pub mod raop;
pub mod raop_crypto;
pub mod raop_jitter;
pub mod second_screen;
pub mod upnp_dlna;
pub mod web_remote_html;
pub mod wol;
pub mod ws_rfc6455;
