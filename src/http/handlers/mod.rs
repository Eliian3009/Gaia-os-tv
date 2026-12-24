//! Dispatch exhaustif des routes typées `RouteId` vers les handlers par domaine.

pub mod auth;
pub mod doom;
pub mod files;
pub mod media;
pub mod nav;
pub mod system;

use crate::http::request::Request;
use crate::http::response::Response;
use crate::http::router::{ResolvedRoute, RouteId};
use std::net::{IpAddr, TcpStream};

pub enum DispatchOutcome {
    Respond(Response),
    /// Le flux TCP a été pris en charge directement (SSE `/api/events` ou WebSocket `/ws`).
    Hijacked,
}

pub fn dispatch(
    route: ResolvedRoute<'_>,
    req: &Request,
    stream: &mut Option<TcpStream>,
    peer_ip: IpAddr,
    tv_ip: &str,
    stored_pin: Option<&str>,
    kiosk_active: bool,
) -> DispatchOutcome {
    let resp = match route.id {
        // Pages HTML & PWA
        RouteId::HomeHtml => nav::handle_home_html(req, tv_ip),
        RouteId::ManifestWebmanifest => system::handle_manifest(),
        RouteId::GamepadHtml => system::handle_gamepad_html(),
        RouteId::DiagHtml => system::handle_diag_html(),
        RouteId::NetstreamHtml => media::handle_netstream_html(),

        // Auth & Kiosque
        RouteId::ApiPinGetNotAllowed => auth::handle_pin_get_not_allowed(),
        RouteId::ApiPinSet => auth::handle_pin_set(req),
        RouteId::ApiAuthStatus => auth::handle_auth_status(req),
        RouteId::ApiAuthLogin => auth::handle_auth_login(req, peer_ip),
        RouteId::ApiAuthLogout => auth::handle_auth_logout(req),
        RouteId::ApiKioskStatus => auth::handle_kiosk_status(),
        RouteId::ApiKioskSet => auth::handle_kiosk_set(req),

        // Navigation D-Pad, Scènes, Globe & Convar
        RouteId::NavCmd(code) => nav::handle_nav_cmd(code),
        RouteId::NavHome => nav::handle_nav_home(),
        RouteId::NavHdmi(port) => nav::handle_nav_hdmi(port),
        RouteId::NavGlobeCountry | RouteId::GlobeCountry => nav::handle_country_idx(route.param),
        RouteId::WorldmapContinent => nav::handle_worldmap_continent(route.param),
        RouteId::GlobeModeSystem => nav::handle_nav_cmd(31),
        RouteId::GlobeModeEarth => nav::handle_nav_cmd(32),
        RouteId::Solar => nav::handle_solar(req),
        RouteId::CmdLegacy => nav::handle_cmd_legacy(req),
        RouteId::ResumeLegacy => nav::handle_resume_legacy(),
        RouteId::CalibToggle => nav::handle_calib_toggle(),
        RouteId::Convar => nav::handle_convar(req),
        RouteId::LaunchGame => nav::handle_launch_game(route.param),

        // Média, AirPlay, RAOP, Audio, Cast, Queue, DLNA
        RouteId::ApiCastHistory => media::handle_cast_history(),
        RouteId::ApiCast => media::handle_cast(req),
        RouteId::ApiQueueList => media::handle_queue_list(),
        RouteId::ApiQueueAdd => media::handle_queue_add(req),
        RouteId::ApiQueueNext => media::handle_queue_next(),
        RouteId::ApiQueueRemove => media::handle_queue_remove(req),
        RouteId::ApiQueueClear => media::handle_queue_clear(),
        RouteId::ApiAirplayStatus => media::handle_airplay_status(),
        RouteId::ApiAirplayStop => media::handle_airplay_stop(),
        RouteId::ApiRaopStatus => media::handle_raop_status(),
        RouteId::ApiRaopArtwork => media::handle_raop_artwork(),
        RouteId::ApiDlnaDiscover => media::handle_dlna_discover(),
        RouteId::ApiDlnaBrowse => media::handle_dlna_browse(req),
        RouteId::ApiNetstreamSubnets => media::handle_netstream_subnets(),
        RouteId::ApiNetstreamScan => media::handle_netstream_scan(req),
        RouteId::ApiNetstreamProbe => media::handle_netstream_probe(req),
        RouteId::ApiAudioContent => media::handle_audio_content(req),
        RouteId::ApiAudioSweep => media::handle_audio_sweep(),
        RouteId::ApiAudioGlobalDrc => media::handle_audio_global_drc(req),
        RouteId::ApiAudioStatus => media::handle_audio_status(),
        RouteId::ApiRadioList => media::handle_radio_list(),
        RouteId::ApiRadioPlay => media::handle_radio_play(req),
        RouteId::ApiMediaScan => media::handle_media_scan(),
        RouteId::ApiMediaOpen => media::handle_media_open(req),
        RouteId::ApiVol => media::handle_vol(req),
        RouteId::ApiVoice => media::handle_voice(),
        RouteId::ApiPip => media::handle_pip(req),
        RouteId::ApiResume => media::handle_resume(),
        RouteId::ApiHandoff => media::handle_handoff(req),
        RouteId::ApiIptvSet => media::handle_iptv_set(req),

        // Fichiers, Store, Saves, Thèmes, Backup
        RouteId::ApiDrop => files::handle_drop(req),
        RouteId::ApiUpload => {
            if let Some(ref mut s) = stream {
                files::handle_upload_streaming(req, s)
            } else {
                Response::json("500 Internal Server Error", "{\"ok\":false}")
            }
        }
        RouteId::ApiRoms => files::handle_roms(),
        RouteId::ApiSaves => files::handle_saves(),
        RouteId::ApiSavesThumb => files::handle_saves_thumb(req),
        RouteId::ApiFreedoom => files::handle_freedoom(),
        RouteId::ApiFreedoomInstall => files::handle_freedoom_install(req),
        RouteId::ApiStoreList => files::handle_store_list(),
        RouteId::ApiStoreStatus => files::handle_store_status(),
        RouteId::ApiStoreDl => files::handle_store_dl(req),
        RouteId::ApiLaunchPath => files::handle_launch_path(req),
        RouteId::ApiScreensaverPhotos => files::handle_screensaver_photos(),
        RouteId::ApiThemesPacks => files::handle_themes_packs(),
        RouteId::ApiBackupExport => files::handle_backup_export(),
        RouteId::ApiBackupImport => files::handle_backup_import(req),
        RouteId::ApiUsbStatus => files::handle_usb_status(),

        // Flux persistants (SSE & WebSocket)
        RouteId::ApiEventsSse => {
            if let Some(s) = stream.take() {
                system::attach_sse_client(s);
            }
            return DispatchOutcome::Hijacked;
        }
        RouteId::WebSocketUpgrade => {
            if let Some(s) = stream.take() {
                system::handle_websocket_upgrade(req, s);
            }
            return DispatchOutcome::Hijacked;
        }

        // Système, Domotique, VPN, Préférences, Règles
        RouteId::ApiStatus => system::handle_status(tv_ip),
        RouteId::ApiHealth => system::handle_health(),
        RouteId::ApiTelemetry => system::handle_telemetry(),
        RouteId::ApiStates => system::handle_states(),
        RouteId::ApiConvars => system::handle_convars(),
        RouteId::ApiLogs => system::handle_logs(),
        RouteId::ApiDiagJson => system::handle_diag_json(),
        RouteId::ApiDiagReset => system::handle_diag_reset(),
        RouteId::ApiSpeedtest => system::handle_speedtest(),
        RouteId::ApiToolboxDiag => system::handle_toolbox_diag(),
        RouteId::ApiHdmiList => system::handle_hdmi_list(),
        RouteId::ApiHaStatus => system::handle_ha_status(),
        RouteId::ApiHaConfig => system::handle_ha_config(req),
        RouteId::ApiHaEntities => system::handle_ha_entities(),
        RouteId::ApiHaToggle => system::handle_ha_toggle(req),
        RouteId::ApiVpnStatus => system::handle_vpn_status(),
        RouteId::ApiVpnSwitch => system::handle_vpn_switch(req),
        RouteId::ApiVpnConfig => system::handle_vpn_config(req),
        RouteId::ApiSleepStatus => system::handle_sleep_status(),
        RouteId::ApiSleepSet => system::handle_sleep_set(req),
        RouteId::ApiAccountsList => system::handle_accounts_list(),
        RouteId::ApiAccountsAdd => system::handle_accounts_add(req),
        RouteId::ApiAccountsRemove => system::handle_accounts_remove(req),
        RouteId::ApiTilesList => system::handle_tiles_list(),
        RouteId::ApiTilesSet => system::handle_tiles_set(req),
        RouteId::ApiTilesHide => system::handle_tiles_hide(req),
        RouteId::ApiTilesMove => system::handle_tiles_move(req),
        RouteId::ApiTilesReset => system::handle_tiles_reset(),
        RouteId::ApiBootStatus => system::handle_boot_status(),
        RouteId::ApiBootSet => system::handle_boot_set(req),
        RouteId::ApiListGet => system::handle_list_get(req),
        RouteId::ApiListAdd => system::handle_list_add(req),
        RouteId::ApiListToggle => system::handle_list_toggle(req),
        RouteId::ApiListClear => system::handle_list_clear(req),
        RouteId::ApiPostitGet => system::handle_postit_get(),
        RouteId::ApiPostitSet => system::handle_postit_set(req),
        RouteId::ApiClipboardGet => system::handle_clipboard_get(),
        RouteId::ApiClipboardSetGet => system::handle_clipboard_set_get(req),
        RouteId::ApiClipboardPost => system::handle_clipboard_post(req),
        RouteId::ApiRulesList => system::handle_rules_list(),
        RouteId::ApiRulesAdd => system::handle_rules_add(req),
        RouteId::ApiRulesClear => system::handle_rules_clear(),
        RouteId::ApiRulesEval => system::handle_rules_eval(req, peer_ip, stored_pin, kiosk_active),
        RouteId::ApiRitualInfo => system::handle_ritual_info(),
        RouteId::ApiRitualRun => system::handle_ritual_run(req),
        RouteId::ApiIntent => system::handle_intent(req),
        RouteId::ApiAlarm => system::handle_alarm(req),
        RouteId::ApiPatina => system::handle_patina(req, peer_ip, stored_pin, kiosk_active),
        RouteId::ApiShaderValidate => system::handle_shader_validate(req),
        RouteId::ApiDisplayCalibration => {
            system::handle_display_calibration(req, peer_ip, stored_pin, kiosk_active)
        }
        RouteId::ApiModules90List => system::handle_modules90_list(),
        RouteId::ApiModules90Toggle => system::handle_modules90_toggle(req),
        RouteId::ApiWol => system::handle_wol(req),
        RouteId::ApiWledIp => system::handle_wled_ip(req, peer_ip, stored_pin, kiosk_active),
        RouteId::ApiKbd => system::handle_kbd(req),
        RouteId::ApiTextPost => system::handle_text_post(req),
        RouteId::ApiTouchPost => system::handle_touch_post(req),
        RouteId::ApiNotify => system::handle_notify(req),
        RouteId::ApiRecent => system::handle_recent(),
        RouteId::ApiAppsInstalled => system::handle_apps_installed(),
        RouteId::ApiWatchNext => system::handle_watch_next(),
        RouteId::ApiSolarSky => system::handle_solar_sky(),
        RouteId::ApiCityGet => system::handle_city_get(),
        RouteId::CitySet => system::handle_city_set(req),
        RouteId::ApiPrefsGet => system::handle_prefs_get(),
        RouteId::PrefsLang => system::handle_prefs_lang(req),
        RouteId::PrefsHdmi => system::handle_prefs_hdmi(req),
        RouteId::PrefsOnboarding => system::handle_prefs_onboarding(req),
        RouteId::ApiGeminiStatus => system::handle_gemini_status(),
        RouteId::ApiGeminiKey => system::handle_gemini_key(req),
        RouteId::ApiGeminiCmd => system::handle_gemini_cmd(req),
        RouteId::ApiDebloatScan => system::handle_debloat_scan(),
        RouteId::ApiLinksList => system::handle_links_list(),
        RouteId::ApiLinksSet => system::handle_links_set(req),
        RouteId::ApiSceneMacro => system::handle_scene_macro(req),
        RouteId::ApiModulePrefsGet => system::handle_module_prefs_get(),
        RouteId::ApiModulePrefsSet => system::handle_module_prefs_set(req),
        RouteId::ApiI18n => system::handle_i18n(req),
        RouteId::ApiDiagBundle => system::handle_diag_bundle(),
        RouteId::ApiOtaVerify => files::handle_ota_verify(req),
        RouteId::ApiSubtitlesLoad => media::handle_subtitles_load(req),
        RouteId::ApiSubtitlesOffset => media::handle_subtitles_offset(req),
        RouteId::ApiSubtitlesStatus => media::handle_subtitles_status(),
        RouteId::StudioHtml => files::handle_studio_html(),
        RouteId::ApiThemeValidate => files::handle_theme_validate(req),
        RouteId::ApiPipCamera => media::handle_pip_camera(req),
        RouteId::ApiVaultSeal => files::handle_vault_seal(req),
        RouteId::ApiCloudGamepass => media::handle_cloud_gamepass(req),
        RouteId::ApiDoomStatus => doom::handle_doom_status(),
        RouteId::ApiDoomConfig => doom::handle_doom_config(req),
        RouteId::ApiDoomMods => doom::handle_doom_mods(),
        RouteId::ApiDoomModsToggle => doom::handle_doom_mods_toggle(req),
        RouteId::ApiDoomMap => doom::handle_doom_map(req),
        RouteId::ApiDoomQuicksave => doom::handle_doom_quicksave(),
        RouteId::ApiDoomQuickload => doom::handle_doom_quickload(),
        RouteId::ApiDoomExternal => doom::handle_doom_external_route(req),
        RouteId::ApiSubtitlesCue => media::handle_subtitles_cue(req),
        RouteId::ApiRetroStatus => media::handle_retro_status(),
        RouteId::ApiRetroRewind => media::handle_retro_rewind(),
    };
    DispatchOutcome::Respond(resp)
}
