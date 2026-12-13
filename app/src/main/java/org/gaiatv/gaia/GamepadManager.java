package org.gaiatv.gaia;

import android.content.Context;
import android.os.Build;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.os.VibratorManager;
import android.util.Log;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;

import java.util.function.Consumer;

/**
 * Gestionnaire Manettes, Telecommande D-Pad & Retour Haptique (Lot 10.4) :
 * - Detection automatique DualSense / Xbox / 8BitDo / Switch Pro
 * - Combinaison materielle de secours 5s (BACK + VOL_DOWN via NativeBridge)
 * - Traduction sticks/gachettes analogiques avec anti-rebond 130 ms
 * - Raccourcis telecommande TCL / Google TV (Netflix, YouTube, Prime Video)
 */
public final class GamepadManager {
    private static final String TAG = "GAIA";

    private final Context context;
    private final Runnable onEmergencyLauncherFallback;
    private final Consumer<String> onDedicatedAppShortcut;

    private String lastControllerProfile = "";
    private long lastStickNavMs = 0L;
    private boolean stickWasActive = false;

    public GamepadManager(
            Context context,
            Runnable onEmergencyLauncherFallback,
            Consumer<String> onDedicatedAppShortcut) {
        this.context = context;
        this.onEmergencyLauncherFallback = onEmergencyLauncherFallback;
        this.onDedicatedAppShortcut = onDedicatedAppShortcut;
    }

    public static String detectControllerProfile(InputDevice dev) {
        if (dev == null) return "Gamepad";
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

    /**
     * Retourne true si l'evenement touche a ete consomme avant super.dispatchKeyEvent.
     */
    public boolean handleKeyEvent(KeyEvent event) {
        if (event == null) return false;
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

        if (NativeBridge.nativeOnKeyEvent(code, isDown)) {
            Log.w(TAG, "GAIA-EMERGENCY-RESET : Combinaison BACK + VOL_DOWN detectee (5s) -> Repli Stock Launcher");
            onEmergencyLauncherFallback.run();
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

        if (isDown) {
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
                        if (code == KeyEvent.KEYCODE_BUTTON_4 || code == 289 || code == 297
                                || (code == 0 && (scan == 0x000c0078 || scan == 259 || scan == 291))) {
                            triggerControllerHaptic(event.getDevice(), 25, 120);
                            onDedicatedAppShortcut.accept("com.netflix.ninja,netflix");
                            return true;
                        }
                        if (code == KeyEvent.KEYCODE_BUTTON_3 || code == 290 || code == 298
                                || (code == 0 && (scan == 0x000c0077 || scan == 258 || scan == 290))) {
                            triggerControllerHaptic(event.getDevice(), 25, 120);
                            onDedicatedAppShortcut.accept("com.google.android.youtube.tv,org.smarttube.stable,com.teamsmart.videomanager.tv,youtube");
                            return true;
                        }
                        if (code == KeyEvent.KEYCODE_BUTTON_5 || code == 291 || code == 292 || code == 299 || code == 4099
                                || (code == 0 && (scan == 260 || scan == 292 || scan == 240))) {
                            triggerControllerHaptic(event.getDevice(), 25, 120);
                            onDedicatedAppShortcut.accept("com.amazon.amazonvideo.livingroom,com.amazon.avod,prime");
                            return true;
                        }
                    }
                    break;
            }
        }
        return false;
    }

    /**
     * Retourne true si l'evenement joystick a ete consomme avant super.onGenericMotionEvent.
     */
    public boolean handleMotionEvent(MotionEvent event) {
        if (event == null) return false;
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
            MainActivity.nativeOnGamepadAxes(lx, ly, rx, ry, lt, rt);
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
        return false;
    }

    public void triggerControllerHaptic(InputDevice dev, int ms, int amplitude) {
        try {
            if (dev != null) {
                if (Build.VERSION.SDK_INT >= 31) {
                    VibratorManager vm = dev.getVibratorManager();
                    if (vm != null) {
                        Vibrator vib = vm.getDefaultVibrator();
                        if (vib != null && vib.hasVibrator()) {
                            vib.vibrate(VibrationEffect.createOneShot(ms, amplitude));
                            return;
                        }
                    }
                }
                @SuppressWarnings("deprecation")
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

    @SuppressWarnings("deprecation")
    public void triggerHaptic(int ms) {
        try {
            Vibrator v = (Vibrator) context.getSystemService(Context.VIBRATOR_SERVICE);
            if (v != null && v.hasVibrator()) {
                if (Build.VERSION.SDK_INT >= 26) {
                    v.vibrate(VibrationEffect.createOneShot(ms, VibrationEffect.DEFAULT_AMPLITUDE));
                } else {
                    v.vibrate(ms);
                }
            }
        } catch (Throwable ignored) {}
    }
}
