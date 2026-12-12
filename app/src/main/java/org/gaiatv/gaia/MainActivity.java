package org.gaiatv.gaia;

import android.app.ActivityManager;
import android.app.AlarmManager;
import android.app.NativeActivity;
import android.app.PendingIntent;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.database.Cursor;
import android.media.AudioManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.provider.Settings;
import android.util.Log;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.SurfaceHolder;
import android.view.WindowManager;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileOutputStream;
import java.io.FileReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

public class MainActivity extends NativeActivity {
    private static final String TAG = "GAIA";
    private volatile boolean bridgeRunning = true;
    private long lastStickNavMs = 0L;
    private boolean stickWasActive = false;
    private volatile String lastWatchNextUri = "";
    private volatile boolean ttsLoopActive = false;
    private final android.os.Handler mainHandler = new android.os.Handler(android.os.Looper.getMainLooper());
    private android.os.HandlerThread bgPollerThread;
    private android.os.Handler bgHandler;
    private final java.util.concurrent.ExecutorService gaiaIoExecutor = java.util.concurrent.Executors.newSingleThreadExecutor();
    private boolean pollingActive = false;

    private final Runnable pollRunnable = new Runnable() {
        @Override
        public void run() {
            if (!pollingActive || bgHandler == null) return;
            try {
                final String target = NativeBridge.nativePollLaunchTarget();
                if (target != null && !target.isEmpty()) {
                    Log.i(TAG, "GAIA-JNI-POLL -> " + target);
                    mainHandler.post(() -> dispatchLaunchTarget(target));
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
    private String pendingVpnRegion = "qc", pendingVpnAddress = "10.66.66.2/32", pendingVpnDns = "1.1.1.1";
    public static native void nativeClearInstalledApps();
    public static native void nativeClearWatchNext();

    public void syncInstalledAppsToRust() { exportAllInstalledTvApps(); }
    public void syncWatchNextToRust() { syncWatchNextPrograms(); }

    private android.media.tv.TvView hdmiPreviewView;

    private static volatile boolean sProcessBootEvaluated = false;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        bgPollerThread = new android.os.HandlerThread("GaiaBgPoller", android.os.Process.THREAD_PRIORITY_BACKGROUND);
        bgPollerThread.start();
        bgHandler = new android.os.Handler(bgPollerThread.getLooper());

        // 18. Watchdog Fail-Safe de bootloop (3 crashs en < 10 s) piloté par Rust fail_safe.rs
        // IMPORTANT : on ne compte comme "crash" que si l'Activity est créée de zéro par le système
        // (savedInstanceState == null ET pas de retour depuis une app lancée).
        // Un simple retour au premier plan depuis Netflix/Paramètres NE doit PAS incrémenter le compteur.
        final android.content.SharedPreferences failsafePrefs = getSharedPreferences("gaia_failsafe", Context.MODE_PRIVATE);
        int crashCount = failsafePrefs.getInt("boot_crash_count", 0);
        long lastBootEpochS = failsafePrefs.getLong("last_boot_epoch_s", 0);
        long nowS = System.currentTimeMillis() / 1000L;
        boolean isFirstLaunch = (savedInstanceState == null) && !sProcessBootEvaluated;
        sProcessBootEvaluated = true;
        // Ne compter que si c'est un vrai démarrage de processus Linux (pas un retour/recréation d'Activity)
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
                launchStockTvLauncher();
                finish();
                return;
            } else if (recoveryMode == 1) {
                Log.w(TAG, "GAIA-SAFE-MODE : Demarrage en Mode Sans Echec Minimal (Rust Watchdog)");
                android.widget.Toast.makeText(this, "Mode Sans Échec Minimal Activé", android.widget.Toast.LENGTH_LONG).show();
            }
        } else {
            // Retour depuis une app externe ou recréation légère : ne pas incrémenter
            Log.i(TAG, "GAIA-BOOT-RESUME : retour Activity (pas un crash), compteur inchangé=" + crashCount);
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
        startLiveCalendarWorker();
        startLiveDailyNewsWorker();
        exportAppIconsAtlasAndMedia();
        setupHdmiPipPreview();
        new android.os.Handler(android.os.Looper.getMainLooper()).postDelayed(this::exportAllInstalledTvApps, 3500);
        syncWatchNextPrograms();
        HdmiController.exportInputs(this);
        initAudioFocusManager();
        detectAndPushAvCapabilities();
    }

    private void extractBundledAssetsIfNeeded() {
        try {
            java.io.File outDir = new java.io.File(getFilesDir(), "assets");
            if (!outDir.exists()) outDir.mkdirs();
            String[] bundled = {
                "manga_brush_icons.etc2_rgba",
                "video_posters.etc2_rgba"
            };
            byte[] buf = new byte[16384];
            for (String name : bundled) {
                java.io.File dst = new java.io.File(outDir, name);
                if (dst.exists() && dst.length() > 0) continue;
                try (java.io.InputStream in = getAssets().open(name);
                     java.io.FileOutputStream out = new java.io.FileOutputStream(dst)) {
                    int n;
                    while ((n = in.read(buf)) > 0) {
                        out.write(buf, 0, n);
                    }
                    Log.i(TAG, "GAIA-ASSETS : Extrait " + name + " (" + dst.length() + " o)");
                } catch (Exception e) {
                    Log.w(TAG, "GAIA-ASSETS : Echec extraction " + name + ": " + e.getMessage());
                }
            }
        } catch (Exception e) {
            Log.w(TAG, "GAIA-ASSETS : Erreur extractBundledAssetsIfNeeded: " + e.getMessage());
        }
    }

    private void detectAndPushAvCapabilities() {
        int hdrMask = 0;
        int audioMask = 0;
        int volPct = 50;
        boolean muted = false;
        try {
            if (android.os.Build.VERSION.SDK_INT >= 24) {
                android.view.Display disp = getCurrentDisplayCompat();
                if (disp != null) {
                    android.view.Display.HdrCapabilities hdr = disp.getHdrCapabilities();
                    if (hdr != null) {
                        for (int t : hdr.getSupportedHdrTypes()) {
                            if (t == 1) hdrMask |= 1;      // Dolby Vision
                            else if (t == 2) hdrMask |= 2; // HDR10
                            else if (t == 3) hdrMask |= 4; // HLG
                            else if (t == 4) hdrMask |= 8; // HDR10+
                        }
                    }
                }
            }
            android.media.AudioManager am = (android.media.AudioManager) getSystemService(Context.AUDIO_SERVICE);
            if (am != null) {
                int maxV = am.getStreamMaxVolume(android.media.AudioManager.STREAM_MUSIC);
                int curV = am.getStreamVolume(android.media.AudioManager.STREAM_MUSIC);
                if (maxV > 0) volPct = (curV * 100) / maxV;
                if (android.os.Build.VERSION.SDK_INT >= 23) {
                    muted = am.isStreamMute(android.media.AudioManager.STREAM_MUSIC);
                    for (android.media.AudioDeviceInfo dev : am.getDevices(android.media.AudioManager.GET_DEVICES_OUTPUTS)) {
                        int type = dev.getType();
                        if (type == 10 || type == 29 || type == 9) { // ARC / eARC / HDMI
                            audioMask |= 1;
                        }
                        for (int enc : dev.getEncodings()) {
                            if (enc == 5 || enc == 6) audioMask |= 2;       // AC3 / E-AC3
                            else if (enc == 18) audioMask |= 4;             // E-AC3 JOC (Dolby Atmos)
                            else if (enc == 14 || enc == 8) audioMask |= 8; // TrueHD / DTS-HD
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

    private android.speech.tts.TextToSpeech gaiaTts;
    private boolean gaiaTtsReady = false;
    private final android.os.Handler ttsHandler = new android.os.Handler(android.os.Looper.getMainLooper());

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
                            gaiaTts.speak(txt, android.speech.tts.TextToSpeech.QUEUE_FLUSH, null, "gaia_tts");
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
            gaiaTts = new android.speech.tts.TextToSpeech(getApplicationContext(), status -> {
                if (status == android.speech.tts.TextToSpeech.SUCCESS) {
                    int res = gaiaTts.setLanguage(java.util.Locale.CANADA_FRENCH);
                    if (res == android.speech.tts.TextToSpeech.LANG_MISSING_DATA || res == android.speech.tts.TextToSpeech.LANG_NOT_SUPPORTED) {
                        gaiaTts.setLanguage(java.util.Locale.FRENCH);
                    }
                    gaiaTtsReady = true;
                }
            });
            startTtsPolling();
        } catch (Throwable t) {
            Log.w(TAG, "GAIA-TTS-INIT: " + t.getMessage());
        }
    }

    // 4. Audio Focus & Ducking Android (Coexistence Propre 24h/24)
    private void initAudioFocusManager() {
        try {
            final AudioManager am = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
            if (am == null) return;

            final AudioManager.OnAudioFocusChangeListener listener = focusChange -> {
                switch (focusChange) {
                    case AudioManager.AUDIOFOCUS_LOSS:
                    case AudioManager.AUDIOFOCUS_LOSS_TRANSIENT:
                        Log.i(TAG, "GAIA-AUDIOFOCUS-LOSS : Mute nappe Zen / Audio de fond");
                        NativeBridge.nativeSetAudioMuted(true);
                        break;
                    case AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK:
                        Log.i(TAG, "GAIA-AUDIOFOCUS-DUCK : Attenuation audio");
                        NativeBridge.nativeSetAudioMuted(true);
                        break;
                    case AudioManager.AUDIOFOCUS_GAIN:
                        Log.i(TAG, "GAIA-AUDIOFOCUS-GAIN : Reprise audio normale");
                        NativeBridge.nativeSetAudioMuted(false);
                        break;
                }
            };

            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                android.media.AudioAttributes attr = new android.media.AudioAttributes.Builder()
                    .setUsage(android.media.AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                    .setContentType(android.media.AudioAttributes.CONTENT_TYPE_SONIFICATION)
                    .build();
                android.media.AudioFocusRequest request = new android.media.AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)
                    .setAudioAttributes(attr)
                    .setOnAudioFocusChangeListener(listener)
                    .build();
                am.requestAudioFocus(request);
            } else {
                am.requestAudioFocus(listener, AudioManager.STREAM_MUSIC, AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK);
            }
            Log.i(TAG, "GAIA-AUDIOFOCUS-INIT : Coexistence audio geree");
        } catch (Throwable t) {
            Log.w(TAG, "GAIA-AUDIOFOCUS-ERR: " + t.getMessage());
        }
    }

    private android.media.audiofx.DynamicsProcessing globalDynProc = null;
    private android.net.nsd.NsdManager airplayNsdManager = null;
    private android.net.nsd.NsdManager.RegistrationListener airplayNsdListener = null;
    private android.net.nsd.NsdManager.RegistrationListener raopNsdListener = null;
    private android.app.AlertDialog airplayActiveDialog = null;
    private android.widget.VideoView airplayVideoView = null;
    private final Object weatherLock = new Object();

    private void registerAirPlayNsd(int port) {
        try {
            if (airplayNsdManager != null) {
                if (airplayNsdListener != null) {
                    try { airplayNsdManager.unregisterService(airplayNsdListener); } catch (Throwable ignored) {}
                    airplayNsdListener = null;
                }
                if (raopNsdListener != null) {
                    try { airplayNsdManager.unregisterService(raopNsdListener); } catch (Throwable ignored) {}
                    raopNsdListener = null;
                }
            }
            android.net.nsd.NsdServiceInfo info = new android.net.nsd.NsdServiceInfo();
            info.setServiceName("GAIA-TV");
            info.setServiceType("_airplay._tcp.");
            info.setPort(port);
            info.setAttribute("deviceid", "58:B6:23:00:A1:10");
            info.setAttribute("features", "0x5A7FFFF7,0x1E");
            info.setAttribute("model", "AppleTV3,2");
            info.setAttribute("srcvers", "220.68");
            info.setAttribute("flags", "0x4");
            info.setAttribute("vv", "2");

            android.net.nsd.NsdServiceInfo raop = new android.net.nsd.NsdServiceInfo();
            raop.setServiceName("58B62300A110@GAIA-TV");
            raop.setServiceType("_raop._tcp.");
            raop.setPort(port);
            raop.setAttribute("am", "AppleTV3,2");
            raop.setAttribute("cn", "0,1");
            raop.setAttribute("da", "true");
            raop.setAttribute("et", "0,3,5");
            raop.setAttribute("md", "0,1,2");
            raop.setAttribute("sv", "false");
            raop.setAttribute("tp", "UDP");
            raop.setAttribute("vn", "65537");
            raop.setAttribute("vs", "220.68");
            raop.setAttribute("sf", "0x4");

            airplayNsdManager = (android.net.nsd.NsdManager) getSystemService(Context.NSD_SERVICE);
            if (airplayNsdManager != null) {
                airplayNsdListener = new android.net.nsd.NsdManager.RegistrationListener() {
                    @Override public void onServiceRegistered(android.net.nsd.NsdServiceInfo s) {
                        Log.i(TAG, "GAIA-AIRPLAY -> mDNS enregistré: " + s.getServiceName());
                    }
                    @Override public void onRegistrationFailed(android.net.nsd.NsdServiceInfo s, int err) {
                        Log.w(TAG, "GAIA-AIRPLAY -> échec mDNS: " + err);
                    }
                    @Override public void onServiceUnregistered(android.net.nsd.NsdServiceInfo s) {}
                    @Override public void onUnregistrationFailed(android.net.nsd.NsdServiceInfo s, int err) {}
                };
                raopNsdListener = new android.net.nsd.NsdManager.RegistrationListener() {
                    @Override public void onServiceRegistered(android.net.nsd.NsdServiceInfo s) {
                        Log.i(TAG, "GAIA-RAOP -> mDNS enregistré: " + s.getServiceName());
                    }
                    @Override public void onRegistrationFailed(android.net.nsd.NsdServiceInfo s, int err) {}
                    @Override public void onServiceUnregistered(android.net.nsd.NsdServiceInfo s) {}
                    @Override public void onUnregistrationFailed(android.net.nsd.NsdServiceInfo s, int err) {}
                };
                airplayNsdManager.registerService(info, android.net.nsd.NsdManager.PROTOCOL_DNS_SD, airplayNsdListener);
                airplayNsdManager.registerService(raop, android.net.nsd.NsdManager.PROTOCOL_DNS_SD, raopNsdListener);
            }
        } catch (Throwable e) {
            Log.w(TAG, "GAIA-AIRPLAY NSD indisponible: " + e.getMessage());
        }
    }

    private void startLiveWeatherWorker() {
        new Thread(() -> {
            final java.io.File outFile = new java.io.File(getFilesDir(), "weather_live.txt");
            final java.io.File aqFile = new java.io.File(getFilesDir(), "air_quality_live.txt");
            final java.io.File cityFile = new java.io.File(getFilesDir(), "city_config.txt");
            while (bridgeRunning && !isFinishing()) {
                String cityName = "Québec";
                String lat = "46.8139";
                String lon = "-71.2080";
                String tz = "America/Toronto";
                try {
                    if (cityFile.exists()) {
                        String raw = new String(java.nio.file.Files.readAllBytes(cityFile.toPath()), java.nio.charset.StandardCharsets.UTF_8);
                        String first = raw.split("\\r?\\n")[0];
                        String[] parts = first.split("\\|");
                        if (parts.length >= 4) {
                            cityName = parts[0].trim();
                            lat = parts[1].trim();
                            lon = parts[2].trim();
                            tz = parts[3].trim();
                        }
                    }
                } catch (Throwable ignored) {}
                final String tzEnc = tz.replace("/", "%2F");
                final String urlStr =
                    "https://api.open-meteo.com/v1/forecast"
                    + "?latitude=" + lat + "&longitude=" + lon
                    + "&current=temperature_2m,weather_code"
                    + "&daily=weather_code,temperature_2m_max,temperature_2m_min"
                    + "&timezone=" + tzEnc + "&forecast_days=3";
                final String aqUrlStr =
                    "https://air-quality-api.open-meteo.com/v1/air-quality"
                    + "?latitude=" + lat + "&longitude=" + lon
                    + "&current=us_aqi,pm2_5";
                try {
                    java.net.HttpURLConnection conn = (java.net.HttpURLConnection) new java.net.URL(urlStr).openConnection();
                    conn.setConnectTimeout(6000);
                    conn.setReadTimeout(6000);
                    if (conn.getResponseCode() == 200) {
                        try (java.io.InputStream is = conn.getInputStream();
                             java.io.FileOutputStream fos = new java.io.FileOutputStream(outFile)) {
                            byte[] buf = new byte[2048];
                            int n;
                            while ((n = is.read(buf)) > 0) fos.write(buf, 0, n);
                        }
                        android.util.Log.i("GAIA-WEATHER", "Open-Meteo " + cityName + " mis à jour (" + lat + "," + lon + ")");
                    }
                    conn.disconnect();
                } catch (Exception e) {
                    android.util.Log.w("GAIA-WEATHER", "Sync météo reportée: " + e.getMessage());
                }
                try {
                    java.net.HttpURLConnection aqConn = (java.net.HttpURLConnection) new java.net.URL(aqUrlStr).openConnection();
                    aqConn.setConnectTimeout(6000);
                    aqConn.setReadTimeout(6000);
                    if (aqConn.getResponseCode() == 200) {
                        try (java.io.InputStream is = aqConn.getInputStream();
                             java.io.FileOutputStream fos = new java.io.FileOutputStream(aqFile)) {
                            byte[] buf = new byte[1024];
                            int n;
                            while ((n = is.read(buf)) > 0) fos.write(buf, 0, n);
                        }
                        android.util.Log.i("GAIA-WEATHER", "Qualité de l'air " + cityName + " mise à jour");
                    }
                    aqConn.disconnect();
                } catch (Exception e) {
                    android.util.Log.w("GAIA-WEATHER", "Sync qualité air reportée: " + e.getMessage());
                }
                synchronized (weatherLock) {
                    try { weatherLock.wait(15 * 60 * 1000L); } catch (InterruptedException ignored) { break; }
                }
            }
        }, "gaia-weather-sync").start();
    }

    private void startLiveDailyNewsWorker() {
        new Thread(() -> {
            final java.io.File outFile = new java.io.File(getFilesDir(), "news_live_v2.txt");
            while (bridgeRunning && !isFinishing()) {
                boolean needSync = !outFile.exists() || (System.currentTimeMillis() - outFile.lastModified()) > (4L * 3600L * 1000L);
                if (needSync) {
                    String[][] feeds = {
                        {"CANADA · QUÉBEC", "https://ici.radio-canada.ca/rss/4159"},
                        {"QUÉBEC · LE DEVOIR", "https://www.ledevoir.com/rss/manchettes.xml"},
                        {"MONDE · RFI", "https://www.rfi.fr/fr/rss"},
                        {"MONDE · LE MONDE", "https://www.lemonde.fr/international/rss_full.xml"},
                        {"SUISSE · RTS", "https://www.rts.ch/info/monde/?format=rss"},
                        {"EUROPE", "https://www.france24.com/fr/europe/rss"},
                        {"MOYEN-ORIENT", "https://www.france24.com/fr/moyen-orient/rss"},
                        {"ASIE-PACIFIQUE", "https://www.france24.com/fr/asie-pacifique/rss"},
                        {"AMÉRIQUES", "https://www.france24.com/fr/ameriques/rss"},
                        {"AFRIQUE", "https://www.france24.com/fr/afrique/rss"},
                        {"ÉCO & TECH", "https://www.france24.com/fr/eco-tech/rss"},
                        {"MONDE · R-C", "https://ici.radio-canada.ca/rss/4167"}
                    };
                    java.util.List<java.util.List<String>> buckets = new java.util.ArrayList<>();
                    for (String[] feedSpec : feeds) {
                        String defaultRegion = feedSpec[0];
                        String feedUrl = feedSpec[1];
                        java.util.List<String> bucket = new java.util.ArrayList<>();
                        try {
                            java.net.HttpURLConnection conn = (java.net.HttpURLConnection) new java.net.URL(feedUrl).openConnection();
                            conn.setConnectTimeout(6000);
                            conn.setReadTimeout(8000);
                            conn.setRequestProperty("User-Agent", "GAIA-TV-OS/1.0");
                            if (conn.getResponseCode() == 200) {
                                java.io.ByteArrayOutputStream baos = new java.io.ByteArrayOutputStream();
                                try (java.io.InputStream is = conn.getInputStream()) {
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
                                    if (content.length() > desc.length() + 30) {
                                        desc = content;
                                    }
                                    if (!title.isEmpty()) {
                                        if (desc.isEmpty()) desc = "Actualité internationale · Édition du jour.";
                                        String country = detectCountryTag(title + " " + desc, defaultRegion);
                                        bucket.add(country + "|" + title + "|" + desc);
                                    }
                                }
                            }
                            conn.disconnect();
                        } catch (Exception e) {
                            android.util.Log.w("GAIA-NEWS", "Sync RSS reportée (" + feedUrl + "): " + e.getMessage());
                        }
                        if (!bucket.isEmpty()) buckets.add(bucket);
                    }
                    java.util.List<String> merged = new java.util.ArrayList<>();
                    for (int round = 0; round < 4 && merged.size() < 16; round++) {
                        for (java.util.List<String> b : buckets) {
                            if (round < b.size() && merged.size() < 16) {
                                merged.add(b.get(round));
                            }
                        }
                    }
                    if (!merged.isEmpty()) {
                        try {
                            StringBuilder sb = new StringBuilder();
                            for (String l : merged) sb.append(l).append('\n');
                            java.nio.file.Files.write(outFile.toPath(), sb.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
                            android.util.Log.i("GAIA-NEWS", "Mise à jour monde OK (" + merged.size() + " dépêches)");
                        } catch (Exception ignored) {}
                    }
                }
                try { Thread.sleep(6L * 3600L * 1000L); } catch (InterruptedException ignored) { break; }
            }
        }, "gaia-news-sync").start();
    }

    private static String detectCountryTag(String text, String fallback) {
        String t = text.toLowerCase(java.util.Locale.ROOT);
        String[][] rules = {
            {"québec", "CANADA · QUÉBEC"}, {"quebec", "CANADA · QUÉBEC"}, {"montréal", "CANADA · QUÉBEC"},
            {"canada", "CANADA"}, {"ottawa", "CANADA"}, {"toronto", "CANADA"},
            {"états-unis", "ÉTATS-UNIS"}, {"etats-unis", "ÉTATS-UNIS"}, {"washington", "ÉTATS-UNIS"},
            {"new york", "ÉTATS-UNIS"}, {"trump", "ÉTATS-UNIS"}, {"californie", "ÉTATS-UNIS"},
            {"france", "FRANCE"}, {"paris", "FRANCE"}, {"macron", "FRANCE"},
            {"ukraine", "UKRAINE"}, {"kyiv", "UKRAINE"}, {"kiev", "UKRAINE"}, {"zelensky", "UKRAINE"},
            {"russie", "RUSSIE"}, {"moscou", "RUSSIE"}, {"poutine", "RUSSIE"},
            {"chine", "CHINE"}, {"pékin", "CHINE"}, {"beijing", "CHINE"},
            {"japon", "JAPON"}, {"tokyo", "JAPON"},
            {"corée", "CORÉE DU SUD"}, {"séoul", "CORÉE DU SUD"},
            {"allemagne", "ALLEMAGNE"}, {"berlin", "ALLEMAGNE"},
            {"royaume-uni", "ROYAUME-UNI"}, {"londres", "ROYAUME-UNI"}, {"angleterre", "ROYAUME-UNI"},
            {"italie", "ITALIE"}, {"rome", "ITALIE"},
            {"espagne", "ESPAGNE"}, {"madrid", "ESPAGNE"},
            {"brésil", "BRÉSIL"}, {"bresil", "BRÉSIL"}, {"mexique", "MEXIQUE"},
            {"haïti", "HAÏTI"}, {"haiti", "HAÏTI"},
            {"inde", "INDE"}, {"israël", "ISRAËL"}, {"israel", "ISRAËL"},
            {"gaza", "PROCHE-ORIENT"}, {"liban", "LIBAN"}, {"iran", "IRAN"}, {"syrie", "SYRIE"},
            {"turquie", "TURQUIE"}, {"australie", "AUSTRALIE"},
            {"maroc", "MAROC"}, {"algérie", "ALGÉRIE"}, {"tunisie", "TUNISIE"}, {"sénégal", "SÉNÉGAL"}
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
        String raw = xml.substring(gt + 1, e)
            .replace("<![CDATA[", "")
            .replace("]]>", "")
            .replaceAll("<[^>]+>", " ")
            .replace("&amp;", "&")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&#x27;", "'")
            .replace("&#8217;", "'")
            .replace("&nbsp;", " ")
            .replace("&apos;", "'")
            .replace("|", " ")
            .replaceAll("\\s+", " ")
            .trim();
        return raw;
    }

    private void startLiveCalendarWorker() {
        CalendarSyncHelper.startWorker(this, () -> bridgeRunning);
    }

    private void exportAppIconsAtlasAndMedia() {
        new Thread(() -> {
            final String[] pkgs = {
                "com.netflix.ninja", "org.smarttube.stable", "com.amazon.amazonvideo.livingroom",
                "com.disney.disneyplus", "com.plexapp.android", "tv.stremio.one"
            };
            try {
                android.graphics.Bitmap atlas = android.graphics.Bitmap.createBitmap(pkgs.length * 64, 64, android.graphics.Bitmap.Config.ARGB_8888);
                android.graphics.Canvas canvas = new android.graphics.Canvas(atlas);
                android.content.pm.PackageManager pm = getPackageManager();
                for (int i = 0; i < pkgs.length; i++) {
                    boolean drawn = false;
                    try {
                        android.graphics.drawable.Drawable d = pm.getApplicationIcon(pkgs[i]);
                        d.setBounds(i * 64, 0, (i + 1) * 64, 64);
                        d.draw(canvas);
                        drawn = true;
                    } catch (Exception ignored) {}
                    if (!drawn) {
                        int x0 = i * 64;
                        android.graphics.Paint p = new android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG);
                        android.graphics.RectF r = new android.graphics.RectF(x0 + 4, 4, x0 + 60, 60);
                        if (i == 3) {
                            // Disney+ : fond bleu nuit royal + badge stylisé
                            p.setColor(0xFF040E28);
                            canvas.drawRoundRect(r, 12, 12, p);
                            p.setColor(0xFFFFFFFF);
                            p.setTextSize(18);
                            p.setTextAlign(android.graphics.Paint.Align.CENTER);
                            p.setTypeface(android.graphics.Typeface.DEFAULT_BOLD);
                            canvas.drawText("D+", x0 + 32, 38, p);
                        } else if (i == 4) {
                            // Plex : fond sombre + chevron or
                            p.setColor(0xFF1F2326);
                            canvas.drawRoundRect(r, 12, 12, p);
                            p.setColor(0xFFE5A00D);
                            p.setStyle(android.graphics.Paint.Style.FILL);
                            android.graphics.Path path = new android.graphics.Path();
                            path.moveTo(x0 + 24, 18);
                            path.lineTo(x0 + 42, 32);
                            path.lineTo(x0 + 24, 46);
                            path.close();
                            canvas.drawPath(path, p);
                        } else if (i == 5) {
                            // Stremio : fond violet + cône cyan
                            p.setColor(0xFF261838);
                            canvas.drawRoundRect(r, 12, 12, p);
                            p.setColor(0xFF7F5AF0);
                            p.setStyle(android.graphics.Paint.Style.FILL);
                            android.graphics.Path path = new android.graphics.Path();
                            path.moveTo(x0 + 26, 18);
                            path.lineTo(x0 + 44, 32);
                            path.lineTo(x0 + 26, 46);
                            path.close();
                            canvas.drawPath(path, p);
                        }
                    }
                }
                java.nio.ByteBuffer buf = java.nio.ByteBuffer.allocate(atlas.getByteCount());
                atlas.copyPixelsToBuffer(buf);
                java.nio.file.Files.write(new java.io.File(getFilesDir(), "app_icons_atlas.rgba").toPath(), buf.array());
                atlas.recycle();
                android.util.Log.i("GAIA-ICONS", "Atlas d'icônes 384x64 exporté avec succès");
            } catch (Exception e) {
                android.util.Log.w("GAIA-ICONS", "Atlas icônes: " + e.getMessage());
            }
        }, "gaia-icons-export").start();
    }

    private void setupHdmiPipPreview() {
        final java.io.File pipFile = new java.io.File(getFilesDir(), "pip_cmd.txt");
        if (bgHandler == null) return;
        bgHandler.postDelayed(new Runnable() {
            String lastState = "OFF";
            @Override public void run() {
                if (!bridgeRunning || isFinishing() || bgHandler == null) return;
                if (pollingActive) {
                    try {
                        if (pipFile.exists()) {
                            final String cmd = new String(java.nio.file.Files.readAllBytes(pipFile.toPath())).trim();
                            if (!cmd.equals(lastState)) {
                                lastState = cmd;
                                mainHandler.post(() -> {
                                    if (isFinishing()) return;
                                    if (cmd.equals("ON")) {
                                        if (hdmiPreviewView == null) {
                                            android.util.DisplayMetrics dm = getResources().getDisplayMetrics();
                                            float sx = dm.widthPixels / 1920f;
                                            float sy = dm.heightPixels / 1080f;
                                            hdmiPreviewView = new android.media.tv.TvView(MainActivity.this);
                                            android.widget.FrameLayout.LayoutParams lp = new android.widget.FrameLayout.LayoutParams(
                                                Math.round(350 * sx), Math.round(166 * sy)
                                            );
                                            lp.leftMargin = Math.round(84 * sx);
                                            lp.topMargin  = Math.round(812 * sy);
                                            addContentView(hdmiPreviewView, lp);
                                        }
                                        tuneFirstHdmiPreview();
                                    } else if (hdmiPreviewView != null) {
                                        hdmiPreviewView.reset();
                                        hdmiPreviewView.setVisibility(android.view.View.GONE);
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
            android.media.tv.TvInputManager mgr = (android.media.tv.TvInputManager) getSystemService(TV_INPUT_SERVICE);
            if (mgr == null) return;
            for (android.media.tv.TvInputInfo info : mgr.getTvInputList()) {
                if (info.getType() == android.media.tv.TvInputInfo.TYPE_HDMI) {
                    hdmiPreviewView.setVisibility(android.view.View.VISIBLE);
                    hdmiPreviewView.tune(info.getId(), android.media.tv.TvContract.buildChannelUriForPassthroughInput(info.getId()));
                    return;
                }
            }
        } catch (Exception ignored) {}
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
        if (airplayNsdManager != null) {
            if (airplayNsdListener != null) {
                try { airplayNsdManager.unregisterService(airplayNsdListener); } catch (Throwable ignored) {}
                airplayNsdListener = null;
            }
            if (raopNsdListener != null) {
                try { airplayNsdManager.unregisterService(raopNsdListener); } catch (Throwable ignored) {}
                raopNsdListener = null;
            }
        }
        gaiaIoExecutor.shutdownNow();
        super.onDestroy();
    }

    @SuppressWarnings("deprecation")
    private android.view.Display getCurrentDisplayCompat() {
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            return getDisplay();
        }
        return getWindowManager().getDefaultDisplay();
    }

    private String lastControllerProfile = "";

    private static String detectControllerProfile(InputDevice dev) {
        if (dev == null) {
            return "Gamepad";
        }
        int vid = dev.getVendorId();
        String name = dev.getName() != null ? dev.getName().toLowerCase() : "";
        if (vid == 0x054C || name.contains("dualsense") || name.contains("wireless controller")) {
            return "DualSense";
        }
        if (vid == 0x045E || name.contains("xbox")) {
            return "Xbox";
        }
        if (vid == 0x2DC8 || name.contains("8bitdo")) {
            return "8BitDo";
        }
        if (vid == 0x057E || name.contains("pro controller")) {
            return "Switch Pro";
        }
        return "Gamepad";
    }

    @SuppressWarnings("deprecation")
    @Override
    public void onBackPressed() {
        // Ne ferme jamais GAIA-TV OS : géré en temps réel par le loop natif Rust (D-Pad / Escape / Back)
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (event != null) {
            int code = event.getKeyCode();
            boolean isDown = (event.getAction() == KeyEvent.ACTION_DOWN);
            int src = event.getSource();
            if (isDown && (((src & InputDevice.SOURCE_GAMEPAD) == InputDevice.SOURCE_GAMEPAD)
                    || ((src & InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK))) {
                String prof = detectControllerProfile(event.getDevice());
                if (!prof.equals(lastControllerProfile)) {
                    lastControllerProfile = prof;
                    Log.i(TAG, "GAIA-PAD -> profil=" + prof);
                }
            }

            // 18. Combinaison matérielle de secours (BACK + VOL_DOWN pendant 5s sans ADB) - Rust fail_safe.rs
            if (NativeBridge.nativeOnKeyEvent(code, isDown)) {
                Log.w(TAG, "GAIA-EMERGENCY-RESET : Combinaison BACK + VOL_DOWN detectee (5s) via Rust -> Repli Stock Launcher");
                launchStockTvLauncher();
                return true;
            }
            if (code == KeyEvent.KEYCODE_BUTTON_MODE) {
                if (isDown && event.getRepeatCount() == 0) {
                    triggerControllerHaptic(event.getDevice(), 25, 120);
                    NativeBridge.nativeOnKeyDown(code);
                }
                return true;
            }
            if (isDown && (code == KeyEvent.KEYCODE_BUTTON_X || code == KeyEvent.KEYCODE_BUTTON_Y)) {
                if (event.getRepeatCount() == 0) {
                    triggerControllerHaptic(event.getDevice(), 18, 80);
                    NativeBridge.nativeOnKeyDown(code);
                }
                return true;
            }
            if (isDown && code == KeyEvent.KEYCODE_BUTTON_START && event.getRepeatCount() == 0) {
                triggerControllerHaptic(event.getDevice(), 18, 80);
                NativeBridge.nativeOnKeyDown(KeyEvent.KEYCODE_MENU);
                return true;
            }
            if (event.getAction() == KeyEvent.ACTION_DOWN) {
                switch (code) {
                    case KeyEvent.KEYCODE_DPAD_LEFT:
                    case KeyEvent.KEYCODE_DPAD_RIGHT:
                    case KeyEvent.KEYCODE_DPAD_UP:
                    case KeyEvent.KEYCODE_DPAD_DOWN:
                        triggerControllerHaptic(event.getDevice(), 15, 60);
                        break;
                    case KeyEvent.KEYCODE_DPAD_CENTER:
                    case KeyEvent.KEYCODE_ENTER:
                    case KeyEvent.KEYCODE_BUTTON_A:
                        triggerControllerHaptic(event.getDevice(), 25, 120);
                        break;
                    case KeyEvent.KEYCODE_BACK:
                    case KeyEvent.KEYCODE_BUTTON_B:
                    case KeyEvent.KEYCODE_ESCAPE:
                        triggerControllerHaptic(event.getDevice(), 20, 80);
                        break;
                    case KeyEvent.KEYCODE_BUTTON_MODE:
                    case KeyEvent.KEYCODE_HOME:
                        break;
                    default:
                        if (event.getRepeatCount() == 0) {
                            int scan = event.getScanCode();
                            Log.i("GAIA-KEY", "keyCode=" + code + " scanCode=" + scan + " name=" + KeyEvent.keyCodeToString(code));
                            // Boutons dédiés télécommande TCL / Google TV : Netflix, YouTube, Prime Video
                            if (code == KeyEvent.KEYCODE_BUTTON_4 || code == 289 || code == 297 || (code == 0 && (scan == 0x000c0078 || scan == 259 || scan == 291))) {
                                triggerControllerHaptic(event.getDevice(), 25, 120);
                                launchAndroidTvApp("com.netflix.ninja,netflix");
                                return true;
                            }
                            if (code == KeyEvent.KEYCODE_BUTTON_3 || code == 290 || code == 298 || (code == 0 && (scan == 0x000c0077 || scan == 258 || scan == 290))) {
                                triggerControllerHaptic(event.getDevice(), 25, 120);
                                launchAndroidTvApp("com.google.android.youtube.tv,org.smarttube.stable,com.teamsmart.videomanager.tv,youtube");
                                return true;
                            }
                            if (code == KeyEvent.KEYCODE_BUTTON_5 || code == 291 || code == 292 || code == 299 || code == 4099 || (code == 0 && (scan == 260 || scan == 292 || scan == 240))) {
                                triggerControllerHaptic(event.getDevice(), 25, 120);
                                launchAndroidTvApp("com.amazon.amazonvideo.livingroom,com.amazon.avod,prime");
                                return true;
                            }
                        }
                        break;
                }
            }
        }
        return super.dispatchKeyEvent(event);
    }

    @Override
    public boolean onGenericMotionEvent(MotionEvent event) {
        if ((event.getSource() & InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK
                && event.getAction() == MotionEvent.ACTION_MOVE) {
            float lx = event.getAxisValue(MotionEvent.AXIS_X);
            float ly = event.getAxisValue(MotionEvent.AXIS_Y);
            float hx = event.getAxisValue(MotionEvent.AXIS_HAT_X);
            float hy = event.getAxisValue(MotionEvent.AXIS_HAT_Y);
            float rx = event.getAxisValue(MotionEvent.AXIS_Z);
            float ry = event.getAxisValue(MotionEvent.AXIS_RZ);
            float lt = event.getAxisValue(MotionEvent.AXIS_LTRIGGER);
            float rt = event.getAxisValue(MotionEvent.AXIS_RTRIGGER);
            nativeOnGamepadAxes(lx, ly, rx, ry, lt, rt);
            long now = System.currentTimeMillis();

            float navX = Math.abs(hx) > 0.50f ? hx : lx;
            float navY = Math.abs(hy) > 0.50f ? hy : ly;
            boolean stickActive = (Math.abs(navX) > 0.42f || Math.abs(navY) > 0.42f || lt > 0.65f || rt > 0.65f);
            long debounce = stickWasActive ? 130L : 0L;

            if (stickActive && (now - lastStickNavMs >= debounce)) {
                int keyCode = 0;
                if (Math.abs(navX) >= Math.abs(navY)) {
                    if (navX < -0.42f) keyCode = KeyEvent.KEYCODE_DPAD_LEFT;
                    else if (navX > 0.42f) keyCode = KeyEvent.KEYCODE_DPAD_RIGHT;
                } else {
                    if (navY < -0.42f) keyCode = KeyEvent.KEYCODE_DPAD_UP;
                    else if (navY > 0.42f) keyCode = KeyEvent.KEYCODE_DPAD_DOWN;
                }
                if (keyCode == 0) {
                    if (lt > 0.65f) keyCode = KeyEvent.KEYCODE_BUTTON_L1;
                    else if (rt > 0.65f) keyCode = KeyEvent.KEYCODE_BUTTON_R1;
                }

                if (keyCode != 0) {
                    lastStickNavMs = now;
                    stickWasActive = true;
                    triggerControllerHaptic(event.getDevice(), 15, 60);
                    NativeBridge.nativeOnKeyDown(keyCode);
                    return true;
                }
            } else if (!stickActive) {
                stickWasActive = false;
            }
        }
        return super.onGenericMotionEvent(event);
    }

    private void startTvStatusPoller() {
        Thread poller = new Thread(() -> {
            while (bridgeRunning) {
                try {
                    AudioManager am = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
                    boolean musicActive = (am != null && am.isMusicActive());
                    String wnTitle = "";
                    String wnUri = "";

                    try (Cursor c = getContentResolver().query(
                            Uri.parse("content://android.media.tv/watch_next_program"),
                            new String[]{"title", "intent_uri"},
                            null, null, null)) {
                        if (c != null && c.moveToFirst()) {
                            String t = c.getString(0);
                            String u = c.getString(1);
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

    private void writeInternalFile(String name, String content) {
        try {
            File f = new File(getFilesDir(), name);
            try (FileOutputStream fos = new FileOutputStream(f, false)) {
                fos.write(content.getBytes(StandardCharsets.UTF_8));
            }
        } catch (Throwable ignored) {}
    }

    private void startRustCommandWatcher() {
        final File cmdFile = new File(getFilesDir(), "launch_cmd.txt");
        if (cmdFile.exists()) cmdFile.delete();

        // Fallback fichier legacy (gaia::fail_safe côté Rust gère déjà le socket @gaia_tv_ipc)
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
                            runOnUiThread(() -> executeCubeCommand(cmd));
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

    private void triggerControllerHaptic(InputDevice dev, int ms, int amplitude) {
        try {
            if (dev != null) {
                if (Build.VERSION.SDK_INT >= 31) {
                    android.os.VibratorManager vm = dev.getVibratorManager();
                    if (vm != null) {
                        Vibrator vib = vm.getDefaultVibrator();
                        if (vib != null && vib.hasVibrator()) {
                            vib.vibrate(VibrationEffect.createOneShot(ms, amplitude));
                            return;
                        }
                    }
                }
                Vibrator vib = dev.getVibrator();
                if (vib != null && vib.hasVibrator()) {
                    if (Build.VERSION.SDK_INT >= 26) {
                        vib.vibrate(VibrationEffect.createOneShot(ms, amplitude));
                    } else {
                        vib.vibrate(ms);
                    }
                    return;
                }
            }
        } catch (Throwable ignored) {}
        triggerHaptic(ms);
    }

    private void triggerHaptic(int ms) {
        try {
            Vibrator v = (Vibrator) getSystemService(Context.VIBRATOR_SERVICE);
            if (v != null && v.hasVibrator()) {
                if (Build.VERSION.SDK_INT >= 26) {
                    v.vibrate(VibrationEffect.createOneShot(ms, VibrationEffect.DEFAULT_AMPLITUDE));
                } else {
                    v.vibrate(ms);
                }
            }
        } catch (Throwable ignored) {}
    }

    private void dispatchLaunchTarget(String target) {
        if (target == null || target.isEmpty()) return;
        try {
            if (target.startsWith("APP:")) {
                triggerHaptic(28);
                launchAndroidTvApp(target.substring(4));
            } else if (target.startsWith("GAME:")) {
                triggerHaptic(35);
                String[] parts = target.substring(5).split(":");
                if (parts.length >= 4) {
                    launchRetroGame(parts[0], parts[1], parts[2], parts[3]);
                }
            } else if (target.startsWith("HDMI:")) {
                triggerHaptic(28);
                switchTvSource(target.substring(5));
            } else if (target.startsWith("SYS:")) {
                triggerHaptic(28);
                executeCubeCommand(target.substring(4));
            } else if (target.startsWith("MOONLIGHT:")) {
                // 16. Streaming PC Puissance en 1-Clic (Moonlight / Sunshine)
                triggerHaptic(35);
                String[] parts = target.substring(10).split(":");
                String appName = parts.length > 0 ? parts[0] : "Desktop";
                String appId = parts.length > 1 ? parts[1] : "0";
                String uuid = parts.length > 2 ? parts[2] : "";
                launchMoonlightDirect(appName, appId, uuid);
            } else if (target.startsWith("WAD:")) {
                Log.i(TAG, "GAIA-LAUNCH-WAD-NATIVE : " + target);
            }
        } catch (Throwable t) {
            Log.e(TAG, "GAIA-DISPATCH-ERR: " + t.getMessage());
        }
    }

    private void launchMoonlightDirect(String appName, String appId, String uuid) {
        try {
            // 2. Wake-on-LAN (WoL) avant Moonlight
            sendWakeOnLanPacket();

            Intent i = new Intent();
            i.setComponent(new ComponentName("com.limelight", "com.limelight.ShortcutTrampoline"));
            if (uuid != null && !uuid.isEmpty()) {
                i.putExtra("UUID", uuid);
            }
            i.putExtra("Name", appName);
            if (appId != null && !appId.isEmpty() && !appId.equals("0")) {
                i.putExtra("AppId", appId);
            }
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_NO_ANIMATION);
            startActivity(i);
            overridePendingTransition(0, 0);
            Log.i(TAG, "GAIA-MOONLIGHT-DIRECT -> " + appName);
        } catch (Throwable t) {
            Log.w(TAG, "GAIA-MOONLIGHT-FALLBACK: " + t.getMessage());
            launchAndroidTvApp("com.limelight");
        }
    }

    private void sendWakeOnLanPacket() {
        new Thread(() -> {
            try {
                // Magic packet WoL (6x 0xFF + 16x MAC broadcast, lit wol_mac.txt si présent)
                byte[] mac = new byte[] { (byte)0x70, (byte)0x85, (byte)0xC2, (byte)0x58, (byte)0x1B, (byte)0x9E };
                java.io.File macFile = new java.io.File(getFilesDir(), "wol_mac.txt");
                if (macFile.exists()) {
                    String rawMac = new String(java.nio.file.Files.readAllBytes(macFile.toPath()), java.nio.charset.StandardCharsets.UTF_8).trim();
                    String[] parts = rawMac.split("[:-]");
                    if (parts.length == 6) {
                        byte[] parsed = new byte[6];
                        boolean ok = true;
                        for (int i = 0; i < 6; i++) {
                            try { parsed[i] = (byte) Integer.parseInt(parts[i], 16); }
                            catch (NumberFormatException e) { ok = false; break; }
                        }
                        if (ok) mac = parsed;
                    }
                }
                byte[] bytes = new byte[102];
                for (int i = 0; i < 6; i++) bytes[i] = (byte) 0xFF;
                for (int i = 6; i < 102; i++) bytes[i] = mac[i % 6];
                java.net.DatagramSocket socket = new java.net.DatagramSocket();
                socket.setBroadcast(true);
                java.net.DatagramPacket packet = new java.net.DatagramPacket(bytes, bytes.length, java.net.InetAddress.getByName("255.255.255.255"), 9);
                socket.send(packet);
                socket.close();
                Log.i(TAG, "GAIA-WOL : Magic Packet WoL broadcast envoye (port 9)");
            } catch (Throwable t) {
                Log.w(TAG, "GAIA-WOL-ERR: " + t.getMessage());
            }
        }).start();
    }

    private void launchStockTvLauncher() {
        try {
            Intent intent = new Intent(Intent.ACTION_MAIN);
            intent.addCategory(Intent.CATEGORY_HOME);
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            List<ResolveInfo> list = getPackageManager().queryIntentActivities(intent, PackageManager.MATCH_DEFAULT_ONLY);
            for (ResolveInfo info : list) {
                String pkg = info.activityInfo.packageName;
                if (!pkg.equals(getPackageName())) {
                    Intent stockIntent = new Intent(Intent.ACTION_MAIN);
                    stockIntent.addCategory(Intent.CATEGORY_HOME);
                    stockIntent.setPackage(pkg);
                    stockIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                    startActivity(stockIntent);
                    Log.i(TAG, "GAIA-FAILSAFE-FALLBACK-OK -> " + pkg);
                    return;
                }
            }
        } catch (Throwable t) {
            Log.e(TAG, "GAIA-FAILSAFE-ERR: " + t.getMessage());
        }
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
            java.util.ArrayList<String> res = data.getStringArrayListExtra(android.speech.RecognizerIntent.EXTRA_RESULTS);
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
                        java.net.HttpURLConnection c = (java.net.HttpURLConnection) new java.net.URL("http://127.0.0.1:8080" + fRoute).openConnection();
                        c.getResponseCode();
                        c.disconnect();
                    } catch (Throwable ignored) {}
                }).start();
            }
        }
    }

    private void launchDirectRomPath(String romPath) {
        String lo = romPath.toLowerCase();
        String core = "pcsx_rearmed_libretro_android.so";
        if (lo.endsWith(".sfc") || lo.endsWith(".smc")) core = "snes9x2010_libretro_android.so";
        else if (lo.endsWith(".nes")) core = "nestopia_libretro_android.so";
        else if (lo.endsWith(".gba")) core = "mgba_libretro_android.so";
        else if (lo.endsWith(".gb") || lo.endsWith(".gbc")) core = "gambatte_libretro_android.so";
        else if (lo.endsWith(".md") || lo.endsWith(".gen")) core = "genesis_plus_gx_libretro_android.so";
        else if (lo.endsWith(".zip") || lo.endsWith(".7z")) core = "fbneo_libretro_android.so";

        String corePath = "/data/data/com.retroarch.ra32/cores/" + core;
        if (!new java.io.File(corePath).exists()) {
            java.io.File sd = new java.io.File("/sdcard/RetroArch/cores/" + core);
            if (sd.exists()) corePath = sd.getAbsolutePath();
        }
        try {
            try { Runtime.getRuntime().exec(new String[]{"am", "force-stop", "com.retroarch.ra32"}).waitFor(); } catch (Throwable ignored) {}
            Intent intent = new Intent(Intent.ACTION_MAIN);
            intent.setComponent(new ComponentName("com.retroarch.ra32", "com.retroarch.browser.retroactivity.RetroActivityFuture"));
            intent.putExtra("ROM", romPath);
            intent.putExtra("LIBRETRO", corePath);
            intent.putExtra("CONFIGFILE", "/storage/emulated/0/Android/data/com.retroarch.ra32/files/retroarch.cfg");
            intent.putExtra("DATADIR", "/data/data/com.retroarch.ra32");
            intent.putExtra("SDCARD", "/storage/emulated/0");
            intent.putExtra("EXTERNAL", "/storage/emulated/0/Android/data/com.retroarch.ra32/files");
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_NO_ANIMATION);
            startActivity(intent);
            overridePendingTransition(0, 0);
            Log.i(TAG, "GAIA-DIRECT-ROM -> " + romPath + " (" + corePath + ")");
        } catch (Throwable e) {
            Log.w(TAG, "GAIA-DIRECT-ROM-FAIL: " + e.getMessage());
            launchAndroidTvApp("com.retroarch.ra32,com.retroarch,org.libretro.retroarch");
        }
    }

    private void writeStoreStatus(String id, String state, int pct, String msg) {
        try {
            java.io.File st = new java.io.File(getFilesDir(), "store_status.json");
            String json = "{\"id\":\"" + id + "\",\"state\":\"" + state + "\",\"pct\":" + pct + ",\"msg\":\"" + msg.replace("\"", "'") + "\"}";
            java.nio.file.Files.write(st.toPath(), json.getBytes(java.nio.charset.StandardCharsets.UTF_8));
        } catch (Throwable ignored) {}
    }

    private void handleStoreDownload(String spec) {
        final String[] parts = spec.split("\\|", 4);
        if (parts.length < 4) return;
        final String id = parts[0];
        final String urlStr = parts[1];
        final String fileName = parts[2];
        final boolean isWad = "1".equals(parts[3]);
        new Thread(() -> {
            writeStoreStatus(id, "downloading", 0, "Connexion...");
            try {
                String curUrl = urlStr;
                java.net.HttpURLConnection conn = null;
                for (int hop = 0; hop < 6; hop++) {
                    conn = (java.net.HttpURLConnection) new java.net.URL(curUrl).openConnection();
                    conn.setInstanceFollowRedirects(false);
                    conn.setConnectTimeout(15000);
                    conn.setReadTimeout(30000);
                    conn.setRequestProperty("User-Agent", "GAIA-TV-OS/1.0");
                    int code = conn.getResponseCode();
                    if (code == 301 || code == 302 || code == 303 || code == 307 || code == 308) {
                        String loc = conn.getHeaderField("Location");
                        conn.disconnect();
                        if (loc == null || loc.isEmpty()) break;
                        curUrl = loc;
                    } else {
                        break;
                    }
                }
                if (conn == null || conn.getResponseCode() >= 400) {
                    writeStoreStatus(id, "error", 0, "HTTP " + (conn != null ? conn.getResponseCode() : 0));
                    return;
                }
                int total = conn.getContentLength();
                java.io.File outDir = isWad
                    ? new java.io.File(getFilesDir(), "wads")
                    : getExternalFilesDir(android.os.Environment.DIRECTORY_DOWNLOADS);
                if (outDir == null) outDir = new java.io.File(getFilesDir(), "apks");
                if (!outDir.exists()) outDir.mkdirs();
                java.io.File outFile = new java.io.File(outDir, fileName);
                try (java.io.InputStream in = conn.getInputStream();
                     java.io.FileOutputStream fos = new java.io.FileOutputStream(outFile)) {
                    byte[] buf = new byte[16384];
                    long done = 0;
                    int lastPct = -1;
                    int r;
                    while ((r = in.read(buf)) > 0) {
                        fos.write(buf, 0, r);
                        done += r;
                        int pct = total > 0 ? (int) Math.min(99, (done * 100L) / total) : 50;
                        if (pct != lastPct && pct % 5 == 0) {
                            lastPct = pct;
                            writeStoreStatus(id, "downloading", pct, (done / 1024) + " Ko");
                        }
                    }
                }
                if (isWad && fileName.toLowerCase().endsWith(".zip")) {
                    try (java.util.zip.ZipInputStream zis = new java.util.zip.ZipInputStream(new java.io.FileInputStream(outFile))) {
                        java.util.zip.ZipEntry ze;
                        while ((ze = zis.getNextEntry()) != null) {
                            String zn = new java.io.File(ze.getName()).getName();
                            if (zn.toLowerCase().endsWith(".wad")) {
                                java.io.File wf = new java.io.File(outDir, zn.toUpperCase());
                                try (java.io.FileOutputStream wos = new java.io.FileOutputStream(wf)) {
                                    byte[] b = new byte[8192];
                                    int n;
                                    while ((n = zis.read(b)) > 0) wos.write(b, 0, n);
                                }
                            }
                        }
                    }
                    outFile.delete();
                    writeStoreStatus(id, "done", 100, "WAD installé dans GAIA");
                } else if (!isWad && fileName.toLowerCase().endsWith(".apk")) {
                    writeStoreStatus(id, "done", 100, "Installation de " + fileName + "...");
                    installApkViaPackageInstaller(id, outFile);
                } else {
                    writeStoreStatus(id, "done", 100, "Téléchargé");
                }
                Log.i(TAG, "GAIA-STORE-DL-OK -> " + id);
            } catch (Throwable e) {
                Log.w(TAG, "GAIA-STORE-DL-ERR: " + e.getMessage());
                writeStoreStatus(id, "error", 0, e.getMessage() != null ? e.getMessage() : "Erreur réseau");
            }
        }, "gaia-store-dl").start();
    }

    private void installApkViaPackageInstaller(String id, java.io.File apkFile) {
        try {
            android.content.pm.PackageInstaller pi = getPackageManager().getPackageInstaller();
            android.content.pm.PackageInstaller.SessionParams params =
                new android.content.pm.PackageInstaller.SessionParams(
                    android.content.pm.PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            int sessionId = pi.createSession(params);
            try (android.content.pm.PackageInstaller.Session session = pi.openSession(sessionId);
                 java.io.InputStream in = new java.io.FileInputStream(apkFile);
                 java.io.OutputStream out = session.openWrite("base.apk", 0, apkFile.length())) {
                byte[] buf = new byte[16384];
                int r;
                while ((r = in.read(buf)) > 0) out.write(buf, 0, r);
                session.fsync(out);
                String action = "org.gaiatv.gaia.ACTION_PKG_INSTALL_" + sessionId;
                android.content.BroadcastReceiver br = new android.content.BroadcastReceiver() {
                    @Override
                    public void onReceive(Context ctx, Intent intent) {
                        try { unregisterReceiver(this); } catch (Throwable ignored) {}
                        int status = intent.getIntExtra(android.content.pm.PackageInstaller.EXTRA_STATUS, -1);
                        if (status == android.content.pm.PackageInstaller.STATUS_PENDING_USER_ACTION) {
                            Intent confirm = intent.getParcelableExtra(Intent.EXTRA_INTENT);
                            if (confirm != null) {
                                confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                                startActivity(confirm);
                            }
                        } else if (status == android.content.pm.PackageInstaller.STATUS_SUCCESS) {
                            writeStoreStatus(id, "done", 100, "Installé !");
                            exportAllInstalledTvApps();
                        } else {
                            String msg = intent.getStringExtra(android.content.pm.PackageInstaller.EXTRA_STATUS_MESSAGE);
                            writeStoreStatus(id, "error", 0, msg != null ? msg : "Échec install");
                        }
                    }
                };
                android.content.IntentFilter filter = new android.content.IntentFilter(action);
                if (android.os.Build.VERSION.SDK_INT >= 33) {
                    registerReceiver(br, filter, Context.RECEIVER_NOT_EXPORTED);
                } else {
                    registerReceiver(br, filter);
                }
                Intent cb = new Intent(action).setPackage(getPackageName());
                int flags = android.app.PendingIntent.FLAG_UPDATE_CURRENT | android.app.PendingIntent.FLAG_MUTABLE;
                android.app.PendingIntent sender = android.app.PendingIntent.getBroadcast(this, sessionId, cb, flags);
                session.commit(sender.getIntentSender());
            }
        } catch (Throwable ex) {
            Log.w(TAG, "GAIA-STORE-INSTALL-ERR: " + ex.getMessage());
            writeStoreStatus(id, "error", 0, "Install err: " + ex.getMessage());
        }
    }

    private void switchTvSource(String sourceId) {
        try {
            android.media.tv.TvInputManager tvMgr = (android.media.tv.TvInputManager) getSystemService(Context.TV_INPUT_SERVICE);
            if (tvMgr != null) {
                for (android.media.tv.TvInputInfo info : tvMgr.getTvInputList()) {
                    if (info.getType() == android.media.tv.TvInputInfo.TYPE_HDMI &&
                        (info.getId().toUpperCase().contains(sourceId.toUpperCase())
                            || info.getId().endsWith("/" + sourceId))) {
                        Intent hdmiIntent = new Intent(
                            Intent.ACTION_VIEW,
                            android.media.tv.TvContract.buildChannelUriForPassthroughInput(info.getId())
                        );
                        hdmiIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                        startActivity(hdmiIntent);
                        Log.i(TAG, "GAIA-TVINPUT-OK -> " + info.getId());
                        return;
                    }
                }
            }
        } catch (Throwable e) {
            Log.w(TAG, "TvInputManager fallback: " + e.getMessage());
        }
        launchTclTvInput(sourceId);
    }

    private void executeCubeCommand(String rawCmd) {
        try {
            if (rawCmd.startsWith("APP:")) {
                triggerHaptic(28);
                launchAndroidTvApp(rawCmd.substring(4));
            } else if (rawCmd.startsWith("GAME:")) {
                triggerHaptic(35);
                String[] parts = rawCmd.substring(5).split(":");
                if (parts.length >= 4) {
                    launchRetroGame(parts[0], parts[1], parts[2], parts[3]);
                }
            } else if (rawCmd.startsWith("HDMI:")) {
                triggerHaptic(28);
                launchTclTvInput(rawCmd.substring(5));
            } else if (rawCmd.startsWith("SYS:")) {
                triggerHaptic(28);
                String act = rawCmd.substring(4).trim();
                if (act.equals("gaia_settings")) {
                    startActivity(new Intent(Settings.ACTION_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                } else if (act.equals("gaia_vault")) {
                    launchAndroidTvApp("com.tcl.ui_mediaCenter,com.ghisler.android.TotalCommander,com.lonelycatgames.Xplore,com.android.documentsui,com.tcl.multimedia,files,explorer");
                }
            } else if (rawCmd.startsWith("WAD:")) {
                Log.i(TAG, "GAIA-WAD-CMD -> " + rawCmd);
            } else if (rawCmd.startsWith("CAST:")) {
                triggerHaptic(28);
                String url = rawCmd.substring(5).trim();
                if (url.startsWith("http://") || url.startsWith("https://")) {
                    Intent viewIntent = new Intent(Intent.ACTION_VIEW, Uri.parse(url))
                            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                    if (url.contains("youtube.com") || url.contains("youtu.be")) {
                        String[] ytPkgs = new String[] {
                            "org.smarttube.stable",
                            "com.teamsmart.videomanager.tv",
                            "com.google.android.youtube.tv"
                        };
                        for (String pkg : ytPkgs) {
                            if (getPackageManager().getLaunchIntentForPackage(pkg) != null) {
                                viewIntent.setPackage(pkg);
                                break;
                            }
                        }
                    }
                    startActivity(viewIntent);
                    Log.i(TAG, "GAIA-CAST-OK -> " + url);
                }
            } else if (rawCmd.startsWith("DL_WAD:")) {
                String[] parts = rawCmd.substring(7).split("\\|", 2);
                if (parts.length == 2) {
                    final String wadUrl = parts[0].trim();
                    final String fname = parts[1].trim();
                    new Thread(() -> {
                        try {
                            java.io.File wadsDir = new java.io.File(getFilesDir(), "wads");
                            if (!wadsDir.exists()) wadsDir.mkdirs();
                            java.io.File outWad = new java.io.File(wadsDir, fname);
                            java.net.HttpURLConnection c = (java.net.HttpURLConnection) new java.net.URL(wadUrl).openConnection();
                            c.setInstanceFollowRedirects(true);
                            c.setConnectTimeout(10000);
                            c.setReadTimeout(20000);
                            if (c.getResponseCode() == 200) {
                                try (java.io.InputStream is = c.getInputStream();
                                     java.io.FileOutputStream fos = new java.io.FileOutputStream(outWad)) {
                                    byte[] buf = new byte[8192];
                                    int n;
                                    while ((n = is.read(buf)) > 0) fos.write(buf, 0, n);
                                }
                                Log.i(TAG, "GAIA-FREEDOOM-OK -> " + outWad.getAbsolutePath());
                            }
                            c.disconnect();
                        } catch (Throwable e) {
                            Log.w(TAG, "GAIA-FREEDOOM-ERR: " + e.getMessage());
                        }
                    }, "gaia-dl-wad").start();
                }
            } else if (rawCmd.startsWith("ALARM:")) {
                String val = rawCmd.substring(6).trim();
                android.app.AlarmManager am = (android.app.AlarmManager) getSystemService(Context.ALARM_SERVICE);
                Intent wakeIntent = new Intent(this, MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
                int flags = android.app.PendingIntent.FLAG_UPDATE_CURRENT | android.app.PendingIntent.FLAG_IMMUTABLE;
                android.app.PendingIntent pi = android.app.PendingIntent.getActivity(this, 4242, wakeIntent, flags);
                if (am != null) {
                    if ("OFF".equalsIgnoreCase(val)) {
                        am.cancel(pi);
                        Log.i(TAG, "GAIA-ALARM -> annulé");
                    } else {
                        String[] hm = val.split(":");
                        if (hm.length == 2) {
                            int h = Integer.parseInt(hm[0]);
                            int m = Integer.parseInt(hm[1]);
                            java.util.Calendar cal = java.util.Calendar.getInstance();
                            cal.set(java.util.Calendar.HOUR_OF_DAY, h);
                            cal.set(java.util.Calendar.MINUTE, m);
                            cal.set(java.util.Calendar.SECOND, 0);
                            if (cal.getTimeInMillis() <= System.currentTimeMillis()) {
                                cal.add(java.util.Calendar.DAY_OF_YEAR, 1);
                            }
                            try {
                                am.setExactAndAllowWhileIdle(android.app.AlarmManager.RTC_WAKEUP, cal.getTimeInMillis(), pi);
                            } catch (SecurityException se) {
                                am.setAndAllowWhileIdle(android.app.AlarmManager.RTC_WAKEUP, cal.getTimeInMillis(), pi);
                            }
                            Log.i(TAG, "GAIA-ALARM -> programmé à " + val);
                        }
                    }
                }
            } else if (rawCmd.startsWith("AIRPLAY_NSD:")) {
                try {
                    int p = Integer.parseInt(rawCmd.substring(12).trim());
                    registerAirPlayNsd(p);
                } catch (Throwable ignored) {}
            } else if (rawCmd.startsWith("AIRPLAY_VIDEO:")) {
                final String url = rawCmd.substring(14).trim();
                if (url.startsWith("http://") || url.startsWith("https://")) {
                    mainHandler.post(() -> {
                        try {
                            if (airplayActiveDialog != null && airplayActiveDialog.isShowing()) {
                                airplayActiveDialog.dismiss();
                            }
                            android.widget.FrameLayout box = new android.widget.FrameLayout(this);
                            box.setBackgroundColor(android.graphics.Color.BLACK);
                            android.widget.VideoView vv = new android.widget.VideoView(this);
                            android.widget.FrameLayout.LayoutParams lp = new android.widget.FrameLayout.LayoutParams(
                                    android.view.ViewGroup.LayoutParams.MATCH_PARENT,
                                    android.view.ViewGroup.LayoutParams.MATCH_PARENT,
                                    android.view.Gravity.CENTER);
                            box.addView(vv, lp);
                            android.widget.MediaController mc = new android.widget.MediaController(this);
                            mc.setAnchorView(vv);
                            vv.setMediaController(mc);
                            vv.setVideoURI(Uri.parse(url));
                            android.app.AlertDialog dlg = new android.app.AlertDialog.Builder(
                                    this, android.R.style.Theme_Black_NoTitleBar_Fullscreen)
                                    .setView(box)
                                    .create();
                            dlg.setOnDismissListener(d -> {
                                try { vv.stopPlayback(); } catch (Throwable ignored) {}
                                airplayVideoView = null;
                            });
                            dlg.setOnKeyListener((dialog, keyCode, event) -> {
                                if (event.getAction() != android.view.KeyEvent.ACTION_DOWN) {
                                    return false;
                                }
                                try {
                                    if (keyCode == android.view.KeyEvent.KEYCODE_DPAD_CENTER
                                            || keyCode == android.view.KeyEvent.KEYCODE_ENTER
                                            || keyCode == android.view.KeyEvent.KEYCODE_NUMPAD_ENTER
                                            || keyCode == android.view.KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE
                                            || keyCode == android.view.KeyEvent.KEYCODE_SPACE) {
                                        if (vv.isPlaying()) vv.pause(); else vv.start();
                                        mc.show(3000);
                                        return true;
                                    } else if (keyCode == android.view.KeyEvent.KEYCODE_MEDIA_PLAY) {
                                        if (!vv.isPlaying()) vv.start();
                                        mc.show(3000);
                                        return true;
                                    } else if (keyCode == android.view.KeyEvent.KEYCODE_MEDIA_PAUSE) {
                                        if (vv.isPlaying()) vv.pause();
                                        mc.show(3000);
                                        return true;
                                    } else if (keyCode == android.view.KeyEvent.KEYCODE_DPAD_RIGHT
                                            || keyCode == android.view.KeyEvent.KEYCODE_MEDIA_FAST_FORWARD) {
                                        int dur = vv.getDuration();
                                        int next = vv.getCurrentPosition() + 10000;
                                        if (dur > 0 && next > dur) next = dur;
                                        vv.seekTo(next);
                                        mc.show(3000);
                                        return true;
                                    } else if (keyCode == android.view.KeyEvent.KEYCODE_DPAD_LEFT
                                            || keyCode == android.view.KeyEvent.KEYCODE_MEDIA_REWIND) {
                                        int prev = Math.max(0, vv.getCurrentPosition() - 10000);
                                        vv.seekTo(prev);
                                        mc.show(3000);
                                        return true;
                                    } else if (keyCode == android.view.KeyEvent.KEYCODE_BACK) {
                                        dialog.dismiss();
                                        return true;
                                    }
                                } catch (Throwable ignored) {}
                                return false;
                            });
                            vv.setOnPreparedListener(mp -> vv.start());
                            vv.setOnCompletionListener(mp -> dlg.dismiss());
                            vv.setOnErrorListener((mp, what, extra) -> {
                                dlg.dismiss();
                                try {
                                    startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url))
                                            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                                } catch (Throwable ignored) {}
                                return true;
                            });
                            airplayVideoView = vv;
                            airplayActiveDialog = dlg;
                            dlg.show();
                            Log.i(TAG, "GAIA-AIRPLAY-VIDEO -> " + url);
                        } catch (Throwable e) {
                            Log.w(TAG, "GAIA-AIRPLAY-VIDEO err: " + e.getMessage());
                        }
                    });
                }
            } else if (rawCmd.startsWith("AIRPLAY_PHOTO:")) {
                final String path = rawCmd.substring(14).trim();
                preparePhotoForScreensaver(path);
                mainHandler.post(() -> {
                    try {
                        if (airplayActiveDialog != null && airplayActiveDialog.isShowing()) {
                            airplayActiveDialog.dismiss();
                        }
                        android.graphics.Bitmap bmp = android.graphics.BitmapFactory.decodeFile(path);
                        if (bmp != null) {
                            android.widget.ImageView iv = new android.widget.ImageView(this);
                            iv.setBackgroundColor(android.graphics.Color.BLACK);
                            iv.setScaleType(android.widget.ImageView.ScaleType.FIT_CENTER);
                            iv.setImageBitmap(bmp);
                            android.app.AlertDialog dlg = new android.app.AlertDialog.Builder(
                                    this, android.R.style.Theme_Black_NoTitleBar_Fullscreen)
                                    .setView(iv)
                                    .create();
                            iv.setOnClickListener(v -> dlg.dismiss());
                            airplayVideoView = null;
                            airplayActiveDialog = dlg;
                            dlg.show();
                            Log.i(TAG, "GAIA-AIRPLAY-PHOTO -> " + path);
                        }
                    } catch (Throwable e) {
                        Log.w(TAG, "GAIA-AIRPLAY-PHOTO err: " + e.getMessage());
                    }
                });
            } else if (rawCmd.startsWith("PREP_PHOTO:")) {
                final String path = rawCmd.substring(11).trim();
                preparePhotoForScreensaver(path);
            } else if (rawCmd.startsWith("AIRPLAY_RATE:")) {
                try {
                    final float r = Float.parseFloat(rawCmd.substring(13).trim());
                    mainHandler.post(() -> {
                        if (airplayVideoView != null) {
                            if (r <= 0.01f) airplayVideoView.pause();
                            else airplayVideoView.start();
                        }
                    });
                } catch (Throwable ignored) {}
            } else if (rawCmd.startsWith("AIRPLAY_SEEK:")) {
                try {
                    final int ms = Math.round(Float.parseFloat(rawCmd.substring(13).trim()) * 1000.0f);
                    mainHandler.post(() -> {
                        if (airplayVideoView != null) airplayVideoView.seekTo(Math.max(0, ms));
                    });
                } catch (Throwable ignored) {}
            } else if (rawCmd.equals("AIRPLAY_STOP")) {
                mainHandler.post(() -> {
                    if (airplayActiveDialog != null && airplayActiveDialog.isShowing()) {
                        airplayActiveDialog.dismiss();
                    }
                    airplayVideoView = null;
                });
                Log.i(TAG, "GAIA-AIRPLAY-STOP");
            } else if (rawCmd.startsWith("NIGHT_DRC:")) {
                boolean enable = rawCmd.endsWith("ON");
                try {
                    if (android.os.Build.VERSION.SDK_INT >= 28) {
                        if (globalDynProc == null) {
                            globalDynProc = new android.media.audiofx.DynamicsProcessing(0);
                        }
                        globalDynProc.setEnabled(enable);
                        Log.i(TAG, "GAIA-AUDIO-DRC -> global DynamicsProcessing=" + enable);
                    }
                } catch (Throwable e) {
                    Log.w(TAG, "DynamicsProcessing session 0 indisponible: " + e.getMessage());
                }
            } else if (rawCmd.equals("WX_REFRESH")) {
                synchronized (weatherLock) { weatherLock.notifyAll(); }
                Log.i(TAG, "GAIA-WEATHER -> refresh immédiat déclenché");
            } else if (rawCmd.startsWith("VOL:")) {
                try {
                    int pct = Math.max(0, Math.min(100, Integer.parseInt(rawCmd.substring(4).trim())));
                    android.media.AudioManager am = (android.media.AudioManager) getSystemService(Context.AUDIO_SERVICE);
                    if (am != null) {
                        int maxV = am.getStreamMaxVolume(android.media.AudioManager.STREAM_MUSIC);
                        int targetV = Math.round((pct / 100.0f) * maxV);
                        am.setStreamVolume(android.media.AudioManager.STREAM_MUSIC, targetV, 0);
                        Log.i(TAG, "GAIA-VOL -> " + pct + "% (" + targetV + "/" + maxV + ")");
                    }
                } catch (Throwable ignored) {}
            } else if (rawCmd.startsWith("ROM_PATH:")) {
                launchDirectRomPath(rawCmd.substring(9).trim());
            } else if (rawCmd.startsWith("CAST_URL:")) {
                final String url = rawCmd.substring(9).trim();
                runOnUiThread(() -> {
                    try {
                        startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                    } catch (Throwable e) {
                        Log.w(TAG, "GAIA-CAST-ERR: " + e.getMessage());
                    }
                });
            } else if (rawCmd.startsWith("PHOTO_FRAME:")) {
                MediaHandoffHelper.showPhotoSlideshow(this, rawCmd.substring(12).trim());
            } else if (rawCmd.startsWith("KBD_TEXT:")) {
                final String txt = rawCmd.substring(9).trim();
                runOnUiThread(() -> {
                    try {
                        android.content.ClipboardManager cm = (android.content.ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
                        if (cm != null) {
                            cm.setPrimaryClip(android.content.ClipData.newPlainText("GAIA", txt));
                        }
                        android.widget.Toast.makeText(this, "GAIA : " + txt, android.widget.Toast.LENGTH_LONG).show();
                    } catch (Throwable ignored) {}
                });
            } else if (rawCmd.equals("VOICE_LISTEN")) {
                runOnUiThread(() -> {
                    try {
                        Intent vi = new Intent(android.speech.RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
                        vi.putExtra(android.speech.RecognizerIntent.EXTRA_LANGUAGE_MODEL, android.speech.RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
                        vi.putExtra(android.speech.RecognizerIntent.EXTRA_LANGUAGE, "fr-CA");
                        vi.putExtra(android.speech.RecognizerIntent.EXTRA_PROMPT, "GAIA-TV OS : Dites une commande (DOOM, Globe, Cinéma, Nuit...)");
                        startActivityForResult(vi, 7742);
                    } catch (Throwable e) {
                        android.widget.Toast.makeText(this, "Micro vocal non disponible sur cette TV", android.widget.Toast.LENGTH_SHORT).show();
                    }
                });
            } else if (rawCmd.startsWith("PIP_MEDIA:")) {
                final String url = rawCmd.substring(10).trim();
                runOnUiThread(() -> {
                    try {
                        Intent pi = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
                        pi.setDataAndType(Uri.parse(url), "video/*");
                        pi.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                        startActivity(pi);
                    } catch (Throwable e) {
                        try { startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); } catch (Throwable ignored) {}
                    }
                });
            } else if (rawCmd.equals("MEDIA:PLAY_PAUSE") || rawCmd.equals("MEDIA:NEXT") || rawCmd.equals("MEDIA:PREV")) {
                final int kc = rawCmd.equals("MEDIA:NEXT") ? KeyEvent.KEYCODE_MEDIA_NEXT
                    : (rawCmd.equals("MEDIA:PREV") ? KeyEvent.KEYCODE_MEDIA_PREVIOUS : KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE);
                AudioManager am = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
                if (am != null) {
                    long nowMs = android.os.SystemClock.uptimeMillis();
                    am.dispatchMediaKeyEvent(new KeyEvent(nowMs, nowMs, KeyEvent.ACTION_DOWN, kc, 0));
                    am.dispatchMediaKeyEvent(new KeyEvent(nowMs, nowMs, KeyEvent.ACTION_UP, kc, 0));
                }
            } else if (rawCmd.equals("VPN:OFF")) {
                Intent vi = new Intent(this, GaiaVpnService.class);
                vi.setAction(GaiaVpnService.ACTION_STOP);
                startService(vi);
            } else if (rawCmd.startsWith("VPN:QC:") || rawCmd.startsWith("VPN:FR:")) {
                final String reg = rawCmd.startsWith("VPN:FR:") ? "fr" : "qc";
                final String payload = rawCmd.substring(7);
                final String[] parts = payload.split("\\|", 2);
                pendingVpnRegion = reg;
                pendingVpnAddress = parts.length > 0 && !parts[0].isEmpty() ? parts[0].trim() : "10.66.66.2/32";
                pendingVpnDns = parts.length > 1 && !parts[1].isEmpty() ? parts[1].trim() : "1.1.1.1";
                runOnUiThread(() -> {
                    Intent prep = android.net.VpnService.prepare(this);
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
            } else if (rawCmd.startsWith("STORE_DL:")) {
                handleStoreDownload(rawCmd.substring(9));
            } else if (rawCmd.equals("SETTINGS:WIFI") || rawCmd.equals("SETTINGS:NETWORK") || rawCmd.equals("SETTINGS:ETHERNET")) {
                openNetworkSettings();
            } else if (rawCmd.equals("WATCHNEXT:OPEN") && !lastWatchNextUri.isEmpty()) {
                Intent i = Intent.parseUri(lastWatchNextUri, Intent.URI_INTENT_SCHEME);
                i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(i);
            } else if (rawCmd.startsWith("KILL:")) {
                ActivityManager am = (ActivityManager) getSystemService(Context.ACTIVITY_SERVICE);
                for (String p : rawCmd.substring(5).split(",")) {
                    String clean = p.trim();
                    if (!clean.isEmpty() && am != null) am.killBackgroundProcesses(clean);
                }
                System.gc();
                triggerHaptic(45);
            } else if (rawCmd.startsWith("INFO:")) {
                String pkg = rawCmd.substring(5).split(",")[0].trim();
                Intent i = new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + pkg));
                i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(i);
            } else if (rawCmd.equals("VAULT:OPEN")) {
                launchAndroidTvApp("com.tcl.ui_mediaCenter,com.ghisler.android.TotalCommander,com.lonelycatgames.Xplore,com.android.documentsui,com.tcl.multimedia,files,explorer");
            } else if (rawCmd.equals("SLEEP_TV")) {
                setAudioOnlyScreenDim(true);
                try {
                    android.app.Instrumentation inst = new android.app.Instrumentation();
                    new Thread(() -> { try { inst.sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_SLEEP); } catch (Throwable ignored) {} }).start();
                } catch (Throwable ignored) {}
            } else if (rawCmd.equals("SETTINGS:TV")) {
                startActivity(new Intent(Settings.ACTION_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            } else if (rawCmd.startsWith("RELOAD_WAD:")) {
                String targetWad = rawCmd.substring(11).trim();
                Log.i(TAG, "GAIA-IPC : Demande de reload pour le WAD -> " + targetWad);
                writeInternalFile("autorun_wad.txt", targetWad);
                triggerHaptic(40);
                restartProcess();
            }
        } catch (Throwable e) {
            Log.e(TAG, "GAIA-LAUNCH-ERR (" + rawCmd + "): " + e.getMessage());
        }
    }

    private void restartProcess() {
        Log.i(TAG, "GAIA-HOT-RESTART : Lancement du trampoline RestartActivity (:restart)...");
        try {
            Intent intent = new Intent(this, RestartActivity.class);
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(intent);
            finish();
        } catch (Throwable t) {
            Log.e(TAG, "GAIA-HOT-RESTART-ERR : " + t.getMessage());
        } finally {
            new Thread(() -> {
                try { Thread.sleep(60); } catch (InterruptedException ignored) {}
                android.os.Process.killProcess(android.os.Process.myPid());
                System.exit(0);
            }).start();
        }
    }

    private void launchRetroGame(String id, String system, String core, String romTag) {
        Log.i(TAG, "GAIA-LAUNCH-RETRO-GAME -> id=" + id + ", sys=" + system + ", core=" + core + ", tag=" + romTag);
        String[] sysDirs = {
            "/sdcard/ROMs/" + system,
            "/storage/emulated/0/ROMs/" + system,
            "/sdcard/RetroArch/roms/" + system,
            "/sdcard/ROMs",
            "/storage/emulated/0/ROMs"
        };
        String[] exts = {".chd", ".cue", ".bin", ".iso", ".pbp", ".sfc", ".smc", ".md", ".gen", ".zip", ".7z", ".wad"};

        java.io.File romFile = null;
        for (String dirPath : sysDirs) {
            java.io.File d = new java.io.File(dirPath);
            if (d.exists() && d.isDirectory()) {
                java.io.File[] files = d.listFiles();
                if (files != null) {
                    for (java.io.File f : files) {
                        String name = f.getName().toLowerCase();
                        if (name.contains(romTag.toLowerCase())) {
                            for (String ext : exts) {
                                if (name.endsWith(ext)) {
                                    romFile = f;
                                    break;
                                }
                            }
                        }
                        if (romFile != null) break;
                    }
                }
            }
            if (romFile != null) break;
        }

        String coreName = core.endsWith(".so") ? core : (core + "_libretro_android.so");
        String corePath = "/data/data/com.retroarch.ra32/cores/" + coreName;
        if (!new java.io.File(corePath).exists()) {
            java.io.File sdCore = new java.io.File("/sdcard/RetroArch/cores/" + coreName);
            if (sdCore.exists()) corePath = sdCore.getAbsolutePath();
            else {
                java.io.File sdDl = new java.io.File("/sdcard/RetroArch/downloads/" + coreName);
                if (sdDl.exists()) corePath = sdDl.getAbsolutePath();
            }
        }

        if (romFile != null) {
            try {
                try {
                    Runtime.getRuntime().exec(new String[]{"am", "force-stop", "com.retroarch.ra32"}).waitFor();
                } catch (Throwable ignored) {}
                Intent intent = new Intent(Intent.ACTION_MAIN);
                intent.setComponent(new ComponentName(
                    "com.retroarch.ra32",
                    "com.retroarch.browser.retroactivity.RetroActivityFuture"
                ));
                intent.putExtra("ROM", romFile.getAbsolutePath());
                intent.putExtra("LIBRETRO", corePath);
                intent.putExtra("CONFIGFILE", "/storage/emulated/0/Android/data/com.retroarch.ra32/files/retroarch.cfg");
                intent.putExtra("IME", "com.android.inputmethod.latin/.LatinIME");
                intent.putExtra("DATADIR", "/data/data/com.retroarch.ra32");
                intent.putExtra("APK", "/data/app/com.retroarch.ra32/base.apk");
                intent.putExtra("SDCARD", "/storage/emulated/0");
                intent.putExtra("EXTERNAL", "/storage/emulated/0/Android/data/com.retroarch.ra32/files");
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_NO_ANIMATION);
                Log.i(TAG, "GAIA-RETROARCH-FUTURE-RUN -> ROM: " + romFile.getAbsolutePath() + ", CORE: " + corePath);
                startActivity(intent);
                overridePendingTransition(0, 0);
                return;
            } catch (Throwable e) {
                Log.e(TAG, "GAIA-RETROARCH-FAIL", e);
            }
        } else {
            Log.w(TAG, "GAIA-ROM-NOT-FOUND -> " + romTag + " dans /sdcard/ROMs/" + system);
            runOnUiThread(() -> {
                try {
                    android.widget.Toast.makeText(this, "Jeu " + id.toUpperCase() + " : Placez la ROM dans /sdcard/ROMs/" + system + "/", android.widget.Toast.LENGTH_LONG).show();
                } catch (Throwable ignored) {}
            });
            launchAndroidTvApp("com.retroarch.ra32,com.retroarch,org.libretro.retroarch");
        }
    }

    private void launchAndroidTvApp(String candidatesCsv) {
        // Routage direct RetroArch multi-systèmes (PS1, SNES, Genesis, Arcade)
        if (candidatesCsv.contains("retroarch") || candidatesCsv.contains("gta1") || candidatesCsv.contains("gta2")) {
            String[] parts = candidatesCsv.split(",");
            String gameTag = parts.length > 0 ? parts[parts.length - 1].trim().toLowerCase() : "";

            if (!gameTag.isEmpty() && !gameTag.contains(".")) {
                java.io.File romFile = null;
                String coreName = "pcsx_rearmed_libretro_android.so";
                String[] sysDirs = {"/sdcard/ROMs/PS1", "/sdcard/ROMs/SNES", "/sdcard/ROMs/Genesis", "/sdcard/ROMs/Arcade"};
                String[] exts = {".cue", ".chd", ".bin", ".iso", ".pbp", ".sfc", ".smc", ".md", ".gen", ".zip"};

                for (String sys : sysDirs) {
                    for (String ext : exts) {
                        java.io.File testF = new java.io.File(sys + "/" + gameTag + ext);
                        if (testF.exists()) {
                            romFile = testF;
                            if (sys.contains("SNES")) coreName = "snes9x2010_libretro_android.so";
                            else if (sys.contains("Genesis")) coreName = "genesis_plus_gx_libretro_android.so";
                            else if (sys.contains("Arcade")) coreName = "fbneo_libretro_android.so";
                            break;
                        }
                    }
                    if (romFile != null) break;
                }

                if (romFile == null) {
                    for (String sys : sysDirs) {
                        java.io.File dir = new java.io.File(sys);
                        if (dir.exists() && dir.isDirectory()) {
                            java.io.File[] list = dir.listFiles();
                            if (list != null) {
                                for (java.io.File f : list) {
                                    String name = f.getName().toLowerCase();
                                    if (name.startsWith(gameTag)) {
                                        romFile = f;
                                        if (sys.contains("SNES")) coreName = "snes9x2010_libretro_android.so";
                                        else if (sys.contains("Genesis")) coreName = "genesis_plus_gx_libretro_android.so";
                                        else if (sys.contains("Arcade")) coreName = "fbneo_libretro_android.so";
                                        break;
                                    }
                                }
                            }
                        }
                        if (romFile != null) break;
                    }
                }

                if (romFile != null) {
                    String romPath = romFile.getAbsolutePath();
                    String corePath = "/data/data/com.retroarch.ra32/cores/" + coreName;
                    if (!new java.io.File(corePath).exists()) {
                        java.io.File sdCore = new java.io.File("/sdcard/RetroArch/cores/" + coreName);
                        if (sdCore.exists()) {
                            corePath = sdCore.getAbsolutePath();
                        } else {
                            java.io.File sdDlCore = new java.io.File("/sdcard/RetroArch/downloads/" + coreName);
                            if (sdDlCore.exists()) corePath = sdDlCore.getAbsolutePath();
                        }
                    }

                    try {
                        try {
                            Runtime.getRuntime().exec(new String[]{"am", "force-stop", "com.retroarch.ra32"}).waitFor();
                        } catch (Throwable ignored) {}
                        Intent raIntent = new Intent();
                        raIntent.setComponent(new ComponentName("com.retroarch.ra32", "com.retroarch.browser.mainmenu.MainMenuActivity"));
                        raIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
                        raIntent.putExtra("ROM", romPath);
                        raIntent.putExtra("LIBRETRO", corePath);
                        Log.i(TAG, "GAIA-LAUNCH-RETROARCH -> ROM: " + romPath + ", CORE: " + corePath);
                        startActivity(raIntent);
                        return;
                    } catch (Throwable e) {
                        Log.e(TAG, "GAIA-LAUNCH-RETROARCH-FAIL", e);
                    }
                }
            }
        }

        PackageManager pm = getPackageManager();
        String[] candidates = candidatesCsv.split(",");

        // 1. Correspondance exacte (Leanback TV puis Standard)
        for (String rawPkg : candidates) {
            String pkg = rawPkg.trim();
            if (pkg.isEmpty()) continue;
            Intent intent = pm.getLeanbackLaunchIntentForPackage(pkg);
            if (intent == null) intent = pm.getLaunchIntentForPackage(pkg);
            if (intent != null) {
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED);
                Log.i(TAG, "GAIA-LAUNCH-OK [Exact] -> " + pkg);
                startActivity(intent);
                return;
            }
        }

        // 2. Auto-découverte par mot-clé dans LEANBACK_LAUNCHER + LAUNCHER standard
        List<ResolveInfo> allApps = new ArrayList<>();
        allApps.addAll(pm.queryIntentActivities(new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LEANBACK_LAUNCHER), 0));
        allApps.addAll(pm.queryIntentActivities(new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0));

        for (ResolveInfo info : allApps) {
            String foundPkg = info.activityInfo.packageName.toLowerCase();
            String foundLabel = info.loadLabel(pm).toString().toLowerCase();
            for (String cand : candidates) {
                String tok = cand.trim().toLowerCase();
                if (!tok.isEmpty() && !tok.contains(".") && (foundPkg.contains(tok) || foundLabel.contains(tok))) {
                    Intent launch = new Intent(Intent.ACTION_MAIN)
                        .setComponent(new ComponentName(info.activityInfo.packageName, info.activityInfo.name))
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED);
                    Log.i(TAG, "GAIA-LAUNCH-OK [Auto] -> " + info.activityInfo.packageName);
                    startActivity(launch);
                    return;
                }
            }
        }

        // 3. Repli Play Store TV si l'application n'est pas encore installée
        Log.w(TAG, "GAIA-LAUNCH-MISS -> Play Store pour " + candidates[0].trim());
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=" + candidates[0].trim()))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        } catch (Throwable ignored) {}
    }

    private void launchTclTvInput(String port) {
        HdmiController.switchInput(this, port, () -> launchAndroidTvApp("com.tcl.tv,com.tcl.tvinput,tv"));
    }

    private void exportAllInstalledTvApps() {
        new Thread(() -> {
            try {
                try { nativeClearInstalledApps(); } catch (Throwable ignored) {}
                android.content.pm.PackageManager pm = getPackageManager();
                android.content.Intent intent = new android.content.Intent(android.content.Intent.ACTION_MAIN, null);
                intent.addCategory(android.content.Intent.CATEGORY_LEANBACK_LAUNCHER);
                java.util.List<android.content.pm.ResolveInfo> apps = pm.queryIntentActivities(intent, 0);
                StringBuilder listSb = new StringBuilder();
                int limit = Math.min(apps.size(), 64);
                for (int i = 0; i < limit; i++) {
                    android.content.pm.ResolveInfo ri = apps.get(i);
                    String pkg = ri.activityInfo.packageName;
                    String lbl = ri.loadLabel(pm).toString().replace("|", " ");
                    listSb.append(pkg).append('|').append(lbl).append('\n');
                    try { nativeRegisterInstalledApp(lbl, pkg); } catch (Throwable ignored) {}
                }
                java.nio.file.Files.write(
                    new java.io.File(getFilesDir(), "installed_apps.txt").toPath(),
                    listSb.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8)
                );
                android.util.Log.i("GAIA-APPS", "Tiroir dynamique exporté : " + limit + " apps");
            } catch (Exception e) {
                android.util.Log.w("GAIA-APPS", "Export apps: " + e.getMessage());
            }
        }, "gaia-all-apps").start();
    }

    private void syncWatchNextPrograms() {
        new Thread(() -> {
            try {
                try { nativeClearWatchNext(); } catch (Throwable ignored) {}
                android.net.Uri uri = android.net.Uri.parse("content://android.media.tv/watch_next_program");
                android.database.Cursor c = getContentResolver().query(
                    uri, new String[]{"title", "intent_uri"}, null, null, null
                );
                if (c != null) {
                    StringBuilder sb = new StringBuilder();
                    try {
                        while (c.moveToNext()) {
                            String title = c.getString(0);
                            String intentUri = c.getString(1);
                            if (title != null && intentUri != null) {
                                sb.append(title.replace("|", " ")).append('|').append(intentUri).append('\n');
                                try { nativeRegisterWatchNext(title, intentUri); } catch (Throwable ignored) {}
                            }
                        }
                    } finally {
                        c.close();
                    }
                    java.nio.file.Files.write(
                        new java.io.File(getFilesDir(), "watch_next.txt").toPath(),
                        sb.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8)
                    );
                }
            } catch (Exception ignored) {}
        }, "gaia-watch-next").start();
    }

    public void setAudioOnlyScreenDim(boolean dim) {
        runOnUiThread(() -> {
            android.view.WindowManager.LayoutParams lp = getWindow().getAttributes();
            lp.screenBrightness = dim ? 0.01f : -1.0f;
            getWindow().setAttributes(lp);
        });
    }

    // === GAIA-TV OS : FALLBACK GOOGLE PLAY STORE TV & RACCOURCI RESEAU WI-FI / ETHERNET ===
    private void openPlayStoreFallback(String rawPkg) {
        if (rawPkg == null) return;
        String pkg = rawPkg.split(",")[0].trim();
        if (pkg.isEmpty()) return;
        try {
            android.content.Intent market = new android.content.Intent(
                android.content.Intent.ACTION_VIEW,
                android.net.Uri.parse("market://details?id=" + pkg)
            );
            market.addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(market);
            android.util.Log.i("GAIA", "GAIA-PLAYSTORE-FALLBACK [market] -> " + pkg);
        } catch (Throwable e1) {
            try {
                android.content.Intent web = new android.content.Intent(
                    android.content.Intent.ACTION_VIEW,
                    android.net.Uri.parse("https://play.google.com/store/apps/details?id=" + pkg)
                );
                web.addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(web);
                android.util.Log.i("GAIA", "GAIA-PLAYSTORE-FALLBACK [web] -> " + pkg);
            } catch (Throwable e2) {
                android.util.Log.e("GAIA", "GAIA-PLAYSTORE-FALLBACK echec pour " + pkg + " : " + e2.getMessage());
            }
        }
    }

    private void preparePhotoForScreensaver(final String srcPath) {
        if (srcPath == null || srcPath.isEmpty()) return;
        gaiaIoExecutor.execute(() -> {
            android.graphics.Bitmap bmp = null;
            android.graphics.Bitmap oriented = null;
            android.graphics.Bitmap scaled = null;
            try {
                java.io.File src = new java.io.File(srcPath);
                if (!src.isFile()) return;

                final int targetW = 1280;
                final int targetH = 720;

                // Passe 1 : lecture des dimensions sans allocation pixels (anti-OOM 48 Mpx, Lot 8.5)
                android.graphics.BitmapFactory.Options bounds = new android.graphics.BitmapFactory.Options();
                bounds.inJustDecodeBounds = true;
                android.graphics.BitmapFactory.decodeFile(srcPath, bounds);
                if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return;

                int sample = 1;
                int halfW = bounds.outWidth / 2;
                int halfH = bounds.outHeight / 2;
                while ((halfW / sample) >= targetW && (halfH / sample) >= targetH) {
                    sample *= 2;
                }

                // Passe 2 : décodage sous-échantillonné
                android.graphics.BitmapFactory.Options decodeOpts = new android.graphics.BitmapFactory.Options();
                decodeOpts.inSampleSize = sample;
                decodeOpts.inPreferredConfig = android.graphics.Bitmap.Config.ARGB_8888;
                bmp = android.graphics.BitmapFactory.decodeFile(srcPath, decodeOpts);
                if (bmp == null || bmp.getWidth() <= 0 || bmp.getHeight() <= 0) return;

                // Orientation EXIF (rotation 90/180/270 & miroirs, Lot 8.5)
                try {
                    android.media.ExifInterface exif = new android.media.ExifInterface(srcPath);
                    int ori = exif.getAttributeInt(
                            android.media.ExifInterface.TAG_ORIENTATION,
                            android.media.ExifInterface.ORIENTATION_NORMAL);
                    android.graphics.Matrix m = new android.graphics.Matrix();
                    boolean needsTransform = true;
                    switch (ori) {
                        case android.media.ExifInterface.ORIENTATION_ROTATE_90:
                            m.postRotate(90f);
                            break;
                        case android.media.ExifInterface.ORIENTATION_ROTATE_180:
                            m.postRotate(180f);
                            break;
                        case android.media.ExifInterface.ORIENTATION_ROTATE_270:
                            m.postRotate(270f);
                            break;
                        case android.media.ExifInterface.ORIENTATION_FLIP_HORIZONTAL:
                            m.postScale(-1f, 1f);
                            break;
                        case android.media.ExifInterface.ORIENTATION_FLIP_VERTICAL:
                            m.postScale(1f, -1f);
                            break;
                        case android.media.ExifInterface.ORIENTATION_TRANSPOSE:
                            m.postRotate(90f);
                            m.postScale(-1f, 1f);
                            break;
                        case android.media.ExifInterface.ORIENTATION_TRANSVERSE:
                            m.postRotate(270f);
                            m.postScale(-1f, 1f);
                            break;
                        default:
                            needsTransform = false;
                            break;
                    }
                    if (needsTransform) {
                        oriented = android.graphics.Bitmap.createBitmap(
                                bmp, 0, 0, bmp.getWidth(), bmp.getHeight(), m, true);
                        if (oriented != null && oriented != bmp) {
                            bmp.recycle();
                            bmp = oriented;
                            oriented = null;
                        }
                    }
                } catch (Throwable ignored) {}

                scaled = android.graphics.Bitmap.createBitmap(targetW, targetH, android.graphics.Bitmap.Config.ARGB_8888);
                android.graphics.Canvas canvas = new android.graphics.Canvas(scaled);
                canvas.drawColor(android.graphics.Color.BLACK);

                float srcW = bmp.getWidth();
                float srcH = bmp.getHeight();
                float scale = Math.max(targetW / srcW, targetH / srcH);
                float cropW = targetW / scale;
                float cropH = targetH / scale;
                int left = Math.max(0, Math.round((srcW - cropW) * 0.5f));
                int top = Math.max(0, Math.round((srcH - cropH) * 0.5f));
                android.graphics.Rect srcRect = new android.graphics.Rect(
                        left, top,
                        Math.min(bmp.getWidth(), left + Math.round(cropW)),
                        Math.min(bmp.getHeight(), top + Math.round(cropH)));
                android.graphics.Rect dstRect = new android.graphics.Rect(0, 0, targetW, targetH);
                android.graphics.Paint paint = new android.graphics.Paint(android.graphics.Paint.FILTER_BITMAP_FLAG);
                canvas.drawBitmap(bmp, srcRect, dstRect, paint);

                java.nio.ByteBuffer bb = java.nio.ByteBuffer.allocate(targetW * targetH * 4);
                scaled.copyPixelsToBuffer(bb);

                java.io.File outDir = new java.io.File(getFilesDir(), "photos");
                if (!outDir.exists()) outDir.mkdirs();
                String base = src.getName();
                int dot = base.lastIndexOf('.');
                if (dot > 0) base = base.substring(0, dot);
                base = base.replaceAll("[^a-zA-Z0-9._-]", "_");
                if (base.isEmpty()) base = "photo";

                java.io.File dst = new java.io.File(outDir, base + ".raw_rgba");
                // Éviction LRU si plafond de 32 photos atteint (Lot 8.6)
                if (!dst.exists()) {
                    java.io.File[] existing = outDir.listFiles((d, nm) -> nm.endsWith(".raw_rgba"));
                    if (existing != null && existing.length >= 32) {
                        java.util.Arrays.sort(existing, (a, b) -> Long.compare(a.lastModified(), b.lastModified()));
                        int toRemove = (existing.length - 32) + 1;
                        for (int i = 0; i < toRemove && i < existing.length; i++) {
                            String evicted = existing[i].getName();
                            if (existing[i].delete()) {
                                Log.i(TAG, "GAIA-PREP-PHOTO-LRU evicted " + evicted);
                            }
                        }
                    }
                }
                java.io.File tmp = new java.io.File(outDir, base + ".raw_rgba.tmp");
                try (java.io.FileOutputStream fos = new java.io.FileOutputStream(tmp)) {
                    fos.write(bb.array());
                }
                if (dst.exists()) dst.delete();
                tmp.renameTo(dst);
                dst.setLastModified(System.currentTimeMillis());
                Log.i(TAG, "GAIA-PREP-PHOTO -> " + dst.getAbsolutePath() + " (inSampleSize=" + sample + ")");
            } catch (Throwable e) {
                Log.w(TAG, "GAIA-PREP-PHOTO err: " + e.getMessage());
            } finally {
                if (scaled != null && !scaled.isRecycled()) scaled.recycle();
                if (oriented != null && !oriented.isRecycled()) oriented.recycle();
                if (bmp != null && !bmp.isRecycled()) bmp.recycle();
            }
        });
    }

    private void openNetworkSettings() {
        String[] actions = new String[] {
            android.provider.Settings.ACTION_WIFI_SETTINGS,
            android.provider.Settings.ACTION_WIRELESS_SETTINGS,
            android.provider.Settings.ACTION_SETTINGS
        };
        for (String action : actions) {
            try {
                android.content.Intent i = new android.content.Intent(action);
                i.addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(i);
                android.util.Log.i("GAIA", "GAIA-NET-SETTINGS -> " + action);
                return;
            } catch (Throwable ignored) {}
        }
    }
}
