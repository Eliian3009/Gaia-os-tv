package org.gaiatv.gaia;

import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.Consumer;

/**
 * Routeur declaratif des commandes IPC Rust -> Java (Lots 10.4 & 10.5).
 * Indexe sur les constantes generees {@link GaiaCmd} via Map<String, Consumer<String>>.
 * Sans aucune dependance au framework Android afin d'etre testable directement sur JVM.
 */
public final class CommandDispatcher {

    public interface Actions {
        void onApp(String candidatesCsv);
        void onGame(String id, String system, String core, String romTag);
        void onHdmi(String sourceId);
        void onMoonlight(String appName, String appId, String uuid);
        void onWadNative(String wadSpec);
        void onCastYoutubeAware(String url);
        void onDownloadWad(String url, String fileName);
        void onAlarm(String spec);
        void onAirPlayNsd(int port);
        void onAirPlayVideo(String url);
        void onAirPlayPhoto(String path);
        void onPrepPhoto(String path);
        void onAirPlayRate(float rate);
        void onAirPlaySeek(float seconds);
        void onAirPlayStop();
        void onNightDrc(boolean enabled);
        void onWeatherRefresh();
        void onVolumePercent(int pct);
        void onRomPath(String romPath);
        void onCastUrl(String url);
        void onPhotoFrame(String path);
        void onKeyboardText(String text);
        void onVoiceListen();
        void onPipMedia(String url);
        void onMediaKey(String kind);
        void onVpnOff();
        void onVpnConnect(String region, String address, String dns);
        void onStoreDownload(String spec);
        void onNetworkSettings();
        void onWatchNextOpen();
        void onKillPackages(String csv);
        void onAppInfo(String pkg);
        void onVaultOpen();
        void onSleepTv();
        void onTvSettings();
        void onReloadWad(String wadName);
        void onCloudGame(String provider);
    }

    private final Map<String, Consumer<String>> exactRoutes = new HashMap<>();
    private final Map<String, Consumer<String>> prefixRoutes = new LinkedHashMap<>();

