package org.gaiatv.gaia;

import java.util.ArrayList;
import java.util.List;

/**
 * Test JVM unitaire sans dependance externe pour CommandDispatcher + GaiaCmd (Lots 10.4 & 10.5).
 * Execute via javac + java -ea.
 */
public final class CommandDispatcherJvmTest {

    public static void main(String[] args) {
        final List<String> trace = new ArrayList<>();
        CommandDispatcher.Actions rec = new CommandDispatcher.Actions() {
            @Override public void onApp(String csv) { trace.add("APP:" + csv); }
            @Override public void onGame(String id, String sys, String core, String tag) {
                trace.add("GAME:" + id + "|" + sys + "|" + core + "|" + tag);
            }
            @Override public void onHdmi(String src) { trace.add("HDMI:" + src); }
            @Override public void onMoonlight(String name, String id, String uuid) {
                trace.add("ML:" + name + "|" + id + "|" + uuid);
            }
            @Override public void onWadNative(String wad) { trace.add("WAD:" + wad); }
            @Override public void onCastYoutubeAware(String url) { trace.add("CAST:" + url); }
            @Override public void onDownloadWad(String url, String fn) { trace.add("DLWAD:" + url + "|" + fn); }
            @Override public void onAlarm(String spec) { trace.add("ALARM:" + spec); }
            @Override public void onAirPlayNsd(int port) { trace.add("NSD:" + port); }
            @Override public void onAirPlayVideo(String url) { trace.add("APV:" + url); }
            @Override public void onAirPlayPhoto(String p) { trace.add("APP_PHOTO:" + p); }
            @Override public void onPrepPhoto(String p) { trace.add("PREP:" + p); }
            @Override public void onAirPlayRate(float r) { trace.add("RATE:" + r); }
            @Override public void onAirPlaySeek(float s) { trace.add("SEEK:" + s); }
            @Override public void onAirPlayStop() { trace.add("AP_STOP"); }
            @Override public void onNightDrc(boolean en) { trace.add("DRC:" + en); }
            @Override public void onWeatherRefresh() { trace.add("WX"); }
            @Override public void onVolumePercent(int pct) { trace.add("VOL:" + pct); }
            @Override public void onRomPath(String p) { trace.add("ROM:" + p); }
            @Override public void onCastUrl(String u) { trace.add("CAST_URL:" + u); }
            @Override public void onPhotoFrame(String p) { trace.add("FRAME:" + p); }
            @Override public void onKeyboardText(String t) { trace.add("KBD:" + t); }
            @Override public void onVoiceListen() { trace.add("VOICE"); }
            @Override public void onPipMedia(String u) { trace.add("PIP:" + u); }
            @Override public void onMediaKey(String k) { trace.add("MKEY:" + k); }
            @Override public void onVpnOff() { trace.add("VPN_OFF"); }
            @Override public void onVpnConnect(String reg, String addr, String dns) {
                trace.add("VPN:" + reg + "|" + addr + "|" + dns);
            }
            @Override public void onStoreDownload(String spec) { trace.add("STORE:" + spec); }
            @Override public void onNetworkSettings() { trace.add("NET_SET"); }
            @Override public void onWatchNextOpen() { trace.add("WN_OPEN"); }
            @Override public void onKillPackages(String csv) { trace.add("KILL:" + csv); }
            @Override public void onAppInfo(String pkg) { trace.add("INFO:" + pkg); }
            @Override public void onVaultOpen() { trace.add("VAULT"); }
            @Override public void onSleepTv() { trace.add("SLEEP"); }
            @Override public void onTvSettings() { trace.add("TV_SET"); }
            @Override public void onReloadWad(String w) { trace.add("RELOAD:" + w); }
            @Override public void onCloudGame(String p) { trace.add("CLOUD:" + p); }
        };

        CommandDispatcher d = new CommandDispatcher(rec);
        assert GaiaCmd.PROTOCOL_VERSION == 1 : "Expected PROTOCOL_VERSION 1";
        assert d.exactRouteCount() == 14 : "Expected 14 exact routes, got " + d.exactRouteCount();
        assert d.prefixRouteCount() == 29 : "Expected 29 prefix routes, got " + d.prefixRouteCount();

        assert d.dispatch("APP:org.smarttube.stable");
        assert d.dispatch("GAME:smw:SNES:snes9x2010:mario");
        assert d.dispatch("SYS:AIRPLAY_NSD:7100");
        assert d.dispatch("SYS:PREP_PHOTO:/sdcard/Pictures/GAIA/a.png");
        assert d.dispatch("SYS:gaia_settings");
        assert d.dispatch("VOL:145");
        assert d.dispatch("VPN:FR:10.77.0.2/32|9.9.9.9");
        assert d.dispatch("AIRPLAY_STOP");
        assert d.dispatch("CAST_URL:https://example.com/v.mp4");
        assert d.dispatch("CAST:https://youtu.be/abc");
        assert d.dispatch("CLOUD_GAME:xbox");
        assert !d.dispatch("");
        assert !d.dispatch("UNDECLARED_CMD:xyz");

        assert trace.contains("APP:org.smarttube.stable");
        assert trace.contains("GAME:smw|SNES|snes9x2010|mario");
        assert trace.contains("NSD:7100");
        assert trace.contains("PREP:/sdcard/Pictures/GAIA/a.png");
        assert trace.contains("TV_SET");
        assert trace.contains("VOL:100");
        assert trace.contains("VPN:fr|10.77.0.2/32|9.9.9.9");
        assert trace.contains("AP_STOP");
        assert trace.contains("CAST_URL:https://example.com/v.mp4");
        assert trace.contains("CAST:https://youtu.be/abc");
        assert trace.contains("CLOUD:xbox");

        System.out.println("COMMAND_DISPATCHER_JVM_TEST_OK routes=" + (d.exactRouteCount() + d.prefixRouteCount()));
    }
}
