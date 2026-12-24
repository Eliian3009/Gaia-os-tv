//! GAIA-TV OS — Routeur HTTP `:8080` typé (`src/http/router.rs`, Lot 9.2).
//! Associe `(Method, chemin)` via `HashMap` statique + table de préfixes paramétrés.
//! Aucun `contains` sur la requête brute : le corps ou les en-têtes ne peuvent jamais déclencher une route.

use crate::http::request::{BodyReadPolicy, Method};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RouteMeta {
    pub mutating: bool,
    pub kiosk_locked: bool,
    pub auth_exempt: bool,
    pub body_policy: BodyReadPolicy,
}

impl RouteMeta {
    pub const fn read_only() -> Self {
        Self {
            mutating: false,
            kiosk_locked: false,
            auth_exempt: false,
            body_policy: BodyReadPolicy::StreamOrEmpty,
        }
    }

    pub const fn read_only_kiosk() -> Self {
        Self {
            mutating: false,
            kiosk_locked: true,
            auth_exempt: false,
            body_policy: BodyReadPolicy::StreamOrEmpty,
        }
    }

    pub const fn mutating_get() -> Self {
        Self {
            mutating: true,
            kiosk_locked: false,
            auth_exempt: false,
            body_policy: BodyReadPolicy::StreamOrEmpty,
        }
    }

    pub const fn mutating_get_kiosk() -> Self {
        Self {
            mutating: true,
            kiosk_locked: true,
            auth_exempt: false,
            body_policy: BodyReadPolicy::StreamOrEmpty,
        }
    }

    pub const fn mutating_post(max_body: usize) -> Self {
        Self {
            mutating: true,
            kiosk_locked: false,
            auth_exempt: false,
            body_policy: BodyReadPolicy::Buffered(max_body),
        }
    }

    pub const fn mutating_post_kiosk(max_body: usize) -> Self {
        Self {
            mutating: true,
            kiosk_locked: true,
            auth_exempt: false,
            body_policy: BodyReadPolicy::Buffered(max_body),
        }
    }

    pub const fn streaming_post_kiosk() -> Self {
        Self {
            mutating: true,
            kiosk_locked: true,
            auth_exempt: false,
            body_policy: BodyReadPolicy::StreamOrEmpty,
        }
    }

