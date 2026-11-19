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
    private String lastWatchNextUri = "";

    static {
        try { System.loadLibrary("doom1993"); } catch (Throwable ignored) {}
        System.loadLibrary("gaia");
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        startRustCommandWatcher();
        startTvStatusPoller();
    }

    @Override
    protected void onDestroy() {
        bridgeRunning = false;
        super.onDestroy();
    }

    @Override
    public void onBackPressed() {
        // Ne ferme jamais GAIA-TV OS ; laisse Rust gérer le retour vers le damier 20 cubes
        writeInternalFile("axis_cmd.txt", "99");
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (event != null && event.getAction() == KeyEvent.ACTION_DOWN) {
            int code = event.getKeyCode();
            // Bouton Central de la manette (Guide / Xbox Nexus / PS Mode / Home) -> Revenir sur GAIA OS
            if (code == KeyEvent.KEYCODE_BUTTON_MODE || code == KeyEvent.KEYCODE_HOME) {
                writeInternalFile("axis_cmd.txt", "99");
                return true;
            }
            // Touche Retour physique de la télécommande TV
            if (code == KeyEvent.KEYCODE_BACK) {
                writeInternalFile("axis_cmd.txt", "99");
                return true;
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
            float lt = event.getAxisValue(MotionEvent.AXIS_LTRIGGER);
            float rt = event.getAxisValue(MotionEvent.AXIS_RTRIGGER);
            long now = System.currentTimeMillis();

            if (now - lastStickNavMs > 115L) {
                int cmd = 0;
                if (lx < -0.45f) cmd = 1;
                else if (lx > 0.45f) cmd = 2;
                else if (ly < -0.45f) cmd = 3;
                else if (ly > 0.45f) cmd = 4;
                else if (lt > 0.65f) cmd = 7;
                else if (rt > 0.65f) cmd = 8;

                if (cmd != 0) {
                    lastStickNavMs = now;
                    writeInternalFile("axis_cmd.txt", String.valueOf(cmd));
                    return true;
                }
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
        Log.i(TAG, "GAIA-IPC-READY : Ecoute active sur " + cmdFile.getAbsolutePath());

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
                    Thread.sleep(35);
                } catch (Throwable t) {
                    Log.e(TAG, "GAIA-IPC-ERR : " + t.getMessage());
                }
            }
        }, "GaiaLaunchBridge");
        watcher.setDaemon(true);
        watcher.start();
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

    private void executeCubeCommand(String rawCmd) {
        try {
            if (rawCmd.startsWith("APP:")) {
                triggerHaptic(28);
                launchAndroidTvApp(rawCmd.substring(4));
            } else if (rawCmd.startsWith("HDMI:")) {
                triggerHaptic(28);
                launchTclTvInput(rawCmd.substring(5));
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

    private void launchAndroidTvApp(String candidatesCsv) {
        // Routage direct RetroArch PS1 pour GTA 1 et GTA 2
        if (candidatesCsv.contains("gta1") || candidatesCsv.contains("gta2")) {
            String romPath = candidatesCsv.contains("gta1") ? "/sdcard/ROMs/PS1/gta1.chd" : "/sdcard/ROMs/PS1/gta2.chd";
            String corePath = "/data/data/com.retroarch.ra32/cores/pcsx_rearmed_libretro_android.so";
            try {
                ActivityManager am = (ActivityManager) getSystemService(Context.ACTIVITY_SERVICE);
                if (am != null) {
                    am.killBackgroundProcesses("com.retroarch.ra32");
                }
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
        String uriStr = "HDMI1".equals(port)
            ? "content://android.media.tv/passthrough/com.tcl.tvinput%2F.hdmi.HdmiInputService%2FHW1413744128"
            : "HDMI2".equals(port)
            ? "content://android.media.tv/passthrough/com.tcl.tvinput%2F.hdmi.HdmiInputService%2FHW1413744384"
            : "content://android.media.tv/passthrough/com.tcl.tvinput%2F.hdmi.HdmiInputService%2FHW1413744640";
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(uriStr)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            Log.i(TAG, "GAIA-HDMI-OK -> " + port);
        } catch (Throwable e) {
            launchAndroidTvApp("com.tcl.tv,com.tcl.tvinput,tv");
        }
    }
}