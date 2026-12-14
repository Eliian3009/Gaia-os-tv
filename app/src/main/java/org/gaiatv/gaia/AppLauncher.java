package org.gaiatv.gaia;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageInfo;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.content.pm.Signature;
import android.content.pm.SigningInfo;
import android.database.Cursor;
import android.media.tv.TvContract;
import android.media.tv.TvInputInfo;
import android.media.tv.TvInputManager;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.os.Process;
import android.provider.Settings;
import android.util.Log;
import android.widget.Toast;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.HttpURLConnection;
import java.net.InetAddress;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.List;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/**
 * Lanceur unifie Applications Android TV, RetroArch, Moonlight/WoL, HDMI & GAIA Open Store (Lot 10.4).
 */
public final class AppLauncher {
    private static final String TAG = "GAIA";
    private final Activity activity;

    public AppLauncher(Activity activity) {
        this.activity = activity;
    }

    public void launchMoonlightDirect(String appName, String appId, String uuid) {
        try {
            sendWakeOnLanPacket();
            Intent i = new Intent();
            i.setComponent(new ComponentName("com.limelight", "com.limelight.ShortcutTrampoline"));
            if (uuid != null && !uuid.isEmpty()) i.putExtra("UUID", uuid);
            i.putExtra("Name", appName);
            if (appId != null && !appId.isEmpty() && !appId.equals("0")) i.putExtra("AppId", appId);
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_NO_ANIMATION);
            activity.startActivity(i);
            activity.overridePendingTransition(0, 0);
            Log.i(TAG, "GAIA-MOONLIGHT-DIRECT -> " + appName);
        } catch (Throwable t) {
            Log.w(TAG, "GAIA-MOONLIGHT-FALLBACK: " + t.getMessage());
            launchAndroidTvApp("com.limelight");
        }
    }

    public void sendWakeOnLanPacket() {
        new Thread(() -> {
            try {
                byte[] mac = new byte[] { (byte)0x70, (byte)0x85, (byte)0xC2, (byte)0x58, (byte)0x1B, (byte)0x9E };
                File macFile = new File(activity.getFilesDir(), "wol_mac.txt");
                if (macFile.exists()) {
                    String rawMac = new String(Files.readAllBytes(macFile.toPath()), StandardCharsets.UTF_8).trim();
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
                DatagramSocket socket = new DatagramSocket();
                socket.setBroadcast(true);
                DatagramPacket packet = new DatagramPacket(bytes, bytes.length, InetAddress.getByName("255.255.255.255"), 9);
                socket.send(packet);
                socket.close();
                Log.i(TAG, "GAIA-WOL : Magic Packet WoL broadcast envoye (port 9)");
            } catch (Throwable t) {
                Log.w(TAG, "GAIA-WOL-ERR: " + t.getMessage());
            }
        }, "gaia-wol").start();
    }

    public void launchStockTvLauncher() {
        try {
            Intent intent = new Intent(Intent.ACTION_MAIN);
            intent.addCategory(Intent.CATEGORY_HOME);
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            List<ResolveInfo> list = activity.getPackageManager().queryIntentActivities(intent, PackageManager.MATCH_DEFAULT_ONLY);
            for (ResolveInfo info : list) {
                String pkg = info.activityInfo.packageName;
                if (!pkg.equals(activity.getPackageName())) {
                    Intent stockIntent = new Intent(Intent.ACTION_MAIN);
                    stockIntent.addCategory(Intent.CATEGORY_HOME);
                    stockIntent.setPackage(pkg);
                    stockIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                    activity.startActivity(stockIntent);
                    Log.i(TAG, "GAIA-FAILSAFE-FALLBACK-OK -> " + pkg);
                    return;
                }
            }
        } catch (Throwable t) {
            Log.e(TAG, "GAIA-FAILSAFE-ERR: " + t.getMessage());
        }
    }

    public void launchDirectRomPath(String romPath) {
        String lo = romPath.toLowerCase();
        String core = "pcsx_rearmed_libretro_android.so";
        if (lo.endsWith(".sfc") || lo.endsWith(".smc")) core = "snes9x2010_libretro_android.so";
        else if (lo.endsWith(".nes")) core = "nestopia_libretro_android.so";
        else if (lo.endsWith(".gba")) core = "mgba_libretro_android.so";
        else if (lo.endsWith(".gb") || lo.endsWith(".gbc")) core = "gambatte_libretro_android.so";
        else if (lo.endsWith(".md") || lo.endsWith(".gen")) core = "genesis_plus_gx_libretro_android.so";
        else if (lo.endsWith(".zip") || lo.endsWith(".7z")) core = "fbneo_libretro_android.so";

        String corePath = "/data/data/com.retroarch.ra32/cores/" + core;
        if (!new File(corePath).exists()) {
            File sd = new File("/sdcard/RetroArch/cores/" + core);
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
            activity.startActivity(intent);
            activity.overridePendingTransition(0, 0);
            Log.i(TAG, "GAIA-DIRECT-ROM -> " + romPath + " (" + corePath + ")");
        } catch (Throwable e) {
            Log.w(TAG, "GAIA-DIRECT-ROM-FAIL: " + e.getMessage());
            launchAndroidTvApp("com.retroarch.ra32,com.retroarch,org.libretro.retroarch");
        }
    }

    /** Lance Xbox Game Pass / Cloud Gaming : app native (Better xCloud / Game Pass) ou WebView plein écran embarquée. */
    public void launchCloudGaming(String provider) {
        String prov = (provider == null || provider.trim().isEmpty()) ? "xbox" : provider.trim().toLowerCase();
        PackageManager pm = activity.getPackageManager();
        if (prov.contains("xbox") || prov.contains("gamepass") || prov.contains("xcloud")) {
            String[] nativePkgs = new String[] {
                "com.redphx.betterxcloud",
                "com.gamepass",
                "com.gamepass.beta",
                "com.microsoft.xboxone.smartglass"
            };
            for (String pkg : nativePkgs) {
                Intent i = pm.getLeanbackLaunchIntentForPackage(pkg);
                if (i == null) i = pm.getLaunchIntentForPackage(pkg);
                if (i != null) {
                    i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED);
                    Log.i(TAG, "GAIA-CLOUD-NATIVE -> " + pkg);
                    activity.startActivity(i);
                    return;
                }
            }
        }
        try {
            Intent cloud = new Intent(activity, CloudGamingActivity.class);
            cloud.putExtra(CloudGamingActivity.EXTRA_PROVIDER, prov);
            cloud.putExtra(CloudGamingActivity.EXTRA_URL, CloudGamingActivity.resolveProviderUrl(prov));
            cloud.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            Log.i(TAG, "GAIA-CLOUD-WEBVIEW -> " + prov);
            activity.startActivity(cloud);
        } catch (Throwable e) {
            Log.w(TAG, "GAIA-CLOUD-FALLBACK: " + e.getMessage());
            openCastWithYoutubePreference(CloudGamingActivity.resolveProviderUrl(prov));
        }
    }

    public void launchRetroGame(String id, String system, String core, String romTag) {
        if ("cloud".equalsIgnoreCase(core) || "CLOUD".equalsIgnoreCase(system) || "gamepass".equalsIgnoreCase(id)) {
            launchCloudGaming(romTag);
            return;
        }
        Log.i(TAG, "GAIA-LAUNCH-RETRO-GAME -> id=" + id + ", sys=" + system + ", core=" + core + ", tag=" + romTag);
        String[] sysDirs = {
            "/sdcard/ROMs/" + system,
            "/storage/emulated/0/ROMs/" + system,
            "/sdcard/RetroArch/roms/" + system,
            "/sdcard/ROMs",
            "/storage/emulated/0/ROMs"
        };
        String[] exts = {".chd", ".cue", ".bin", ".iso", ".pbp", ".sfc", ".smc", ".md", ".gen", ".zip", ".7z", ".wad"};

        File romFile = null;
        for (String dirPath : sysDirs) {
            File d = new File(dirPath);
            if (d.exists() && d.isDirectory()) {
                File[] files = d.listFiles();
                if (files != null) {
                    for (File f : files) {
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
        if (!new File(corePath).exists()) {
            File sdCore = new File("/sdcard/RetroArch/cores/" + coreName);
            if (sdCore.exists()) corePath = sdCore.getAbsolutePath();
            else {
                File sdDl = new File("/sdcard/RetroArch/downloads/" + coreName);
                if (sdDl.exists()) corePath = sdDl.getAbsolutePath();
            }
        }

        if (romFile != null) {
            try {
                try { Runtime.getRuntime().exec(new String[]{"am", "force-stop", "com.retroarch.ra32"}).waitFor(); } catch (Throwable ignored) {}
                Intent intent = new Intent(Intent.ACTION_MAIN);
                intent.setComponent(new ComponentName("com.retroarch.ra32", "com.retroarch.browser.retroactivity.RetroActivityFuture"));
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
                activity.startActivity(intent);
                activity.overridePendingTransition(0, 0);
            } catch (Throwable e) {
                Log.e(TAG, "GAIA-RETROARCH-FAIL", e);
            }
        } else {
            Log.w(TAG, "GAIA-ROM-NOT-FOUND -> " + romTag + " dans /sdcard/ROMs/" + system);
            activity.runOnUiThread(() -> {
                try {
                    Toast.makeText(activity, "Jeu " + id.toUpperCase() + " : Placez la ROM dans /sdcard/ROMs/" + system + "/", Toast.LENGTH_LONG).show();
                } catch (Throwable ignored) {}
            });
            launchAndroidTvApp("com.retroarch.ra32,com.retroarch,org.libretro.retroarch");
        }
    }

    public void launchAndroidTvApp(String candidatesCsv) {
        if (candidatesCsv.contains("retroarch") || candidatesCsv.contains("gta1") || candidatesCsv.contains("gta2")) {
            String[] parts = candidatesCsv.split(",");
            String gameTag = parts.length > 0 ? parts[parts.length - 1].trim().toLowerCase() : "";

            if (!gameTag.isEmpty() && !gameTag.contains(".")) {
                File romFile = null;
                String coreName = "pcsx_rearmed_libretro_android.so";
                String[] sysDirs = {"/sdcard/ROMs/PS1", "/sdcard/ROMs/SNES", "/sdcard/ROMs/Genesis", "/sdcard/ROMs/Arcade"};
                String[] exts = {".cue", ".chd", ".bin", ".iso", ".pbp", ".sfc", ".smc", ".md", ".gen", ".zip"};

                for (String sys : sysDirs) {
                    for (String ext : exts) {
                        File testF = new File(sys + "/" + gameTag + ext);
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
                        File dir = new File(sys);
                        if (dir.exists() && dir.isDirectory()) {
                            File[] list = dir.listFiles();
                            if (list != null) {
                                for (File f : list) {
                                    if (f.getName().toLowerCase().startsWith(gameTag)) {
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
                    if (!new File(corePath).exists()) {
                        File sdCore = new File("/sdcard/RetroArch/cores/" + coreName);
                        if (sdCore.exists()) corePath = sdCore.getAbsolutePath();
                        else {
                            File sdDlCore = new File("/sdcard/RetroArch/downloads/" + coreName);
                            if (sdDlCore.exists()) corePath = sdDlCore.getAbsolutePath();
                        }
                    }
                    try {
                        try { Runtime.getRuntime().exec(new String[]{"am", "force-stop", "com.retroarch.ra32"}).waitFor(); } catch (Throwable ignored) {}
                        Intent raIntent = new Intent();
                        raIntent.setComponent(new ComponentName("com.retroarch.ra32", "com.retroarch.browser.mainmenu.MainMenuActivity"));
                        raIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
                        raIntent.putExtra("ROM", romPath);
                        raIntent.putExtra("LIBRETRO", corePath);
                        Log.i(TAG, "GAIA-LAUNCH-RETROARCH -> ROM: " + romPath + ", CORE: " + corePath);
                        activity.startActivity(raIntent);
                        return;
                    } catch (Throwable e) {
                        Log.e(TAG, "GAIA-LAUNCH-RETROARCH-FAIL", e);
                    }
                }
            }
        }

        PackageManager pm = activity.getPackageManager();
        String[] candidates = candidatesCsv.split(",");

        for (String rawPkg : candidates) {
            String pkg = rawPkg.trim();
            if (pkg.isEmpty()) continue;
            Intent intent = pm.getLeanbackLaunchIntentForPackage(pkg);
            if (intent == null) intent = pm.getLaunchIntentForPackage(pkg);
            if (intent != null) {
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED);
                Log.i(TAG, "GAIA-LAUNCH-OK [Exact] -> " + pkg);
                activity.startActivity(intent);
                return;
            }
        }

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
                    activity.startActivity(launch);
                    return;
                }
            }
        }

        Log.w(TAG, "GAIA-LAUNCH-MISS -> Play Store pour " + candidates[0].trim());
        try {
            activity.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=" + candidates[0].trim()))
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        } catch (Throwable ignored) {}
    }

    public void switchTvSource(String sourceId) {
        try {
            TvInputManager tvMgr = (TvInputManager) activity.getSystemService(Context.TV_INPUT_SERVICE);
            if (tvMgr != null) {
                for (TvInputInfo info : tvMgr.getTvInputList()) {
                    if (info.getType() == TvInputInfo.TYPE_HDMI
                            && (info.getId().toUpperCase().contains(sourceId.toUpperCase())
                                || info.getId().endsWith("/" + sourceId))) {
                        Intent hdmiIntent = new Intent(
                                Intent.ACTION_VIEW,
                                TvContract.buildChannelUriForPassthroughInput(info.getId()));
                        hdmiIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                        activity.startActivity(hdmiIntent);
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

    public void launchTclTvInput(String port) {
        HdmiController.switchInput(activity, port, () -> launchAndroidTvApp("com.tcl.tv,com.tcl.tvinput,tv"));
    }

    public void openCastWithYoutubePreference(String url) {
        if (url == null || (!url.startsWith("http://") && !url.startsWith("https://"))) return;
        Intent viewIntent = new Intent(Intent.ACTION_VIEW, Uri.parse(url))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        if (url.contains("youtube.com") || url.contains("youtu.be")) {
            String[] ytPkgs = new String[] {
                "org.smarttube.stable",
                "com.teamsmart.videomanager.tv",
                "com.google.android.youtube.tv"
            };
            for (String pkg : ytPkgs) {
                if (activity.getPackageManager().getLaunchIntentForPackage(pkg) != null) {
                    viewIntent.setPackage(pkg);
                    break;
                }
            }
        }
        activity.startActivity(viewIntent);
        Log.i(TAG, "GAIA-CAST-OK -> " + url);
    }

    public void downloadWadAsync(final String wadUrl, final String fname) {
        new Thread(() -> {
            try {
                File wadsDir = new File(activity.getFilesDir(), "wads");
                if (!wadsDir.exists()) wadsDir.mkdirs();
                File outWad = new File(wadsDir, fname);
                HttpURLConnection c = (HttpURLConnection) new URL(wadUrl).openConnection();
                c.setInstanceFollowRedirects(true);
                c.setConnectTimeout(10000);
                c.setReadTimeout(20000);
                if (c.getResponseCode() == 200) {
                    try (InputStream is = c.getInputStream();
                         FileOutputStream fos = new FileOutputStream(outWad)) {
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

    public void handleStoreDownload(String spec) {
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
                HttpURLConnection conn = null;
                for (int hop = 0; hop < 6; hop++) {
                    conn = (HttpURLConnection) new URL(curUrl).openConnection();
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
                File outDir = isWad
                        ? new File(activity.getFilesDir(), "wads")
                        : activity.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS);
                if (outDir == null) outDir = new File(activity.getFilesDir(), "apks");
                if (!outDir.exists()) outDir.mkdirs();
                File outFile = new File(outDir, fileName);
                try (InputStream in = conn.getInputStream();
                     FileOutputStream fos = new FileOutputStream(outFile)) {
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
                    try (ZipInputStream zis = new ZipInputStream(new FileInputStream(outFile))) {
                        ZipEntry ze;
                        while ((ze = zis.getNextEntry()) != null) {
                            String zn = new File(ze.getName()).getName();
                            if (zn.toLowerCase().endsWith(".wad")) {
                                File wf = new File(outDir, zn.toUpperCase());
                                try (FileOutputStream wos = new FileOutputStream(wf)) {
                                    byte[] b = new byte[8192];
                                    int n;
                                    while ((n = zis.read(b)) > 0) wos.write(b, 0, n);
                                }
                            }
                        }
                    }
                    outFile.delete();
                    writeStoreStatus(id, "done", 100, "WAD installe dans GAIA");
                } else if (!isWad && fileName.toLowerCase().endsWith(".apk")) {
                    writeStoreStatus(id, "done", 100, "Installation de " + fileName + "...");
                    installApkViaPackageInstaller(id, outFile);
                } else {
                    writeStoreStatus(id, "done", 100, "Telecharge");
                }
                Log.i(TAG, "GAIA-STORE-DL-OK -> " + id);
            } catch (Throwable e) {
                Log.w(TAG, "GAIA-STORE-DL-ERR: " + e.getMessage());
                writeStoreStatus(id, "error", 0, e.getMessage() != null ? e.getMessage() : "Erreur reseau");
            }
        }, "gaia-store-dl").start();
    }

    private void writeStoreStatus(String id, String state, int pct, String msg) {
        try {
            File st = new File(activity.getFilesDir(), "store_status.json");
            String json = "{\"id\":\"" + id + "\",\"state\":\"" + state + "\",\"pct\":" + pct + ",\"msg\":\"" + msg.replace("\"", "'") + "\"}";
            Files.write(st.toPath(), json.getBytes(StandardCharsets.UTF_8));
        } catch (Throwable ignored) {}
    }

    /** Vérifie qu'un APK OTA de `org.gaiatv.gaia` porte exactement le même certificat signataire SHA-256 (Lot 14.3). */
    private boolean verifyOtaApkSignatureIfSelfPackage(File apkFile) {
        try {
            PackageManager pm = activity.getPackageManager();
            int flags = (Build.VERSION.SDK_INT >= 28)
                    ? PackageManager.GET_SIGNING_CERTIFICATES
                    : PackageManager.GET_SIGNATURES;
            PackageInfo archiveInfo = pm.getPackageArchiveInfo(apkFile.getAbsolutePath(), flags);
            if (archiveInfo == null) {
                Log.e(TAG, "GAIA-OTA-REJECT: archive APK invalide " + apkFile.getName());
                return false;
            }
            if (!activity.getPackageName().equals(archiveInfo.packageName)) {
                return true; // App tierce du GAIA Open Store (SmartTube, Kodi, VLC...)
            }
            PackageInfo selfInfo = pm.getPackageInfo(activity.getPackageName(), flags);
            String selfCert = firstCertSha256(selfInfo);
            String apkCert = firstCertSha256(archiveInfo);
            if (selfCert == null || !selfCert.equalsIgnoreCase(apkCert)) {
                Log.e(TAG, "GAIA-OTA-REJECT: certificat signataire different pour " + apkFile.getName());
                return false;
            }
            Log.i(TAG, "GAIA-OTA-SIGN-OK: certificat release verifie (" + apkCert.substring(0, 16) + "...)");
            return true;
        } catch (Throwable e) {
            Log.e(TAG, "GAIA-OTA-REJECT: erreur verification signature " + e.getMessage());
            return false;
        }
    }

    private static String firstCertSha256(PackageInfo info) throws Exception {
        Signature[] sigs = null;
        if (Build.VERSION.SDK_INT >= 28 && info.signingInfo != null) {
            sigs = info.signingInfo.hasMultipleSigners()
                    ? info.signingInfo.getApkContentsSigners()
                    : info.signingInfo.getSigningCertificateHistory();
        } else {
            sigs = info.signatures;
        }
        if (sigs == null || sigs.length == 0) return null;
        byte[] digest = MessageDigest.getInstance("SHA-256").digest(sigs[0].toByteArray());
        StringBuilder sb = new StringBuilder(64);
        for (byte b : digest) sb.append(String.format("%02x", b & 0xFF));
        return sb.toString();
    }

    private void installApkViaPackageInstaller(String id, File apkFile) {
        try {
            if (!verifyOtaApkSignatureIfSelfPackage(apkFile)) {
                writeStoreStatus(id, "error", 0, "Signature OTA invalide");
                return;
            }
            PackageInstaller pi = activity.getPackageManager().getPackageInstaller();
            PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            int sessionId = pi.createSession(params);
            try (PackageInstaller.Session session = pi.openSession(sessionId);
                 InputStream in = new FileInputStream(apkFile);
                 OutputStream out = session.openWrite("base.apk", 0, apkFile.length())) {
                byte[] buf = new byte[16384];
                int r;
                while ((r = in.read(buf)) > 0) out.write(buf, 0, r);
                session.fsync(out);
                String action = "org.gaiatv.gaia.ACTION_PKG_INSTALL_" + sessionId;
                BroadcastReceiver br = new BroadcastReceiver() {
                    @Override
                    public void onReceive(Context ctx, Intent intent) {
                        try { activity.unregisterReceiver(this); } catch (Throwable ignored) {}
                        int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, -1);
                        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                            Intent confirm = intent.getParcelableExtra(Intent.EXTRA_INTENT);
                            if (confirm != null) {
                                confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                                activity.startActivity(confirm);
                            }
                        } else if (status == PackageInstaller.STATUS_SUCCESS) {
                            writeStoreStatus(id, "done", 100, "Installe !");
                            exportAllInstalledTvApps();
                        } else {
                            String msg = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE);
                            writeStoreStatus(id, "error", 0, msg != null ? msg : "Echec install");
                        }
                    }
                };
                IntentFilter filter = new IntentFilter(action);
                if (Build.VERSION.SDK_INT >= 33) {
                    activity.registerReceiver(br, filter, Context.RECEIVER_NOT_EXPORTED);
                } else {
                    activity.registerReceiver(br, filter);
                }
                Intent cb = new Intent(action).setPackage(activity.getPackageName());
                int flags = PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_MUTABLE;
                PendingIntent sender = PendingIntent.getBroadcast(activity, sessionId, cb, flags);
                session.commit(sender.getIntentSender());
            }
        } catch (Throwable ex) {
            Log.w(TAG, "GAIA-STORE-INSTALL-ERR: " + ex.getMessage());
            writeStoreStatus(id, "error", 0, "Install err: " + ex.getMessage());
        }
    }

    public void exportAllInstalledTvApps() {
        new Thread(() -> {
            try {
                try { MainActivity.nativeClearInstalledApps(); } catch (Throwable ignored) {}
                PackageManager pm = activity.getPackageManager();
                Intent intent = new Intent(Intent.ACTION_MAIN, null);
                intent.addCategory(Intent.CATEGORY_LEANBACK_LAUNCHER);
                List<ResolveInfo> apps = pm.queryIntentActivities(intent, 0);
                StringBuilder listSb = new StringBuilder();
                int limit = Math.min(apps.size(), 64);
                for (int i = 0; i < limit; i++) {
                    ResolveInfo ri = apps.get(i);
                    String pkg = ri.activityInfo.packageName;
                    String lbl = ri.loadLabel(pm).toString().replace("|", " ");
                    listSb.append(pkg).append('|').append(lbl).append('\n');
                    try { MainActivity.nativeRegisterInstalledApp(lbl, pkg); } catch (Throwable ignored) {}
                }
                Files.write(
                        new File(activity.getFilesDir(), "installed_apps.txt").toPath(),
                        listSb.toString().getBytes(StandardCharsets.UTF_8));
                Log.i("GAIA-APPS", "Tiroir dynamique exporte : " + limit + " apps");
            } catch (Exception e) {
                Log.w("GAIA-APPS", "Export apps: " + e.getMessage());
            }
        }, "gaia-all-apps").start();
    }

    public void syncWatchNextPrograms() {
        new Thread(() -> {
            try {
                try { MainActivity.nativeClearWatchNext(); } catch (Throwable ignored) {}
                Uri uri = Uri.parse("content://android.media.tv/watch_next_program");
                Cursor c = activity.getContentResolver().query(
                        uri, new String[]{"title", "intent_uri"}, null, null, null);
                if (c != null) {
                    StringBuilder sb = new StringBuilder();
                    try {
                        while (c.moveToNext()) {
                            String title = c.getString(0);
                            String intentUri = c.getString(1);
                            if (title != null && intentUri != null) {
                                sb.append(title.replace("|", " ")).append('|').append(intentUri).append('\n');
                                try { MainActivity.nativeRegisterWatchNext(title, intentUri); } catch (Throwable ignored) {}
                            }
                        }
                    } finally {
                        c.close();
                    }
                    Files.write(
                            new File(activity.getFilesDir(), "watch_next.txt").toPath(),
                            sb.toString().getBytes(StandardCharsets.UTF_8));
                }
            } catch (Exception ignored) {}
        }, "gaia-watch-next").start();
    }

    public void openNetworkSettings() {
        String[] actions = new String[] {
            Settings.ACTION_WIFI_SETTINGS,
            Settings.ACTION_WIRELESS_SETTINGS,
            Settings.ACTION_SETTINGS
        };
        for (String action : actions) {
            try {
                Intent i = new Intent(action).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                activity.startActivity(i);
                Log.i(TAG, "GAIA-NET-SETTINGS -> " + action);
                return;
            } catch (Throwable ignored) {}
        }
    }

    public void restartProcess() {
        Log.i(TAG, "GAIA-HOT-RESTART : Lancement du trampoline RestartActivity (:restart)...");
        try {
            Intent intent = new Intent(activity, RestartActivity.class);
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            activity.startActivity(intent);
            activity.finish();
        } catch (Throwable t) {
            Log.e(TAG, "GAIA-HOT-RESTART-ERR : " + t.getMessage());
        } finally {
            new Thread(() -> {
                try { Thread.sleep(60); } catch (InterruptedException ignored) {}
                Process.killProcess(Process.myPid());
                System.exit(0);
            }).start();
        }
    }
}