    pub const fn auth_endpoint(max_body: usize) -> Self {
        Self {
            mutating: true,
            kiosk_locked: false,
            auth_exempt: true,
            body_policy: BodyReadPolicy::Buffered(max_body),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum RouteId {
    // Pages HTML & PWA
    HomeHtml,
    ManifestWebmanifest,
    GamepadHtml,
    DiagHtml,
    NetstreamHtml,

    // Auth & Kiosque
    ApiPinGetNotAllowed,
    ApiPinSet,
    ApiAuthStatus,
    ApiAuthLogin,
    ApiAuthLogout,
    ApiKioskStatus,
    ApiKioskSet,

    // Navigation D-Pad, Scènes, Globe, Convar & Lancement
    NavCmd(u32),
    NavHome,
    NavHdmi(u8),
    NavGlobeCountry,
    WorldmapContinent,
    GlobeCountry,
    GlobeModeSystem,
    GlobeModeEarth,
    Solar,
    CmdLegacy,
    ResumeLegacy,
    CalibToggle,
    Convar,
    LaunchGame,

    // Média, AirPlay, RAOP, Audio, Cast, Queue, DLNA
    ApiCastHistory,
    ApiCast,
    ApiQueueList,
    ApiQueueAdd,
    ApiQueueNext,
    ApiQueueRemove,
    ApiQueueClear,
    ApiAirplayStatus,
    ApiAirplayStop,
    ApiRaopStatus,
    ApiRaopArtwork,
    ApiDlnaDiscover,
    ApiDlnaBrowse,
    ApiNetstreamSubnets,
    ApiNetstreamScan,
    ApiNetstreamProbe,
    ApiAudioContent,
    ApiAudioSweep,
    ApiAudioGlobalDrc,
    ApiAudioStatus,
    ApiRadioList,
    ApiRadioPlay,
    ApiMediaScan,
    ApiMediaOpen,
    ApiVol,
    ApiVoice,
    ApiPip,
    ApiResume,
    ApiHandoff,
    ApiIptvSet,

    // Fichiers, Store, Saves, Thèmes, Backup
    ApiDrop,
    ApiUpload,
    ApiRoms,
    ApiSaves,
    ApiSavesThumb,
    ApiFreedoom,
    ApiFreedoomInstall,
    ApiStoreList,
    ApiStoreStatus,
    ApiStoreDl,
    ApiLaunchPath,
    ApiScreensaverPhotos,
    ApiThemesPacks,
    ApiBackupExport,
    ApiBackupImport,
    ApiUsbStatus,

    // Système, SSE, WS, Domotique, VPN, Préférences, Règles
    ApiStatus,
    ApiHealth,
    ApiTelemetry,
    ApiEventsSse,
    WebSocketUpgrade,
    ApiStates,
    ApiConvars,
    ApiLogs,
    ApiDiagJson,
    ApiDiagReset,
    ApiSpeedtest,
    ApiToolboxDiag,
    ApiHdmiList,
    ApiHaStatus,
    ApiHaConfig,
    ApiHaEntities,
    ApiHaToggle,
    ApiVpnStatus,
    ApiVpnSwitch,
    ApiVpnConfig,
    ApiSleepStatus,
    ApiSleepSet,
    ApiAccountsList,
    ApiAccountsAdd,
    ApiAccountsRemove,
    ApiTilesList,
    ApiTilesSet,
    ApiTilesHide,
    ApiTilesMove,
    ApiTilesReset,
    ApiBootStatus,
    ApiBootSet,
    ApiListGet,
    ApiListAdd,
    ApiListToggle,
    ApiListClear,
    ApiPostitGet,
    ApiPostitSet,
    ApiClipboardGet,
    ApiClipboardSetGet,
    ApiClipboardPost,
    ApiRulesList,
    ApiRulesAdd,
    ApiRulesClear,
    ApiRulesEval,
    ApiRitualInfo,
    ApiRitualRun,
    ApiIntent,
    ApiAlarm,
    ApiPatina,
    ApiShaderValidate,
    ApiDisplayCalibration,
    ApiModules90List,
    ApiModules90Toggle,
    ApiWol,
    ApiWledIp,
    ApiKbd,
    ApiTextPost,
    ApiTouchPost,
    ApiNotify,
    ApiRecent,
    ApiAppsInstalled,
    ApiWatchNext,
    ApiSolarSky,
    ApiCityGet,
    CitySet,
    ApiPrefsGet,
    PrefsLang,
    PrefsHdmi,
    PrefsOnboarding,
    ApiGeminiStatus,
    ApiGeminiKey,
    ApiGeminiCmd,
    ApiDebloatScan,
    ApiLinksList,
    ApiLinksSet,
    ApiSceneMacro,
    ApiModulePrefsGet,
    ApiModulePrefsSet,
    ApiI18n,
    ApiDiagBundle,
    ApiOtaVerify,
    ApiSubtitlesLoad,
    ApiSubtitlesOffset,
    ApiSubtitlesStatus,
    StudioHtml,
    ApiThemeValidate,
    ApiPipCamera,
    ApiVaultSeal,
    ApiCloudGamepass,
    ApiDoomStatus,
    ApiDoomConfig,
    ApiDoomMods,
    ApiDoomModsToggle,
    ApiDoomMap,
    ApiDoomQuicksave,
    ApiDoomQuickload,
    ApiDoomExternal,
    ApiSubtitlesCue,
    ApiRetroStatus,
    ApiRetroRewind,
}

#[derive(Copy, Clone, Debug)]
pub struct ResolvedRoute<'a> {
    pub id: RouteId,
    pub meta: RouteMeta,
    pub param: &'a str,
}

struct PrefixEntry {
    method: Method,
    prefix: &'static str,
    id: RouteId,
    meta: RouteMeta,
}

pub struct Router {
    exact: HashMap<(Method, &'static str), (RouteId, RouteMeta)>,
    prefixes: Vec<PrefixEntry>,
}

impl Router {
    pub fn build() -> Self {
        let mut exact = HashMap::with_capacity(160);
        let mut add = |m: Method, path: &'static str, id: RouteId, meta: RouteMeta| {
            exact.insert((m, path), (id, meta));
        };

        let ro = RouteMeta::read_only();
        let ro_k = RouteMeta::read_only_kiosk();
        let mg = RouteMeta::mutating_get();
        let mg_k = RouteMeta::mutating_get_kiosk();

        // Pages HTML & PWA
        add(Method::Get, "/", RouteId::HomeHtml, ro);
        add(Method::Get, "/index.html", RouteId::HomeHtml, ro);
        add(Method::Get, "/manifest.webmanifest", RouteId::ManifestWebmanifest, ro);
        add(Method::Get, "/gamepad", RouteId::GamepadHtml, ro);
        add(Method::Get, "/diag", RouteId::DiagHtml, ro);
        add(Method::Get, "/netstream", RouteId::NetstreamHtml, ro);

        // Auth & Kiosque
        add(Method::Get, "/api/pin", RouteId::ApiPinGetNotAllowed, ro);
        add(Method::Post, "/api/pin", RouteId::ApiPinSet, RouteMeta::mutating_post_kiosk(4096));
        add(Method::Get, "/api/auth/status", RouteId::ApiAuthStatus, ro);
        add(Method::Post, "/api/auth/login", RouteId::ApiAuthLogin, RouteMeta::auth_endpoint(4096));
        add(Method::Post, "/api/auth/logout", RouteId::ApiAuthLogout, RouteMeta::auth_endpoint(1024));
        add(Method::Get, "/api/kiosk/status", RouteId::ApiKioskStatus, ro);
        add(Method::Get, "/api/kiosk", RouteId::ApiKioskSet, mg);

        // Navigation D-Pad & Scènes
        add(Method::Get, "/nav/home", RouteId::NavHome, ro);
        add(Method::Get, "/nav/left", RouteId::NavCmd(1), ro);
        add(Method::Get, "/nav/right", RouteId::NavCmd(2), ro);
        add(Method::Get, "/nav/up", RouteId::NavCmd(3), ro);
        add(Method::Get, "/nav/down", RouteId::NavCmd(4), ro);
        add(Method::Get, "/nav/ok", RouteId::NavCmd(5), ro);
        add(Method::Get, "/nav/seal", RouteId::NavCmd(6), ro);
        add(Method::Get, "/nav/back", RouteId::NavCmd(9), ro);
        add(Method::Get, "/nav/doom1", RouteId::NavCmd(10), ro);
        add(Method::Get, "/nav/menu", RouteId::NavCmd(11), ro);
        add(Method::Get, "/nav/quality", RouteId::NavCmd(12), ro);
        add(Method::Get, "/nav/hub", RouteId::NavCmd(14), ro);
        add(Method::Get, "/nav/filter", RouteId::NavCmd(15), ro);
        add(Method::Get, "/nav/radial", RouteId::NavCmd(16), ro);
        add(Method::Get, "/nav/chalk", RouteId::NavCmd(17), ro);
        add(Method::Get, "/nav/lib", RouteId::NavCmd(18), ro);
        add(Method::Get, "/nav/night", RouteId::NavCmd(19), ro);
        add(Method::Get, "/nav/scene/retro", RouteId::NavCmd(20), ro);
        add(Method::Get, "/nav/scene/cinema", RouteId::NavCmd(21), ro);
        add(Method::Get, "/nav/scene/night", RouteId::NavCmd(22), ro);
        add(Method::Get, "/nav/scene/standard", RouteId::NavCmd(23), ro);
        add(Method::Get, "/nav/globe", RouteId::NavCmd(24), ro);
        add(Method::Get, "/nav/globe/zoom_in", RouteId::NavCmd(25), ro);
        add(Method::Get, "/nav/globe/zoom_out", RouteId::NavCmd(26), ro);
        add(Method::Get, "/nav/globe/next", RouteId::NavCmd(27), ro);
        add(Method::Get, "/nav/globe/prev", RouteId::NavCmd(28), ro);
        add(Method::Get, "/nav/worldmap", RouteId::NavCmd(35), ro);
        add(Method::Get, "/nav/ctx", RouteId::NavCmd(37), ro);
        add(Method::Get, "/nav/hdmi/1", RouteId::NavHdmi(1), ro);
        add(Method::Get, "/nav/hdmi/2", RouteId::NavHdmi(2), ro);
        add(Method::Get, "/nav/hdmi/3", RouteId::NavHdmi(3), ro);
        add(Method::Get, "/globe/mode/system", RouteId::GlobeModeSystem, ro);
        add(Method::Get, "/globe/mode/earth", RouteId::GlobeModeEarth, ro);
        add(Method::Get, "/solar", RouteId::Solar, ro);
        add(Method::Get, "/cmd", RouteId::CmdLegacy, ro);
        add(Method::Get, "/resume", RouteId::ResumeLegacy, ro);
        add(Method::Get, "/calib/toggle", RouteId::CalibToggle, mg);
        add(Method::Get, "/convar", RouteId::Convar, mg_k);

        // Média, AirPlay, RAOP, Audio, Cast, Queue, DLNA
        add(Method::Get, "/api/cast/history", RouteId::ApiCastHistory, ro);
        add(Method::Get, "/api/cast", RouteId::ApiCast, mg);
        add(Method::Get, "/api/queue", RouteId::ApiQueueList, ro);
        add(Method::Get, "/api/queue/add", RouteId::ApiQueueAdd, mg);
        add(Method::Get, "/api/queue/next", RouteId::ApiQueueNext, mg);
        add(Method::Get, "/api/queue/remove", RouteId::ApiQueueRemove, mg);
        add(Method::Get, "/api/queue/clear", RouteId::ApiQueueClear, mg);
        add(Method::Get, "/api/airplay/status", RouteId::ApiAirplayStatus, ro);
        add(Method::Get, "/api/airplay/stop", RouteId::ApiAirplayStop, mg);
        add(Method::Get, "/api/raop/status", RouteId::ApiRaopStatus, ro);
        add(Method::Get, "/api/raop/artwork", RouteId::ApiRaopArtwork, ro);
        add(Method::Get, "/api/dlna", RouteId::ApiDlnaDiscover, ro);
        add(Method::Get, "/api/dlna/browse", RouteId::ApiDlnaBrowse, ro);
        add(Method::Get, "/api/netstream/subnets", RouteId::ApiNetstreamSubnets, ro);
        add(Method::Get, "/api/netstream/scan", RouteId::ApiNetstreamScan, ro);
        add(Method::Get, "/api/netstream/probe", RouteId::ApiNetstreamProbe, ro);
        add(Method::Get, "/api/audio/content", RouteId::ApiAudioContent, mg);
        add(Method::Get, "/api/audio/sweep", RouteId::ApiAudioSweep, mg);
        add(Method::Get, "/api/audio/global_drc", RouteId::ApiAudioGlobalDrc, mg);
        add(Method::Get, "/api/audio/status", RouteId::ApiAudioStatus, ro);
        add(Method::Get, "/api/radio/list", RouteId::ApiRadioList, ro);
        add(Method::Get, "/api/radio/play", RouteId::ApiRadioPlay, mg);
        add(Method::Get, "/api/media/scan", RouteId::ApiMediaScan, ro);
        add(Method::Get, "/api/media/open", RouteId::ApiMediaOpen, mg);
        add(Method::Get, "/api/vol", RouteId::ApiVol, mg);
        add(Method::Get, "/api/voice", RouteId::ApiVoice, mg);
        add(Method::Get, "/api/pip", RouteId::ApiPip, mg);
        add(Method::Get, "/api/resume", RouteId::ApiResume, mg);
        add(Method::Get, "/api/handoff", RouteId::ApiHandoff, mg);
        add(Method::Post, "/api/handoff", RouteId::ApiHandoff, RouteMeta::mutating_post(8192));
        add(Method::Post, "/api/iptv/set", RouteId::ApiIptvSet, RouteMeta::mutating_post_kiosk(256 * 1024));

        // Fichiers, Store, Saves, Thèmes, Backup
        add(Method::Post, "/api/drop", RouteId::ApiDrop, RouteMeta::mutating_post_kiosk(16 * 1024 * 1024));
        add(Method::Post, "/api/upload", RouteId::ApiUpload, RouteMeta::streaming_post_kiosk());
        add(Method::Get, "/api/roms", RouteId::ApiRoms, ro);
        add(Method::Get, "/api/saves", RouteId::ApiSaves, ro);
        add(Method::Get, "/api/saves/thumb", RouteId::ApiSavesThumb, ro);
        add(Method::Get, "/api/freedoom", RouteId::ApiFreedoom, ro);
        add(Method::Get, "/api/freedoom/install", RouteId::ApiFreedoomInstall, mg);
        add(Method::Get, "/api/store", RouteId::ApiStoreList, ro);
        add(Method::Get, "/api/store/status", RouteId::ApiStoreStatus, ro);
        add(Method::Get, "/api/store/dl", RouteId::ApiStoreDl, mg);
        add(Method::Get, "/api/launch_path", RouteId::ApiLaunchPath, mg);
        add(Method::Get, "/api/screensaver/photos", RouteId::ApiScreensaverPhotos, ro);
        add(Method::Get, "/api/themes/packs", RouteId::ApiThemesPacks, ro);
        add(Method::Get, "/api/backup/export", RouteId::ApiBackupExport, ro);
        add(Method::Post, "/api/backup/import", RouteId::ApiBackupImport, RouteMeta::mutating_post(64 * 1024));
        add(Method::Get, "/api/usb/status", RouteId::ApiUsbStatus, ro);

        // Système, SSE, WS, Domotique, VPN, Préférences, Règles
        add(Method::Get, "/api/status", RouteId::ApiStatus, ro);
        add(Method::Get, "/status", RouteId::ApiStatus, ro);
        add(Method::Get, "/api/health", RouteId::ApiHealth, ro);
        add(Method::Get, "/api/telemetry", RouteId::ApiTelemetry, ro);
        add(Method::Get, "/api/events", RouteId::ApiEventsSse, ro);
        add(Method::Get, "/ws", RouteId::WebSocketUpgrade, mg);
        add(Method::Get, "/api/states", RouteId::ApiStates, ro);
        add(Method::Get, "/api/convars", RouteId::ApiConvars, ro);
        add(Method::Get, "/api/logs", RouteId::ApiLogs, ro);
        add(Method::Get, "/api/diag", RouteId::ApiDiagJson, ro);
        add(Method::Get, "/api/diag/reset", RouteId::ApiDiagReset, mg);
        add(Method::Get, "/api/speedtest", RouteId::ApiSpeedtest, ro);
        add(Method::Get, "/api/toolbox/diag", RouteId::ApiToolboxDiag, ro);
        add(Method::Get, "/api/hdmi", RouteId::ApiHdmiList, ro);
        add(Method::Get, "/api/ha/status", RouteId::ApiHaStatus, ro_k);
        add(Method::Post, "/api/ha/config", RouteId::ApiHaConfig, RouteMeta::mutating_post_kiosk(8192));
        add(Method::Get, "/api/ha/entities", RouteId::ApiHaEntities, ro_k);
        add(Method::Get, "/api/ha/toggle", RouteId::ApiHaToggle, mg_k);
        add(Method::Get, "/api/vpn/status", RouteId::ApiVpnStatus, ro_k);
        add(Method::Get, "/api/vpn/switch", RouteId::ApiVpnSwitch, mg_k);
        add(Method::Post, "/api/vpn/config", RouteId::ApiVpnConfig, RouteMeta::mutating_post_kiosk(16 * 1024));
        add(Method::Get, "/api/sleep/status", RouteId::ApiSleepStatus, ro);
        add(Method::Get, "/api/sleep", RouteId::ApiSleepSet, mg);
        add(Method::Get, "/api/accounts", RouteId::ApiAccountsList, ro);
        add(Method::Get, "/api/accounts/add", RouteId::ApiAccountsAdd, mg);
        add(Method::Get, "/api/accounts/remove", RouteId::ApiAccountsRemove, mg);
        add(Method::Get, "/api/tiles", RouteId::ApiTilesList, ro);
        add(Method::Get, "/api/tiles/set", RouteId::ApiTilesSet, mg);
        add(Method::Get, "/api/tiles/hide", RouteId::ApiTilesHide, mg);
        add(Method::Get, "/api/tiles/move", RouteId::ApiTilesMove, mg);
        add(Method::Get, "/api/tiles/reset", RouteId::ApiTilesReset, mg);
        add(Method::Get, "/api/boot_status", RouteId::ApiBootStatus, ro);
        add(Method::Get, "/api/boot", RouteId::ApiBootSet, mg);
        add(Method::Get, "/api/list", RouteId::ApiListGet, ro);
        add(Method::Get, "/api/list/add", RouteId::ApiListAdd, mg);
        add(Method::Get, "/api/list/toggle", RouteId::ApiListToggle, mg);
        add(Method::Get, "/api/list/clear", RouteId::ApiListClear, mg);
        add(Method::Get, "/api/postit", RouteId::ApiPostitGet, ro);
        add(Method::Get, "/api/postit/set", RouteId::ApiPostitSet, mg);
        add(Method::Get, "/api/clipboard", RouteId::ApiClipboardGet, ro);
        add(Method::Get, "/api/clipboard/set", RouteId::ApiClipboardSetGet, mg);
        add(Method::Post, "/api/clipboard", RouteId::ApiClipboardPost, RouteMeta::mutating_post(16 * 1024));
        add(Method::Get, "/api/rules", RouteId::ApiRulesList, ro);
        add(Method::Get, "/api/rules/add", RouteId::ApiRulesAdd, mg);
        add(Method::Get, "/api/rules/clear", RouteId::ApiRulesClear, mg);
        add(Method::Get, "/api/rules/eval", RouteId::ApiRulesEval, ro);
        add(Method::Get, "/api/ritual", RouteId::ApiRitualInfo, ro);
        add(Method::Get, "/api/ritual/run", RouteId::ApiRitualRun, mg);
        add(Method::Get, "/api/intent", RouteId::ApiIntent, mg);
        add(Method::Get, "/api/alarm", RouteId::ApiAlarm, mg);
        add(Method::Get, "/api/patina", RouteId::ApiPatina, ro);
        add(Method::Post, "/api/shader/validate", RouteId::ApiShaderValidate, RouteMeta::mutating_post(64 * 1024));
        add(Method::Get, "/api/display/calibration", RouteId::ApiDisplayCalibration, ro);
        add(Method::Get, "/api/modules90", RouteId::ApiModules90List, ro);
        add(Method::Get, "/api/modules90/toggle", RouteId::ApiModules90Toggle, mg);
        add(Method::Get, "/api/wol", RouteId::ApiWol, mg);
        add(Method::Get, "/api/wled/ip", RouteId::ApiWledIp, ro);
        add(Method::Get, "/api/kbd", RouteId::ApiKbd, mg);
        add(Method::Post, "/api/text", RouteId::ApiTextPost, RouteMeta::mutating_post(16 * 1024));
        add(Method::Post, "/api/touch", RouteId::ApiTouchPost, RouteMeta::mutating_post(4096));
        add(Method::Get, "/api/notify", RouteId::ApiNotify, mg);
        add(Method::Get, "/api/recent", RouteId::ApiRecent, ro);
        add(Method::Get, "/api/apps/installed", RouteId::ApiAppsInstalled, ro);
        add(Method::Get, "/api/watch_next", RouteId::ApiWatchNext, ro);
        add(Method::Get, "/api/solar/sky", RouteId::ApiSolarSky, ro);
        add(Method::Get, "/api/city", RouteId::ApiCityGet, ro);
        add(Method::Get, "/city/set", RouteId::CitySet, mg);
        add(Method::Get, "/api/prefs", RouteId::ApiPrefsGet, ro);
        add(Method::Get, "/prefs/lang", RouteId::PrefsLang, mg);
        add(Method::Get, "/prefs/hdmi", RouteId::PrefsHdmi, mg);
        add(Method::Get, "/prefs/onboarding", RouteId::PrefsOnboarding, mg);
        add(Method::Get, "/api/gemini/status", RouteId::ApiGeminiStatus, ro);
        add(Method::Post, "/api/gemini/key", RouteId::ApiGeminiKey, RouteMeta::mutating_post(4096));
        add(Method::Get, "/api/gemini/cmd", RouteId::ApiGeminiCmd, mg);
        add(Method::Get, "/api/debloat/scan", RouteId::ApiDebloatScan, ro);
        add(Method::Get, "/api/links", RouteId::ApiLinksList, ro);
        add(Method::Get, "/api/links/set", RouteId::ApiLinksSet, mg);
        add(Method::Get, "/api/scene", RouteId::ApiSceneMacro, mg);
        add(Method::Get, "/api/module_prefs", RouteId::ApiModulePrefsGet, ro);
        add(Method::Get, "/api/module_prefs/set", RouteId::ApiModulePrefsSet, mg);
        add(Method::Get, "/api/i18n", RouteId::ApiI18n, ro);
        add(Method::Get, "/api/diag/bundle", RouteId::ApiDiagBundle, ro);
        add(Method::Post, "/api/ota/verify", RouteId::ApiOtaVerify, RouteMeta::mutating_post_kiosk(4096));
        add(Method::Post, "/api/subtitles/load", RouteId::ApiSubtitlesLoad, RouteMeta::mutating_post(512 * 1024));
        add(Method::Get, "/api/subtitles/offset", RouteId::ApiSubtitlesOffset, mg);
        add(Method::Get, "/api/subtitles/status", RouteId::ApiSubtitlesStatus, ro);
        add(Method::Get, "/api/subtitles/cue", RouteId::ApiSubtitlesCue, ro);
        add(Method::Get, "/api/retro/status", RouteId::ApiRetroStatus, ro);
        add(Method::Get, "/api/retro/rewind", RouteId::ApiRetroRewind, mg);
        add(Method::Get, "/studio", RouteId::StudioHtml, ro);
        add(Method::Post, "/api/theme/validate", RouteId::ApiThemeValidate, RouteMeta::mutating_post(64 * 1024));
        add(Method::Post, "/api/pip/camera", RouteId::ApiPipCamera, RouteMeta::mutating_post_kiosk(4096));
        add(Method::Post, "/api/vault/seal", RouteId::ApiVaultSeal, RouteMeta::mutating_post_kiosk(64 * 1024));
        add(Method::Get, "/api/cloud/gamepass", RouteId::ApiCloudGamepass, mg);
        add(Method::Get, "/api/doom/status", RouteId::ApiDoomStatus, ro);
        add(Method::Get, "/api/doom/config", RouteId::ApiDoomConfig, mg);
        add(Method::Get, "/api/doom/mods", RouteId::ApiDoomMods, ro);
        add(Method::Get, "/api/doom/mods/toggle", RouteId::ApiDoomModsToggle, mg);
        add(Method::Get, "/api/doom/map", RouteId::ApiDoomMap, mg);
        add(Method::Get, "/api/doom/quicksave", RouteId::ApiDoomQuicksave, mg);
        add(Method::Get, "/api/doom/quickload", RouteId::ApiDoomQuickload, mg);
        add(Method::Get, "/api/doom/external", RouteId::ApiDoomExternal, mg);

        let prefixes = vec![
            PrefixEntry {
                method: Method::Get,
                prefix: "/nav/globe/country/",
                id: RouteId::NavGlobeCountry,
                meta: ro,
            },
            PrefixEntry {
                method: Method::Get,
                prefix: "/worldmap/continent/",
                id: RouteId::WorldmapContinent,
                meta: ro,
            },
            PrefixEntry {
                method: Method::Get,
                prefix: "/globe/country/",
                id: RouteId::GlobeCountry,
                meta: ro,
            },
            PrefixEntry {
                method: Method::Get,
                prefix: "/launch/game/",
                id: RouteId::LaunchGame,
                meta: mg,
            },
        ];

        Self { exact, prefixes }
    }

    pub fn resolve<'a>(&self, method: Method, path: &'a str) -> Option<ResolvedRoute<'a>> {
        if let Some(&(id, meta)) = self.exact.get(&(method, path)) {
            return Some(ResolvedRoute {
                id,
                meta,
                param: "",
            });
        }
        for entry in &self.prefixes {
            if entry.method == method {
                if let Some(rest) = path.strip_prefix(entry.prefix) {
                    if !rest.is_empty() && !rest.contains('/') {
                        return Some(ResolvedRoute {
                            id: entry.id,
                            meta: entry.meta,
                            param: rest,
                        });
                    }
                }
            }
        }
        None
    }

