package org.gaiatv.gaia;

public class NativeBridge {
    static {
        System.loadLibrary("gaia");
    }

    public static native void nativeOnKeyDown(int keyCode);
    public static native void nativeTick();
    public static native String nativePollLaunchTarget();
    public static native void nativeSetAudioMuted(boolean muted);
    public static native int nativeEvaluateBoot(int prevCrashes, long lastBootEpochS);
    public static native boolean nativeTickStability();
    public static native boolean nativeOnKeyEvent(int keyCode, boolean isDown);
    public static native String nativeDispatchVoiceIntent(String spoken);
    public static native void nativeNotifyOesFrame(int width, int height, long posMs, long durMs, boolean playing);
}
