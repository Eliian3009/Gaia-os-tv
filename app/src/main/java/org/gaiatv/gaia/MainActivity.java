package org.gaiatv.gaia;

import android.app.ActivityManager;
import android.app.AlarmManager;
import android.app.Instrumentation;
import android.app.NativeActivity;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.media.AudioAttributes;
import android.media.AudioDeviceInfo;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.audiofx.DynamicsProcessing;
import android.media.tv.TvContract;
import android.media.tv.TvInputInfo;
import android.media.tv.TvInputManager;
import android.media.tv.TvView;
import android.net.Uri;
import android.net.VpnService;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.Process;
import android.os.SystemClock;
import android.provider.Settings;
import android.speech.RecognizerIntent;
import android.speech.tts.TextToSpeech;
import android.util.DisplayMetrics;
import android.util.Log;
import android.view.Display;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import android.widget.FrameLayout;
import android.widget.Toast;

import java.io.BufferedReader;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.FileReader;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Calendar;
import java.util.List;
import java.util.Locale;

/**
 * Hote Android NativeActivity allegé (Lot 10.4 — < 650 lignes au lieu de 2 331) :
 * - Routage IPC declaratif : {@link CommandDispatcher} + {@link GaiaCmd}
 * - AirPlay & RAOP NSD/Video : {@link AirPlayController}
 * - Pipeline Photo anti-OOM/EXIF/LRU : {@link PhotoPipeline}
 * - Manettes & D-Pad : {@link GamepadManager}
 * - Lancement Apps / RetroArch / Moonlight / Store : {@link AppLauncher}
 */
public class MainActivity extends NativeActivity implements CommandDispatcher.Actions {
    private static final String TAG = "GAIA";
    private static volatile boolean sProcessBootEvaluated = false;

    private volatile boolean bridgeRunning = true;
    private volatile String lastWatchNextUri = "";
    private volatile boolean ttsLoopActive = false;
    private boolean pollingActive = false;

    private final Handler mainHandler = new Handler(Looper.getMainLooper());
    private final Handler ttsHandler = new Handler(Looper.getMainLooper());
    private HandlerThread bgPollerThread;
    private Handler bgHandler;
    private final Object weatherLock = new Object();

    private PhotoPipeline photoPipeline;
    private AirPlayController airPlayController;
    private AppLauncher appLauncher;
    private GamepadManager gamepadManager;
    private CommandDispatcher commandDispatcher;

    private TextToSpeech gaiaTts;
    private boolean gaiaTtsReady = false;
    private DynamicsProcessing globalDynProc = null;
    private TvView hdmiPreviewView;
    private String pendingVpnRegion = "qc", pendingVpnAddress = "10.66.66.2/32", pendingVpnDns = "1.1.1.1";

    private final Runnable pollRunnable = new Runnable() {
        @Override
        public void run() {
            if (!pollingActive || bgHandler == null) return;
            try {
                final String target = NativeBridge.nativePollLaunchTarget();
                if (target != null && !target.isEmpty()) {
                    Log.i(TAG, "GAIA-JNI-POLL -> " + target);
                    mainHandler.post(() -> commandDispatcher.dispatch(target));
                }
            } catch (Throwable t) {
                Log.w(TAG, "GAIA-JNI-POLL-ERR: " + t.getMessage());
            }
            if (pollingActive && bgHandler != null) {
                bgHandler.postDelayed(this, 33);
            }
        }
    };

    static {
        try { System.loadLibrary("doom1993"); } catch (Throwable ignored) {}
        System.loadLibrary("gaia");
    }

    public static native void nativeOnGamepadAxes(float lx, float ly, float rx, float ry, float lt, float rt);
    public static native void nativeOnAvCapabilities(int hdrMask, int audioMask, int volPct, boolean muted);
    public static native String nativePollTtsText();
    public static native void nativeRegisterInstalledApp(String label, String pkg);
    public static native void nativeRegisterWatchNext(String title, String uri);
    public static native void nativeStartVpn(int tunFd, String region);
    public static native void nativeStopVpn();
    public static native void nativeClearInstalledApps();
    public static native void nativeClearWatchNext();