    pub fn body_policy_for(&self, method: Method, path: &str) -> BodyReadPolicy {
        self.resolve(method, path)
            .map(|r| r.meta.body_policy)
            .unwrap_or(BodyReadPolicy::StreamOrEmpty)
    }

    pub fn route_count(&self) -> usize {
        self.exact.len() + self.prefixes.len()
    }
}

static GLOBAL_ROUTER: OnceLock<Router> = OnceLock::new();

pub fn global_router() -> &'static Router {
    GLOBAL_ROUTER.get_or_init(Router::build)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::request::Request;
    use std::io::{self, Read, Write};

    struct MemStream(Vec<u8>, usize);
    impl Read for MemStream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let rem = self.0.len().saturating_sub(self.1);
            let n = rem.min(buf.len());
            buf[..n].copy_from_slice(&self.0[self.1..self.1 + n]);
            self.1 += n;
            Ok(n)
        }
    }
    impl Write for MemStream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn body_or_header_containing_get_nav_left_never_hijacks_route() {
        let router = global_router();
        assert!(router.route_count() >= 145);

        let evil_body = b"GET /nav/left HTTP/1.1\r\nGET /convar?set=gaia_blackout&val=1\r\n";
        let raw = format!(
            "POST /api/drop?name=payload.png HTTP/1.1\r\nHost: 192.168.2.16:8080\r\nX-Note: GET /nav/left\r\nContent-Length: {}\r\n\r\n",
            evil_body.len()
        );
        let mut bytes = raw.into_bytes();
        bytes.extend_from_slice(evil_body);

        let mut stream = MemStream(bytes, 0);
        let req = Request::read_from_stream(&mut stream, |m, p| router.body_policy_for(m, p))
            .expect("valid request");

        let resolved = router
            .resolve(req.method, &req.path)
            .expect("resolved /api/drop");
        assert_eq!(resolved.id, RouteId::ApiDrop);
        assert!(resolved.meta.mutating);
        assert!(resolved.meta.kiosk_locked);
    }

    #[test]
    fn resolves_parameterized_prefixes_and_rejects_unknown_paths() {
        let router = global_router();

        let g = router.resolve(Method::Get, "/nav/globe/country/14").unwrap();
        assert_eq!(g.id, RouteId::NavGlobeCountry);
        assert_eq!(g.param, "14");

        let lg = router.resolve(Method::Get, "/launch/game/5").unwrap();
        assert_eq!(lg.id, RouteId::LaunchGame);
        assert_eq!(lg.param, "5");
        assert!(lg.meta.mutating);

        let pin_get = router.resolve(Method::Get, "/api/pin").unwrap();
        assert_eq!(pin_get.id, RouteId::ApiPinGetNotAllowed);

        assert!(router.resolve(Method::Get, "/unknown/route").is_none());
    }

    #[test]
    fn resolves_lot13_i18n_and_telemetry_routes_as_public_readonly() {
        let router = global_router();
        let i18n = router.resolve(Method::Get, "/api/i18n").expect("i18n route");
        assert_eq!(i18n.id, RouteId::ApiI18n);
        assert!(!i18n.meta.mutating);

        let tele = router.resolve(Method::Get, "/api/telemetry").expect("telemetry route");
        assert_eq!(tele.id, RouteId::ApiTelemetry);
        assert!(!tele.meta.mutating);

        let gp = router.resolve(Method::Get, "/api/cloud/gamepass").expect("gamepass route");
        assert_eq!(gp.id, RouteId::ApiCloudGamepass);
        assert!(gp.meta.mutating);

        let ds = router.resolve(Method::Get, "/api/doom/status").expect("doom status");
        assert_eq!(ds.id, RouteId::ApiDoomStatus);
        assert!(!ds.meta.mutating);

        let dc = router.resolve(Method::Get, "/api/doom/config").expect("doom config");
        assert_eq!(dc.id, RouteId::ApiDoomConfig);
        assert!(dc.meta.mutating);

        let dm = router.resolve(Method::Get, "/api/doom/mods").expect("doom mods");
        assert_eq!(dm.id, RouteId::ApiDoomMods);
        assert!(!dm.meta.mutating);

        let sc = router.resolve(Method::Get, "/api/subtitles/cue").expect("subtitles cue");
        assert_eq!(sc.id, RouteId::ApiSubtitlesCue);
        assert!(!sc.meta.mutating);

        let rs = router.resolve(Method::Get, "/api/retro/status").expect("retro status");
        assert_eq!(rs.id, RouteId::ApiRetroStatus);
        assert!(!rs.meta.mutating);

        let rr = router.resolve(Method::Get, "/api/retro/rewind").expect("retro rewind");
        assert_eq!(rr.id, RouteId::ApiRetroRewind);
        assert!(rr.meta.mutating);
    }

    #[test]
    fn enforces_http_method_separation_for_mutating_endpoints() {
        let router = global_router();
        assert_eq!(router.resolve(Method::Post, "/api/pin").map(|r| r.id), Some(RouteId::ApiPinSet));
        assert!(router.resolve(Method::Get, "/api/drop").is_none());
        assert_eq!(router.resolve(Method::Post, "/api/shader/validate").map(|r| r.id), Some(RouteId::ApiShaderValidate));
    }
}
