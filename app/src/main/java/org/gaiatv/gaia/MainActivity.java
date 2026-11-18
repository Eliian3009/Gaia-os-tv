package org.gaiatv.gaia;

import android.app.ActivityManager;
import android.app.NativeActivity;
import android.app.Activity;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.net.Uri;
import android.os.Bundle;
import android.provider.Settings;
import android.util.Log;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import java.io.BufferedReader;
import java.io.File;
import java.io.FileReader;
import java.util.List;

public class MainActivity extends NativeActivity {
    private static final String TAG = "GAIA-JAVA";
    private static Activity currentActivity = null;
    public static Activity getCurrentActivity() { return currentActivity; }
    private float lt = 0f, rt = 0f;

    @Override protected void onCreate(Bundle s) {
        super.onCreate(s);
        currentActivity = this;
        Log.i(TAG, "onCreate (View)");
        startRustCommandWatcher();
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        // NE PAS appeler setContentView() ici : NativeActivity prend deja possession
        // de la SurfaceHolder via takeSurface(). Ecraser le layout detruirait la
        // surface EGL et WindowManager redonnerait le focus au launcher (ecran gris).
        // On attache les listeners sur la decor view existante a la place.
        View decor = getWindow().getDecorView();
        decor.setFocusable(true);
        decor.setFocusableInTouchMode(true);
        decor.setOnGenericMotionListener((v, e) -> handleMotion(e));
        decor.setOnKeyListener((v, c, e) -> handleKey(c, e.getAction() == KeyEvent.ACTION_DOWN));
        decor.requestFocus();
    }