    public CommandDispatcher(final Actions actions) {
        // 1. Commandes exactes
        exactRoutes.put(GaiaCmd.CMD_AIRPLAY_STOP, unused -> actions.onAirPlayStop());
        exactRoutes.put(GaiaCmd.CMD_WX_REFRESH, unused -> actions.onWeatherRefresh());
        exactRoutes.put(GaiaCmd.CMD_VOICE_LISTEN, unused -> actions.onVoiceListen());
        exactRoutes.put(GaiaCmd.CMD_MEDIA_PLAY_PAUSE, cmd -> actions.onMediaKey(cmd));
        exactRoutes.put(GaiaCmd.CMD_MEDIA_NEXT, cmd -> actions.onMediaKey(cmd));
        exactRoutes.put(GaiaCmd.CMD_MEDIA_PREV, cmd -> actions.onMediaKey(cmd));
        exactRoutes.put(GaiaCmd.CMD_VPN_OFF, unused -> actions.onVpnOff());
        exactRoutes.put(GaiaCmd.CMD_SETTINGS_WIFI, unused -> actions.onNetworkSettings());
        exactRoutes.put(GaiaCmd.CMD_SETTINGS_NETWORK, unused -> actions.onNetworkSettings());
        exactRoutes.put(GaiaCmd.CMD_SETTINGS_ETHERNET, unused -> actions.onNetworkSettings());
        exactRoutes.put(GaiaCmd.CMD_WATCHNEXT_OPEN, unused -> actions.onWatchNextOpen());
        exactRoutes.put(GaiaCmd.CMD_VAULT_OPEN, unused -> actions.onVaultOpen());
        exactRoutes.put(GaiaCmd.CMD_SLEEP_TV, unused -> actions.onSleepTv());
        exactRoutes.put(GaiaCmd.CMD_SETTINGS_TV, unused -> actions.onTvSettings());

        // 2. Commandes a prefixe (arg = sous-chaine apres le prefixe)
        prefixRoutes.put(GaiaCmd.PREFIX_APP, arg -> actions.onApp(arg));
        prefixRoutes.put(GaiaCmd.PREFIX_GAME, arg -> {
            String[] parts = arg.split(":");
            if (parts.length >= 4) {
                actions.onGame(parts[0], parts[1], parts[2], parts[3]);
            }
        });
        prefixRoutes.put(GaiaCmd.PREFIX_HDMI, arg -> actions.onHdmi(arg));
        prefixRoutes.put(GaiaCmd.PREFIX_SYS, arg -> {
            String inner = arg.trim();
            if ("gaia_settings".equals(inner)) {
                actions.onTvSettings();
            } else if ("gaia_vault".equals(inner)) {
                actions.onVaultOpen();
            } else if (!inner.isEmpty()) {
                // Les commandes Rust de PENDING_JAVA_CMDS sont enveloppees dans SYS:<cmd>
                dispatch(inner);
            }
        });
        prefixRoutes.put(GaiaCmd.PREFIX_MOONLIGHT, arg -> {
            String[] parts = arg.split(":");
            String appName = parts.length > 0 && !parts[0].isEmpty() ? parts[0] : "Desktop";
            String appId = parts.length > 1 ? parts[1] : "0";
            String uuid = parts.length > 2 ? parts[2] : "";
            actions.onMoonlight(appName, appId, uuid);
        });
        prefixRoutes.put(GaiaCmd.PREFIX_WAD, arg -> actions.onWadNative(arg));
        prefixRoutes.put(GaiaCmd.PREFIX_CAST_URL, arg -> actions.onCastUrl(arg.trim()));
        prefixRoutes.put(GaiaCmd.PREFIX_CAST, arg -> actions.onCastYoutubeAware(arg.trim()));
        prefixRoutes.put(GaiaCmd.PREFIX_DL_WAD, arg -> {
            String[] parts = arg.split("\\|", 2);
            if (parts.length == 2) {
                actions.onDownloadWad(parts[0].trim(), parts[1].trim());
            }
        });
        prefixRoutes.put(GaiaCmd.PREFIX_ALARM, arg -> actions.onAlarm(arg.trim()));
        prefixRoutes.put(GaiaCmd.PREFIX_AIRPLAY_NSD, arg -> {
            try {
                actions.onAirPlayNsd(Integer.parseInt(arg.trim()));
            } catch (NumberFormatException ignored) {}
        });
        prefixRoutes.put(GaiaCmd.PREFIX_AIRPLAY_VIDEO, arg -> actions.onAirPlayVideo(arg.trim()));
        prefixRoutes.put(GaiaCmd.PREFIX_AIRPLAY_PHOTO, arg -> actions.onAirPlayPhoto(arg.trim()));
        prefixRoutes.put(GaiaCmd.PREFIX_PREP_PHOTO, arg -> actions.onPrepPhoto(arg.trim()));
        prefixRoutes.put(GaiaCmd.PREFIX_AIRPLAY_RATE, arg -> {
            try {
                actions.onAirPlayRate(Float.parseFloat(arg.trim()));
            } catch (NumberFormatException ignored) {}
        });
        prefixRoutes.put(GaiaCmd.PREFIX_AIRPLAY_SEEK, arg -> {
            try {
                actions.onAirPlaySeek(Float.parseFloat(arg.trim()));
            } catch (NumberFormatException ignored) {}
        });
        prefixRoutes.put(GaiaCmd.PREFIX_NIGHT_DRC, arg -> actions.onNightDrc(arg.trim().endsWith("ON")));
        prefixRoutes.put(GaiaCmd.PREFIX_VOL, arg -> {
            try {
                int pct = Math.max(0, Math.min(100, Integer.parseInt(arg.trim())));
                actions.onVolumePercent(pct);
            } catch (NumberFormatException ignored) {}
        });
        prefixRoutes.put(GaiaCmd.PREFIX_ROM_PATH, arg -> actions.onRomPath(arg.trim()));
        prefixRoutes.put(GaiaCmd.PREFIX_PHOTO_FRAME, arg -> actions.onPhotoFrame(arg.trim()));
        prefixRoutes.put(GaiaCmd.PREFIX_KBD_TEXT, arg -> actions.onKeyboardText(arg.trim()));
        prefixRoutes.put(GaiaCmd.PREFIX_PIP_MEDIA, arg -> actions.onPipMedia(arg.trim()));
        prefixRoutes.put(GaiaCmd.PREFIX_VPN_QC, arg -> parseAndRouteVpn("qc", arg, actions));
        prefixRoutes.put(GaiaCmd.PREFIX_VPN_FR, arg -> parseAndRouteVpn("fr", arg, actions));
        prefixRoutes.put(GaiaCmd.PREFIX_STORE_DL, arg -> actions.onStoreDownload(arg));
        prefixRoutes.put(GaiaCmd.PREFIX_KILL, arg -> actions.onKillPackages(arg));
        prefixRoutes.put(GaiaCmd.PREFIX_INFO, arg -> {
            String pkg = arg.split(",")[0].trim();
            if (!pkg.isEmpty()) actions.onAppInfo(pkg);
        });
        prefixRoutes.put(GaiaCmd.PREFIX_RELOAD_WAD, arg -> actions.onReloadWad(arg.trim()));
        prefixRoutes.put(GaiaCmd.PREFIX_CLOUD_GAME, arg -> actions.onCloudGame(arg.trim()));
    }

    private static void parseAndRouteVpn(String region, String payload, Actions actions) {
        String[] parts = payload.split("\\|", 2);
        String addr = parts.length > 0 && !parts[0].trim().isEmpty() ? parts[0].trim() : "10.66.66.2/32";
        String dns = parts.length > 1 && !parts[1].trim().isEmpty() ? parts[1].trim() : "1.1.1.1";
        actions.onVpnConnect(region, addr, dns);
    }

    /**
     * Route une commande brute IPC Rust -> Java. Retourne true si reconnue et traitee.
     */
    public boolean dispatch(String rawCmd) {
        if (rawCmd == null) return false;
        String cmd = rawCmd.trim();
        if (cmd.isEmpty()) return false;

        Consumer<String> exact = exactRoutes.get(cmd);
        if (exact != null) {
            exact.accept(cmd);
            return true;
        }
        for (Map.Entry<String, Consumer<String>> entry : prefixRoutes.entrySet()) {
            String prefix = entry.getKey();
            if (cmd.startsWith(prefix)) {
                entry.getValue().accept(cmd.substring(prefix.length()));
                return true;
            }
        }
        return false;
    }

    public int exactRouteCount() {
        return exactRoutes.size();
    }

    public int prefixRouteCount() {
        return prefixRoutes.size();
    }
}