    public void syncInstalledAppsToRust() { appLauncher.exportAllInstalledTvApps(); }
    public void syncWatchNextToRust() { appLauncher.syncWatchNextPrograms(); }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        // Écrit ANDROID_ID avant super.onCreate() (qui lance android_main Rust) pour garantir
        // la même MAC AirPlay dérivée côté Rust et côté Java dès le tout premier démarrage (Lot 11.6).
        AirPlayController.persistAndGetAndroidId(this);
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);

        photoPipeline = new PhotoPipeline(this, mainHandler);
        airPlayController = new AirPlayController(this, mainHandler, photoPipeline);
        appLauncher = new AppLauncher(this);
        gamepadManager = new GamepadManager(
                this,
                () -> appLauncher.launchStockTvLauncher(),
                csv -> appLauncher.launchAndroidTvApp(csv));
        commandDispatcher = new CommandDispatcher(this);

        bgPollerThread = new HandlerThread("GaiaBgPoller", Process.THREAD_PRIORITY_BACKGROUND);
        bgPollerThread.start();
        bgHandler = new Handler(bgPollerThread.getLooper());

        final SharedPreferences failsafePrefs = getSharedPreferences("gaia_failsafe", Context.MODE_PRIVATE);
        int crashCount = failsafePrefs.getInt("boot_crash_count", 0);
        long lastBootEpochS = failsafePrefs.getLong("last_boot_epoch_s", 0);
        long nowS = System.currentTimeMillis() / 1000L;
        boolean isFirstLaunch = (savedInstanceState == null) && !sProcessBootEvaluated;
        sProcessBootEvaluated = true;
        boolean isTrueCrashBoot = isFirstLaunch && (nowS - lastBootEpochS > 2L);
        if (isTrueCrashBoot) {
            int recoveryMode = NativeBridge.nativeEvaluateBoot(crashCount, lastBootEpochS);
            failsafePrefs.edit()
                    .putLong("last_boot_epoch_s", nowS)
                    .putInt("boot_crash_count", crashCount + 1)
                    .apply();

            if (recoveryMode == 2) {
                Log.e(TAG, "GAIA-FAILSAFE-TRIGGERED : " + crashCount + " crashs consecutifs -> Repli Launcher constructeur");
                failsafePrefs.edit().putInt("boot_crash_count", 0).apply();
                appLauncher.launchStockTvLauncher();
                finish();
                return;
            } else if (recoveryMode == 1) {
                Log.w(TAG, "GAIA-SAFE-MODE : Demarrage en Mode Sans Echec Minimal (Rust Watchdog)");
                Toast.makeText(this, "Mode Sans Echec Minimal Active", Toast.LENGTH_LONG).show();
            }
        } else {
            Log.i(TAG, "GAIA-BOOT-RESUME : retour Activity (pas un crash), compteur inchange=" + crashCount);
        }

        mainHandler.postDelayed(() -> {
            failsafePrefs.edit().putInt("boot_crash_count", 0).apply();
            NativeBridge.nativeTickStability();
            Log.i(TAG, "GAIA-BOOT-STABLE : Stabilite confirmee (compteur remis a 0)");
        }, 10000);

        extractBundledAssetsIfNeeded();
        startRustCommandWatcher();
        startTvStatusPoller();
        startLiveWeatherWorker();
        CalendarSyncHelper.startWorker(this, () -> bridgeRunning);
        startLiveDailyNewsWorker();
        exportAppIconsAtlasAndMedia();
        setupHdmiPipPreview();
        mainHandler.postDelayed(() -> appLauncher.exportAllInstalledTvApps(), 3500);
        appLauncher.syncWatchNextPrograms();
        HdmiController.exportInputs(this);
        initAudioFocusManager();
        detectAndPushAvCapabilities();
    }

    @Override
    protected void onResume() {
        super.onResume();
        pollingActive = true;
        if (bgHandler != null) bgHandler.post(pollRunnable);
        startTtsPolling();
        syncInstalledAppsToRust();
        syncWatchNextToRust();
    }

    @Override
    protected void onPause() {
        pollingActive = false;
        ttsLoopActive = false;
        if (bgHandler != null) bgHandler.removeCallbacks(pollRunnable);
        mainHandler.removeCallbacksAndMessages(null);
        ttsHandler.removeCallbacksAndMessages(null);
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        bridgeRunning = false;
        ttsLoopActive = false;
        if (bgHandler != null) {
            bgHandler.removeCallbacksAndMessages(null);
            bgHandler = null;
        }
        if (bgPollerThread != null) {
            bgPollerThread.quitSafely();
            bgPollerThread = null;
        }
        mainHandler.removeCallbacksAndMessages(null);
        ttsHandler.removeCallbacksAndMessages(null);
        if (gaiaTts != null) {
            try { gaiaTts.stop(); gaiaTts.shutdown(); } catch (Throwable ignored) {}
            gaiaTts = null;
            gaiaTtsReady = false;
        }
        if (airPlayController != null) airPlayController.shutdown();
        if (photoPipeline != null) photoPipeline.shutdown();
        super.onDestroy();
    }

    @SuppressWarnings("deprecation")
    @Override
    public void onBackPressed() {
        // Gere par la boucle native Rust
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (gamepadManager != null && gamepadManager.handleKeyEvent(event)) {
            return true;
        }
        return super.dispatchKeyEvent(event);
    }

    @Override
    public boolean onGenericMotionEvent(MotionEvent event) {
        if (gamepadManager != null && gamepadManager.handleMotionEvent(event)) {
            return true;
        }
        return super.onGenericMotionEvent(event);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == 7743) {
            if (resultCode == RESULT_OK) {
                Intent vi = new Intent(this, GaiaVpnService.class);
                vi.setAction(GaiaVpnService.ACTION_START);
                vi.putExtra("region", pendingVpnRegion);
                vi.putExtra("address", pendingVpnAddress);
                vi.putExtra("dns", pendingVpnDns);
                startService(vi);
            } else {
                try { nativeStopVpn(); } catch (Throwable ignored) {}
            }
            return;
        }
        if (requestCode == 7742 && resultCode == RESULT_OK && data != null) {
            ArrayList<String> res = data.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS);
            if (res != null && !res.isEmpty()) {
                final String spoken = res.get(0).toLowerCase();
                String route = "/nav/ok";
                if (spoken.contains("doom")) route = "/nav/doom1";
                else if (spoken.contains("globe") || spoken.contains("terre")) route = "/nav/globe";
                else if (spoken.contains("syst")) route = "/solar?mode=system";
                else if (spoken.contains("cin")) route = "/nav/scene/cinema";
                else if (spoken.contains("nuit")) route = "/nav/scene/night";
                else if (spoken.contains("ardoise") || spoken.contains("veille")) route = "/nav/chalk";
                else if (spoken.contains("jeux") || spoken.contains("hub")) route = "/nav/hub";
                else if (spoken.contains("module")) route = "/nav/menu";
                final String fRoute = route;
                new Thread(() -> {
                    try {
                        HttpURLConnection c = (HttpURLConnection) new URL("http://127.0.0.1:8080" + fRoute).openConnection();
                        c.getResponseCode();
                        c.disconnect();
                    } catch (Throwable ignored) {}
                }, "gaia-voice-route").start();
            }
        }
    }

    // ─── CommandDispatcher.Actions ────────────────────────────────────────────

    @Override public void onApp(String candidatesCsv) {
        gamepadManager.triggerHaptic(28);
        appLauncher.launchAndroidTvApp(candidatesCsv);
    }

    @Override public void onGame(String id, String system, String core, String romTag) {
        gamepadManager.triggerHaptic(35);
        appLauncher.launchRetroGame(id, system, core, romTag);
    }

    @Override public void onCloudGame(String provider) {
        gamepadManager.triggerHaptic(35);
        appLauncher.launchCloudGaming(provider);
    }

    @Override public void onHdmi(String sourceId) {
        gamepadManager.triggerHaptic(28);
        appLauncher.switchTvSource(sourceId);
    }

    @Override public void onMoonlight(String appName, String appId, String uuid) {
        gamepadManager.triggerHaptic(35);
        appLauncher.launchMoonlightDirect(appName, appId, uuid);
    }

    @Override public void onWadNative(String wadSpec) {
        Log.i(TAG, "GAIA-LAUNCH-WAD-NATIVE : WAD:" + wadSpec);
    }

    @Override public void onCastYoutubeAware(String url) {
        gamepadManager.triggerHaptic(28);
        appLauncher.openCastWithYoutubePreference(url);
    }

    @Override public void onDownloadWad(String url, String fileName) {
        appLauncher.downloadWadAsync(url, fileName);
    }

    @Override public void onAlarm(String val) {
        AlarmManager am = (AlarmManager) getSystemService(Context.ALARM_SERVICE);
        Intent wakeIntent = new Intent(this, MainActivity.class)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        int flags = PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE;
        PendingIntent pi = PendingIntent.getActivity(this, 4242, wakeIntent, flags);
        if (am == null) return;
        if ("OFF".equalsIgnoreCase(val)) {
            am.cancel(pi);
            Log.i(TAG, "GAIA-ALARM -> annule");
        } else {
            String[] hm = val.split(":");
            if (hm.length == 2) {
                try {
                    int h = Integer.parseInt(hm[0]);
                    int m = Integer.parseInt(hm[1]);
                    Calendar cal = Calendar.getInstance();
                    cal.set(Calendar.HOUR_OF_DAY, h);
                    cal.set(Calendar.MINUTE, m);
                    cal.set(Calendar.SECOND, 0);
                    if (cal.getTimeInMillis() <= System.currentTimeMillis()) {
                        cal.add(Calendar.DAY_OF_YEAR, 1);
                    }
                    try {
                        am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, cal.getTimeInMillis(), pi);
                    } catch (SecurityException se) {
                        am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, cal.getTimeInMillis(), pi);
                    }
                    Log.i(TAG, "GAIA-ALARM -> programme a " + val);
                } catch (NumberFormatException ignored) {}
            }
        }
    }

    @Override public void onAirPlayNsd(int port) { airPlayController.registerNsd(port); }
    @Override public void onAirPlayVideo(String url) { airPlayController.playVideo(url); }
    @Override public void onAirPlayPhoto(String path) { airPlayController.showPhoto(path); }
    @Override public void onPrepPhoto(String path) { photoPipeline.preparePhotoForScreensaver(path); }
    @Override public void onAirPlayRate(float rate) { airPlayController.setRate(rate); }
    @Override public void onAirPlaySeek(float seconds) { airPlayController.seekSeconds(seconds); }
    @Override public void onAirPlayStop() { airPlayController.stop(); }

    @Override public void onNightDrc(boolean enable) {
        try {
            if (Build.VERSION.SDK_INT >= 28) {
                if (globalDynProc == null) globalDynProc = new DynamicsProcessing(0);
                globalDynProc.setEnabled(enable);
                Log.i(TAG, "GAIA-AUDIO-DRC -> global DynamicsProcessing=" + enable);
            }
        } catch (Throwable e) {
            Log.w(TAG, "DynamicsProcessing session 0 indisponible: " + e.getMessage());
        }
    }

    @Override public void onWeatherRefresh() {
        synchronized (weatherLock) { weatherLock.notifyAll(); }
        Log.i(TAG, "GAIA-WEATHER -> refresh immediat declenche");
    }

    @Override public void onVolumePercent(int pct) {
        try {
            AudioManager am = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
            if (am != null) {
                int maxV = am.getStreamMaxVolume(AudioManager.STREAM_MUSIC);
                int targetV = Math.round((pct / 100.0f) * maxV);
                am.setStreamVolume(AudioManager.STREAM_MUSIC, targetV, 0);
                Log.i(TAG, "GAIA-VOL -> " + pct + "% (" + targetV + "/" + maxV + ")");
            }
        } catch (Throwable ignored) {}
    }

    @Override public void onRomPath(String romPath) { appLauncher.launchDirectRomPath(romPath); }
    @Override public void onCastUrl(String url) { MediaHandoffHelper.openCastUrl(this, url); }
    @Override public void onPhotoFrame(String path) { MediaHandoffHelper.showPhotoSlideshow(this, photoPipeline, path); }
    @Override public void onKeyboardText(String text) { MediaHandoffHelper.copyAndToastText(this, text); }

    @Override public void onVoiceListen() {
        runOnUiThread(() -> {
            try {
                Intent vi = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
                vi.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
                vi.putExtra(RecognizerIntent.EXTRA_LANGUAGE, "fr-CA");
                vi.putExtra(RecognizerIntent.EXTRA_PROMPT, "GAIA-TV OS : Dites une commande (DOOM, Globe, Cinema, Nuit...)");
                startActivityForResult(vi, 7742);
            } catch (Throwable e) {
                Toast.makeText(this, "Micro vocal non disponible sur cette TV", Toast.LENGTH_SHORT).show();
            }
        });
    }

    @Override public void onPipMedia(final String url) {
        runOnUiThread(() -> {
            try {
                Intent pi = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
                pi.setDataAndType(Uri.parse(url), "video/*");
                pi.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(pi);
            } catch (Throwable e) {
                MediaHandoffHelper.openCastUrl(this, url);
            }
        });
    }

    @Override public void onMediaKey(String kind) {
        int kc = GaiaCmd.CMD_MEDIA_NEXT.equals(kind) ? KeyEvent.KEYCODE_MEDIA_NEXT
                : (GaiaCmd.CMD_MEDIA_PREV.equals(kind) ? KeyEvent.KEYCODE_MEDIA_PREVIOUS : KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);
        AudioManager am = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
        if (am != null) {
            long nowMs = SystemClock.uptimeMillis();
            am.dispatchMediaKeyEvent(new KeyEvent(nowMs, nowMs, KeyEvent.ACTION_DOWN, kc, 0));
            am.dispatchMediaKeyEvent(new KeyEvent(nowMs, nowMs, KeyEvent.ACTION_UP, kc, 0));
        }
    }

    @Override public void onVpnOff() {
        Intent vi = new Intent(this, GaiaVpnService.class);
        vi.setAction(GaiaVpnService.ACTION_STOP);
        startService(vi);
    }

    @Override public void onVpnConnect(String region, String address, String dns) {
        pendingVpnRegion = region;
        pendingVpnAddress = address;
        pendingVpnDns = dns;
        runOnUiThread(() -> {
            Intent prep = VpnService.prepare(this);
            if (prep != null) {
                startActivityForResult(prep, 7743);
            } else {
                Intent vi = new Intent(this, GaiaVpnService.class);
                vi.setAction(GaiaVpnService.ACTION_START);
                vi.putExtra("region", pendingVpnRegion);
                vi.putExtra("address", pendingVpnAddress);
                vi.putExtra("dns", pendingVpnDns);
                startService(vi);
            }
        });
    }

    @Override public void onStoreDownload(String spec) { appLauncher.handleStoreDownload(spec); }
    @Override public void onNetworkSettings() { appLauncher.openNetworkSettings(); }

    @Override public void onWatchNextOpen() {
        if (lastWatchNextUri.isEmpty()) return;
        try {
            Intent i = Intent.parseUri(lastWatchNextUri, Intent.URI_INTENT_SCHEME);
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(i);
        } catch (Throwable ignored) {}
    }

    @Override public void onKillPackages(String csv) {
        ActivityManager am = (ActivityManager) getSystemService(Context.ACTIVITY_SERVICE);
        for (String p : csv.split(",")) {
            String clean = p.trim();
            if (!clean.isEmpty() && am != null) am.killBackgroundProcesses(clean);
        }
        System.gc();
        gamepadManager.triggerHaptic(45);
    }

    @Override public void onAppInfo(String pkg) {
        Intent i = new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + pkg));
        i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        startActivity(i);
    }

    @Override public void onVaultOpen() {
        gamepadManager.triggerHaptic(28);
        appLauncher.launchAndroidTvApp("com.tcl.ui_mediaCenter,com.ghisler.android.TotalCommander,com.lonelycatgames.Xplore,com.android.documentsui,com.tcl.multimedia,files,explorer");
    }

    @Override public void onSleepTv() {
        setAudioOnlyScreenDim(true);
        try {
            Instrumentation inst = new Instrumentation();
            new Thread(() -> {
                try { inst.sendKeyDownUpSync(KeyEvent.KEYCODE_SLEEP); } catch (Throwable ignored) {}
            }, "gaia-sleep-key").start();
        } catch (Throwable ignored) {}
    }

    @Override public void onTvSettings() {
        startActivity(new Intent(Settings.ACTION_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
    }

    @Override public void onReloadWad(String targetWad) {
        Log.i(TAG, "GAIA-IPC : Demande de reload pour le WAD -> " + targetWad);
        writeInternalFile("autorun_wad.txt", targetWad);
        gamepadManager.triggerHaptic(40);
        appLauncher.restartProcess();
    }

    // ─── Services locaux, AudioFocus, TTS, Météo & Flux RSS ───────────────────

    public void setAudioOnlyScreenDim(boolean dim) {
        runOnUiThread(() -> {
            WindowManager.LayoutParams lp = getWindow().getAttributes();
            lp.screenBrightness = dim ? 0.01f : -1.0f;
            getWindow().setAttributes(lp);
        });
    }

    private void writeInternalFile(String name, String content) {
        try {
            File f = new File(getFilesDir(), name);
            try (FileOutputStream fos = new FileOutputStream(f, false)) {
                fos.write(content.getBytes(StandardCharsets.UTF_8));
            }
        } catch (Throwable ignored) {}
    }

    private void extractBundledAssetsIfNeeded() {
        try {
            File outDir = new File(getFilesDir(), "assets");
            if (!outDir.exists()) outDir.mkdirs();
            String[] bundled = { "manga_brush_icons.etc2_rgba", "video_posters.etc2_rgba" };
            byte[] buf = new byte[16384];
            for (String name : bundled) {
                File dst = new File(outDir, name);
                if (dst.exists() && dst.length() > 0) continue;
                try (InputStream in = getAssets().open(name);
                     FileOutputStream out = new FileOutputStream(dst)) {
                    int n;
                    while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                    Log.i(TAG, "GAIA-ASSETS : Extrait " + name + " (" + dst.length() + " o)");
                } catch (Exception e) {
                    Log.w(TAG, "GAIA-ASSETS : Echec extraction " + name + ": " + e.getMessage());
                }
            }
        } catch (Exception e) {
            Log.w(TAG, "GAIA-ASSETS : Erreur extractBundledAssetsIfNeeded: " + e.getMessage());
        }
    }

    @SuppressWarnings("deprecation")
    private Display getCurrentDisplayCompat() {
        if (Build.VERSION.SDK_INT >= 30) return getDisplay();
        return getWindowManager().getDefaultDisplay();
    }

    private void detectAndPushAvCapabilities() {
        int hdrMask = 0, audioMask = 0, volPct = 50;
        boolean muted = false;
        try {
            if (Build.VERSION.SDK_INT >= 24) {
                Display disp = getCurrentDisplayCompat();
                if (disp != null) {
                    Display.HdrCapabilities hdr = disp.getHdrCapabilities();
                    if (hdr != null) {
                        for (int t : hdr.getSupportedHdrTypes()) {
                            if (t == 1) hdrMask |= 1;
                            else if (t == 2) hdrMask |= 2;
                            else if (t == 3) hdrMask |= 4;
                            else if (t == 4) hdrMask |= 8;
                        }
                    }
                }
            }
            AudioManager am = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
            if (am != null) {
                int maxV = am.getStreamMaxVolume(AudioManager.STREAM_MUSIC);
                int curV = am.getStreamVolume(AudioManager.STREAM_MUSIC);
                if (maxV > 0) volPct = (curV * 100) / maxV;
                if (Build.VERSION.SDK_INT >= 23) {
                    muted = am.isStreamMute(AudioManager.STREAM_MUSIC);
                    for (AudioDeviceInfo dev : am.getDevices(AudioManager.GET_DEVICES_OUTPUTS)) {
                        int type = dev.getType();
                        if (type == 10 || type == 29 || type == 9) audioMask |= 1;
                        for (int enc : dev.getEncodings()) {
                            if (enc == 5 || enc == 6) audioMask |= 2;
                            else if (enc == 18) audioMask |= 4;
                            else if (enc == 14 || enc == 8) audioMask |= 8;
                        }
                    }
                }
            }
            nativeOnAvCapabilities(hdrMask, audioMask, volPct, muted);
            initTtsEngine();
        } catch (Throwable t) {
            Log.w(TAG, "GAIA-AV-CAPS: " + t.getMessage());
        }
    }

    private void startTtsPolling() {
        if (ttsLoopActive || bgHandler == null) return;
        ttsLoopActive = true;
        bgHandler.postDelayed(new Runnable() {
            @Override public void run() {
                if (!bridgeRunning || !ttsLoopActive || isFinishing() || bgHandler == null) {
                    ttsLoopActive = false;
                    return;
                }
                try {
                    if (gaiaTtsReady && gaiaTts != null) {
                        String txt = nativePollTtsText();
                        if (txt != null && !txt.isEmpty()) {
                            gaiaTts.speak(txt, TextToSpeech.QUEUE_FLUSH, null, "gaia_tts");
                        }
                    }
                } catch (Throwable ignored) {}
                if (bridgeRunning && ttsLoopActive && !isFinishing() && bgHandler != null) {
                    bgHandler.postDelayed(this, 600);
                } else {
                    ttsLoopActive = false;
                }
            }
        }, 600);
    }

    private void initTtsEngine() {
        try {
            gaiaTts = new TextToSpeech(getApplicationContext(), status -> {
                if (status == TextToSpeech.SUCCESS) {
                    int res = gaiaTts.setLanguage(Locale.CANADA_FRENCH);
                    if (res == TextToSpeech.LANG_MISSING_DATA || res == TextToSpeech.LANG_NOT_SUPPORTED) {
                        gaiaTts.setLanguage(Locale.FRENCH);
                    }
                    gaiaTtsReady = true;
                }
            });
            startTtsPolling();
        } catch (Throwable t) {
            Log.w(TAG, "GAIA-TTS-INIT: " + t.getMessage());
        }
    }

    @SuppressWarnings("deprecation")
    private void initAudioFocusManager() {
        try {
            final AudioManager am = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
            if (am == null) return;
            final AudioManager.OnAudioFocusChangeListener listener = focusChange -> {
                switch (focusChange) {
                    case AudioManager.AUDIOFOCUS_LOSS:
                    case AudioManager.AUDIOFOCUS_LOSS_TRANSIENT:
                    case AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK:
                        NativeBridge.nativeSetAudioMuted(true);
                        break;
                    case AudioManager.AUDIOFOCUS_GAIN:
                        NativeBridge.nativeSetAudioMuted(false);
                        break;
                }
            };
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                AudioAttributes attr = new AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                        .build();
                AudioFocusRequest request = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)
                        .setAudioAttributes(attr)
                        .setOnAudioFocusChangeListener(listener)
                        .build();
                am.requestAudioFocus(request);
            } else {
                am.requestAudioFocus(listener, AudioManager.STREAM_MUSIC, AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK);
            }
        } catch (Throwable t) {
            Log.w(TAG, "GAIA-AUDIOFOCUS-ERR: " + t.getMessage());
        }
    }

    private void startRustCommandWatcher() {
        final File cmdFile = new File(getFilesDir(), "launch_cmd.txt");
        if (cmdFile.exists()) cmdFile.delete();
        Thread watcher = new Thread(() -> {
            while (bridgeRunning) {
                try {
                    if (cmdFile.exists() && cmdFile.length() > 0) {
                        String line;
                        try (BufferedReader br = new BufferedReader(new FileReader(cmdFile))) {
                            line = br.readLine();
                        }
                        cmdFile.delete();
                        if (line != null && !line.trim().isEmpty()) {
                            final String cmd = line.trim();
                            Log.i(TAG, "GAIA-IPC-RECV : " + cmd);
                            runOnUiThread(() -> commandDispatcher.dispatch(cmd));
                        }
                    }
                    Thread.sleep(100);
                } catch (Throwable t) {
                    Log.e(TAG, "GAIA-IPC-ERR : " + t.getMessage());
                }
            }
        }, "GaiaLaunchBridge");
        watcher.setDaemon(true);
        watcher.start();
    }

    private void startTvStatusPoller() {
        Thread poller = new Thread(() -> {
            while (bridgeRunning) {
                try {
                    AudioManager am = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
                    boolean musicActive = (am != null && am.isMusicActive());
                    String wnTitle = "", wnUri = "";
                    try (Cursor c = getContentResolver().query(
                            Uri.parse("content://android.media.tv/watch_next_program"),
                            new String[]{"title", "intent_uri"}, null, null, null)) {
                        if (c != null && c.moveToFirst()) {
                            String t = c.getString(0), u = c.getString(1);
                            if (t != null) wnTitle = t.replace("|", " ").trim();
                            if (u != null) wnUri = u.trim();
                        }
                    } catch (Throwable ignored) {}
                    lastWatchNextUri = wnUri;
                    writeInternalFile("now_playing.txt", musicActive ? "LECTURE AUDIO ACTIVE" : "");
                    writeInternalFile("tv_status.txt", (musicActive ? "1" : "0") + "|" + wnTitle);
                    Thread.sleep(4000);
                } catch (Throwable ignored) {
                    try { Thread.sleep(4000); } catch (InterruptedException e) { break; }
                }
            }
        }, "GaiaTvStatus");
        poller.setDaemon(true);
        poller.start();
    }

    private void startLiveWeatherWorker() {
        new Thread(() -> {
            final File outFile = new File(getFilesDir(), "weather_live.txt");
            final File aqFile = new File(getFilesDir(), "air_quality_live.txt");
            final File cityFile = new File(getFilesDir(), "city_config.txt");
            while (bridgeRunning && !isFinishing()) {
                String cityName = "Quebec", lat = "46.8139", lon = "-71.2080", tz = "America/Toronto";
                try {
                    if (cityFile.exists()) {
                        String raw = new String(Files.readAllBytes(cityFile.toPath()), StandardCharsets.UTF_8);
                        String[] parts = raw.split("\\r?\\n")[0].split("\\|");
                        if (parts.length >= 4) {
                            cityName = parts[0].trim();
                            lat = parts[1].trim();
                            lon = parts[2].trim();
                            tz = parts[3].trim();
                        }
                    }
                } catch (Throwable ignored) {}
                String tzEnc = tz.replace("/", "%2F");
                fetchUrlToFile("https://api.open-meteo.com/v1/forecast?latitude=" + lat + "&longitude=" + lon
                        + "&current=temperature_2m,weather_code&daily=weather_code,temperature_2m_max,temperature_2m_min"
                        + "&timezone=" + tzEnc + "&forecast_days=3", outFile);
                fetchUrlToFile("https://air-quality-api.open-meteo.com/v1/air-quality?latitude=" + lat
                        + "&longitude=" + lon + "&current=us_aqi,pm2_5", aqFile);
                Log.i("GAIA-WEATHER", "Sync meteo cycle : " + cityName);
                synchronized (weatherLock) {
                    try { weatherLock.wait(15 * 60 * 1000L); } catch (InterruptedException ignored) { break; }
                }
            }
        }, "gaia-weather-sync").start();
    }

    private static void fetchUrlToFile(String urlStr, File dst) {
        try {
            HttpURLConnection conn = (HttpURLConnection) new URL(urlStr).openConnection();
            conn.setConnectTimeout(6000);
            conn.setReadTimeout(6000);
            if (conn.getResponseCode() == 200) {
                try (InputStream is = conn.getInputStream();
                     FileOutputStream fos = new FileOutputStream(dst)) {
                    byte[] buf = new byte[2048];
                    int n;
                    while ((n = is.read(buf)) > 0) fos.write(buf, 0, n);
                }
            }
            conn.disconnect();
        } catch (Exception ignored) {}
    }

    private void startLiveDailyNewsWorker() {
        new Thread(() -> {
            final File outFile = new File(getFilesDir(), "news_live_v2.txt");
            while (bridgeRunning && !isFinishing()) {
                boolean needSync = !outFile.exists() || (System.currentTimeMillis() - outFile.lastModified()) > (4L * 3600L * 1000L);
                if (needSync) {
                    String[][] feeds = {
                        {"CANADA · QUEBEC", "https://ici.radio-canada.ca/rss/4159"},
                        {"QUEBEC · LE DEVOIR", "https://www.ledevoir.com/rss/manchettes.xml"},
                        {"MONDE · RFI", "https://www.rfi.fr/fr/rss"},
                        {"MONDE · LE MONDE", "https://www.lemonde.fr/international/rss_full.xml"},
                        {"SUISSE · RTS", "https://www.rts.ch/info/monde/?format=rss"},
                        {"EUROPE", "https://www.france24.com/fr/europe/rss"},
                        {"MOYEN-ORIENT", "https://www.france24.com/fr/moyen-orient/rss"},
                        {"ASIE-PACIFIQUE", "https://www.france24.com/fr/asie-pacifique/rss"},
                        {"AMERIQUES", "https://www.france24.com/fr/ameriques/rss"},
                        {"AFRIQUE", "https://www.france24.com/fr/afrique/rss"},
                        {"ECO & TECH", "https://www.france24.com/fr/eco-tech/rss"},
                        {"MONDE · R-C", "https://ici.radio-canada.ca/rss/4167"}
                    };
                    List<List<String>> buckets = new ArrayList<>();
                    for (String[] feedSpec : feeds) {
                        List<String> bucket = new ArrayList<>();
                        try {
                            HttpURLConnection conn = (HttpURLConnection) new URL(feedSpec[1]).openConnection();
                            conn.setConnectTimeout(6000);
                            conn.setReadTimeout(8000);
                            conn.setRequestProperty("User-Agent", "GAIA-TV-OS/1.0");
                            if (conn.getResponseCode() == 200) {
                                ByteArrayOutputStream baos = new ByteArrayOutputStream();
                                try (InputStream is = conn.getInputStream()) {
                                    byte[] buf = new byte[4096];
                                    int n;
                                    while ((n = is.read(buf)) > 0 && baos.size() < 262144) baos.write(buf, 0, n);
                                }
                                String xml = baos.toString("UTF-8");
                                int pos = 0;
                                while (bucket.size() < 4) {
                                    int s = xml.indexOf("<item", pos);
                                    if (s < 0) break;
                                    int e = xml.indexOf("</item>", s);
                                    if (e < 0) break;
                                    String itemXml = xml.substring(s, e);
                                    pos = e + 7;
                                    String title = extractXmlTag(itemXml, "title");
                                    String desc = extractXmlTag(itemXml, "description");
                                    String content = extractXmlTag(itemXml, "content:encoded");
                                    if (content.length() > desc.length() + 30) desc = content;
                                    if (!title.isEmpty()) {
                                        if (desc.isEmpty()) desc = "Actualite internationale.";
                                        bucket.add(detectCountryTag(title + " " + desc, feedSpec[0]) + "|" + title + "|" + desc);
                                    }
                                }
                            }
                            conn.disconnect();
                        } catch (Exception ignored) {}
                        if (!bucket.isEmpty()) buckets.add(bucket);
                    }
                    List<String> merged = new ArrayList<>();
                    for (int round = 0; round < 4 && merged.size() < 16; round++) {
                        for (List<String> b : buckets) {
                            if (round < b.size() && merged.size() < 16) merged.add(b.get(round));
                        }
                    }
                    if (!merged.isEmpty()) {
                        try {
                            StringBuilder sb = new StringBuilder();
                            for (String l : merged) sb.append(l).append('\n');
                            Files.write(outFile.toPath(), sb.toString().getBytes(StandardCharsets.UTF_8));
                        } catch (Exception ignored) {}
                    }
                }
                try { Thread.sleep(6L * 3600L * 1000L); } catch (InterruptedException ignored) { break; }
            }
        }, "gaia-news-sync").start();
    }

    private static String detectCountryTag(String text, String fallback) {
        String t = text.toLowerCase(Locale.ROOT);
        String[][] rules = {
            {"qu\u00e9bec", "CANADA · QUEBEC"}, {"quebec", "CANADA · QUEBEC"}, {"montr\u00e9al", "CANADA · QUEBEC"},
            {"canada", "CANADA"}, {"\u00e9tats-unis", "ETATS-UNIS"}, {"etats-unis", "ETATS-UNIS"},
            {"washington", "ETATS-UNIS"}, {"france", "FRANCE"}, {"paris", "FRANCE"},
            {"ukraine", "UKRAINE"}, {"russie", "RUSSIE"}, {"chine", "CHINE"}, {"japon", "JAPON"},
            {"allemagne", "ALLEMAGNE"}, {"royaume-uni", "ROYAUME-UNI"}, {"italie", "ITALIE"},
            {"espagne", "ESPAGNE"}, {"br\u00e9sil", "BRESIL"}, {"mexique", "MEXIQUE"},
            {"inde", "INDE"}, {"australie", "AUSTRALIE"}, {"maroc", "MAROC"}
        };
        for (String[] r : rules) {
            if (t.contains(r[0])) return r[1];
        }
        return fallback;
    }

    private static String extractXmlTag(String xml, String tag) {
        int s = xml.indexOf("<" + tag);
        if (s < 0) return "";
        int gt = xml.indexOf('>', s);
        if (gt < 0) return "";
        int e = xml.indexOf("</" + tag + ">", gt);
        if (e < 0) return "";
        return xml.substring(gt + 1, e)
                .replace("<![CDATA[", "").replace("]]>", "")
                .replaceAll("<[^>]+>", " ")
                .replace("&amp;", "&").replace("&quot;", "\"")
                .replace("&#39;", "'").replace("&#x27;", "'").replace("&#8217;", "'")
                .replace("&nbsp;", " ").replace("&apos;", "'").replace("|", " ")
                .replaceAll("\\s+", " ").trim();
    }

    private void exportAppIconsAtlasAndMedia() {
        new Thread(() -> {
            final String[] pkgs = {
                "com.netflix.ninja", "org.smarttube.stable", "com.amazon.amazonvideo.livingroom",
                "com.disney.disneyplus", "com.plexapp.android", "tv.stremio.one"
            };
            try {
                Bitmap atlas = Bitmap.createBitmap(pkgs.length * 64, 64, Bitmap.Config.ARGB_8888);
                Canvas canvas = new Canvas(atlas);
                for (int i = 0; i < pkgs.length; i++) {
                    boolean drawn = false;
                    try {
                        Drawable d = getPackageManager().getApplicationIcon(pkgs[i]);
                        d.setBounds(i * 64, 0, (i + 1) * 64, 64);
                        d.draw(canvas);
                        drawn = true;
                    } catch (Exception ignored) {}
                    if (!drawn) {
                        int x0 = i * 64;
                        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
                        RectF r = new RectF(x0 + 4, 4, x0 + 60, 60);
                        if (i == 3) {
                            p.setColor(0xFF040E28); canvas.drawRoundRect(r, 12, 12, p);
                            p.setColor(0xFFFFFFFF); p.setTextSize(18); p.setTextAlign(Paint.Align.CENTER);
                            p.setTypeface(Typeface.DEFAULT_BOLD); canvas.drawText("D+", x0 + 32, 38, p);
                        } else if (i == 4 || i == 5) {
                            p.setColor(i == 4 ? 0xFF1F2326 : 0xFF261838); canvas.drawRoundRect(r, 12, 12, p);
                            p.setColor(i == 4 ? 0xFFE5A00D : 0xFF7F5AF0); p.setStyle(Paint.Style.FILL);
                            Path path = new Path();
                            path.moveTo(x0 + 25, 18); path.lineTo(x0 + 43, 32); path.lineTo(x0 + 25, 46); path.close();
                            canvas.drawPath(path, p);
                        }
                    }
                }
                ByteBuffer buf = ByteBuffer.allocate(atlas.getByteCount());
                atlas.copyPixelsToBuffer(buf);
                Files.write(new File(getFilesDir(), "app_icons_atlas.rgba").toPath(), buf.array());
                atlas.recycle();
            } catch (Exception ignored) {}
        }, "gaia-icons-export").start();
    }

    private void setupHdmiPipPreview() {
        final File pipFile = new File(getFilesDir(), "pip_cmd.txt");
        if (bgHandler == null) return;
        bgHandler.postDelayed(new Runnable() {
            String lastState = "OFF";
            @Override public void run() {
                if (!bridgeRunning || isFinishing() || bgHandler == null) return;
                if (pollingActive) {
                    try {
                        if (pipFile.exists()) {
                            final String cmd = new String(Files.readAllBytes(pipFile.toPath())).trim();
                            if (!cmd.equals(lastState)) {
                                lastState = cmd;
                                mainHandler.post(() -> {
                                    if (isFinishing()) return;
                                    if (cmd.equals("ON")) {
                                        if (hdmiPreviewView == null) {
                                            DisplayMetrics dm = getResources().getDisplayMetrics();
                                            float sx = dm.widthPixels / 1920f, sy = dm.heightPixels / 1080f;
                                            hdmiPreviewView = new TvView(MainActivity.this);
                                            FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(
                                                    Math.round(350 * sx), Math.round(166 * sy));
                                            lp.leftMargin = Math.round(84 * sx);
                                            lp.topMargin = Math.round(812 * sy);
                                            addContentView(hdmiPreviewView, lp);
                                        }
                                        tuneFirstHdmiPreview();
                                    } else if (hdmiPreviewView != null) {
                                        hdmiPreviewView.reset();
                                        hdmiPreviewView.setVisibility(View.GONE);
                                    }
                                });
                            }
                        }
                    } catch (Exception ignored) {}
                }
                if (bgHandler != null) bgHandler.postDelayed(this, 250);
            }
        }, 500);
    }

    private void tuneFirstHdmiPreview() {
        try {
            TvInputManager mgr = (TvInputManager) getSystemService(TV_INPUT_SERVICE);
            if (mgr == null) return;
            for (TvInputInfo info : mgr.getTvInputList()) {
                if (info.getType() == TvInputInfo.TYPE_HDMI) {
                    hdmiPreviewView.setVisibility(View.VISIBLE);
                    hdmiPreviewView.tune(info.getId(), TvContract.buildChannelUriForPassthroughInput(info.getId()));
                    return;
                }
            }
        } catch (Exception ignored) {}
    }
}