    private boolean handleMotion(MotionEvent e) {
        int src = e.getSource();
        boolean joy = (src & InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK;
        boolean pad = (src & InputDevice.SOURCE_GAMEPAD) == InputDevice.SOURCE_GAMEPAD;
        if ((joy || pad) && e.getAction() == MotionEvent.ACTION_MOVE) {
            float lx = e.getAxisValue(MotionEvent.AXIS_X);
            float ly = e.getAxisValue(MotionEvent.AXIS_Y);
            float rx = e.getAxisValue(MotionEvent.AXIS_Z);
            float ry = e.getAxisValue(MotionEvent.AXIS_RZ);
            Log.d(TAG, "Motion lx=" + lx + " ly=" + ly);
            nativeMotionEvent(lx, ly, rx, ry, lt, rt);
            return true;
        }
        return false;
    }

    private boolean handleKey(int code, boolean pressed) {
        int idx = -1;
        switch (code) {
            case KeyEvent.KEYCODE_DPAD_UP: idx = 0; break;
            case KeyEvent.KEYCODE_DPAD_DOWN: idx = 1; break;
            case KeyEvent.KEYCODE_DPAD_LEFT: idx = 2; break;
            case KeyEvent.KEYCODE_DPAD_RIGHT: idx = 3; break;
            case KeyEvent.KEYCODE_DPAD_CENTER:
            case KeyEvent.KEYCODE_ENTER: idx = 4; break;
            case KeyEvent.KEYCODE_BACK: idx = 5; break;
        }
        if (idx >= 0) {
            Log.d(TAG, "Key idx=" + idx);
            nativeKeyState(idx, pressed);
            return true;
        }
        return false;
    }

    // ---- PONT IPC RUST -> JAVA (stockage INTERNE de l'app : pas de Permission denied) ----
    private volatile boolean bridgeRunning = true;

    private void startRustCommandWatcher() {
        final File cmdFile = new File(getFilesDir(), "launch_cmd.txt");
        if (cmdFile.exists()) cmdFile.delete();
        Thread watcher = new Thread(() -> {
            while (bridgeRunning) {
                try {
                    if (cmdFile.exists() && cmdFile.length() > 0) {
                        String line = null;
                        try (BufferedReader br = new BufferedReader(new FileReader(cmdFile))) {
                            line = br.readLine();
                        }
                        cmdFile.delete();
                        if (line != null && !line.trim().isEmpty()) {
                            final String cmd = line.trim();
                            runOnUiThread(() -> executeCubeCommand(cmd));
                        }
                    }
                    Thread.sleep(45);
                } catch (Throwable t) {
                    Log.e(TAG, "Erreur watcher IPC: " + t.getMessage());
                }
            }
        }, "GaiaLaunchBridge");
        watcher.setDaemon(true);
        watcher.start();
        Log.i(TAG, "GAIA-JAVA-BRIDGE actif : " + cmdFile.getAbsolutePath());
    }

    private void executeCubeCommand(String rawCmd) {
        Log.i(TAG, "GAIA-JAVA-BRIDGE -> " + rawCmd);
        try {
            if (rawCmd.startsWith("APP:")) launchAndroidTvApp(rawCmd.substring(4));
            else if (rawCmd.startsWith("HDMI:")) launchTclTvInput(rawCmd.substring(5));
            else if (rawCmd.startsWith("KILL:")) {
                String[] pkgs = rawCmd.substring(5).split(",");
                ActivityManager am = (ActivityManager) getSystemService(Context.ACTIVITY_SERVICE);
                for (String p : pkgs) {
                    if (am != null && !p.trim().isEmpty()) am.killBackgroundProcesses(p.trim());
                }
            } else if (rawCmd.startsWith("INFO:")) {
                Intent i = new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS);
                i.setData(Uri.parse("package:" + rawCmd.substring(5).split(",")[0].trim()));
                i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(i);
            } else if (rawCmd.equals("VAULT:OPEN")) {
                launchAndroidTvApp("com.ghisler.android.TotalCommander,com.lonelycatgames.Xplore,com.android.documentsui,com.tcl.multimedia");
            } else if (rawCmd.equals("GALLERY:OPEN")) {
                launchAndroidTvApp("com.tcl.multimedia,com.tcl.mediacenter,com.google.android.apps.photos");
            } else if (rawCmd.startsWith("SETTINGS:")) {
                String what = rawCmd.substring(9);
                Intent i = null;
                if (what.equals("TV")) i = new Intent(Settings.ACTION_SETTINGS);
                else if (what.equals("BLUETOOTH")) i = new Intent(Settings.ACTION_BLUETOOTH_SETTINGS);
                else if (what.equals("WIFI")) i = new Intent(Settings.ACTION_WIFI_SETTINGS);
                else if (what.equals("DISPLAY")) i = new Intent(Settings.ACTION_DISPLAY_SETTINGS);
                else if (what.equals("SOUND")) i = new Intent(Settings.ACTION_SOUND_SETTINGS);
                if (i != null) { i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK); startActivity(i); }
            }
        } catch (Throwable e) {
            Log.e(TAG, "GAIA-JAVA-BRIDGE echec: " + e.getMessage());
        }
    }

    private void launchAndroidTvApp(String csv) {
        PackageManager pm = getPackageManager();
        String[] candidates = csv.split(",");
        for (String raw : candidates) {
            String pkg = raw.trim();
            if (pkg.isEmpty()) continue;
            Intent l = pm.getLeanbackLaunchIntentForPackage(pkg);
            if (l != null) {
                l.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED);
                Log.i(TAG, "GAIA-JAVA-LAUNCH [Leanback OK] -> " + pkg);
                startActivity(l);
                return;
            }
            Intent s = pm.getLaunchIntentForPackage(pkg);
            if (s != null) {
                s.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED);
                Log.i(TAG, "GAIA-JAVA-LAUNCH [Standard OK] -> " + pkg);
                startActivity(s);
                return;
            }
        }
        Intent q = new Intent(Intent.ACTION_MAIN);
        q.addCategory(Intent.CATEGORY_LEANBACK_LAUNCHER);
        List<ResolveInfo> all = pm.queryIntentActivities(q, 0);
        for (ResolveInfo info : all) {
            String found = (info.activityInfo.packageName + " " + info.loadLabel(pm)).toLowerCase();
            for (String cand : candidates) {
                String token = cand.trim().toLowerCase();
                if (!token.isEmpty() && found.contains(token)) {
                    Intent launch = new Intent(Intent.ACTION_MAIN);
                    launch.addCategory(Intent.CATEGORY_LEANBACK_LAUNCHER);
                    launch.setComponent(new ComponentName(info.activityInfo.packageName, info.activityInfo.name));
                    launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                    Log.i(TAG, "GAIA-JAVA-LAUNCH [Auto-Decouvert] -> " + info.activityInfo.packageName);
                    startActivity(launch);
                    return;
                }
            }
        }
        Log.w(TAG, "GAIA-JAVA-LAUNCH : aucun package trouve pour " + csv);
    }

    private void launchTclTvInput(String port) {
        String uri;
        if (port.equals("HDMI1")) uri = "content://android.media.tv/passthrough/com.tcl.tvinput%2F.hdmi.HdmiInputService%2FHW1413744128";
        else if (port.equals("HDMI2")) uri = "content://android.media.tv/passthrough/com.tcl.tvinput%2F.hdmi.HdmiInputService%2FHW1413744384";
        else if (port.equals("HDMI3")) uri = "content://android.media.tv/passthrough/com.tcl.tvinput%2F.hdmi.HdmiInputService%2FHW1413744640";
        else uri = "content://android.media.tv/channel";
        try {
            Intent i = new Intent(Intent.ACTION_VIEW, Uri.parse(uri));
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(i);
            Log.i(TAG, "GAIA-JAVA-HDMI -> " + port);
        } catch (Throwable e) {
            launchAndroidTvApp("com.tcl.tv,com.tcl.tvinput");
        }
    }

    @Override protected void onDestroy() {
        bridgeRunning = false;
        super.onDestroy();
    }

    public static native void nativeMotionEvent(float lx, float ly, float rx, float ry, float lt, float rt);
    public static native void nativeKeyState(int idx, boolean pressed);
    public static native void launchApp(String pkg, String activity);
    public void pickWad() {
        android.content.Intent i = new android.content.Intent(
            android.content.Intent.ACTION_OPEN_DOCUMENT);
        i.addCategory(android.content.Intent.CATEGORY_OPENABLE);
        i.setType("*/*");
        startActivityForResult(i, 1001);
    }

    @Override protected void onActivityResult(int req, int res, android.content.Intent data) {
        super.onActivityResult(req, res, data);
        if (req == 1001 && res == RESULT_OK && data != null) {
            android.net.Uri uri = data.getData();
            android.util.Log.i(TAG, "WAD picked: " + uri.toString());
        }
    }
}