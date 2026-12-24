package org.gaiatv.gaia;

import android.graphics.SurfaceTexture;
import android.media.MediaPlayer;
import android.util.Log;
import android.view.Surface;

import java.util.concurrent.atomic.AtomicBoolean;

/**
 * Pont SurfaceTexture OES matériel Java -> GLES 3.0 zéro-copie (Lot 15.1).
 * Permet d'échantillonner un flux vidéo/IPTV/AirPlay directement dans le canvas OpenGL GAIA
 * via samplerExternalOES sans copie CPU de frames.
 */
public final class OesSurfaceBridge {
    private static final String TAG = "GAIA";

    private final SurfaceTexture surfaceTexture;
    private final Surface surface;
    private final AtomicBoolean frameAvailable = new AtomicBoolean(false);
    private MediaPlayer player = null;
    private volatile boolean prepared = false;
    private volatile boolean released = false;

    public OesSurfaceBridge(int oesTextureId) {
        this.surfaceTexture = new SurfaceTexture(oesTextureId);
        this.surfaceTexture.setOnFrameAvailableListener(st -> frameAvailable.set(true));
        this.surface = new Surface(this.surfaceTexture);
    }

    public Surface getSurface() {
        return surface;
    }

    public synchronized boolean prepareUrl(final String url) {
        if (released || url == null) {
            return false;
        }
        String lower = url.trim().toLowerCase();
        boolean allowed = lower.startsWith("http://")
                || lower.startsWith("https://")
                || lower.startsWith("rtsp://")
                || lower.startsWith("rtsps://");
        if (!allowed) {
            Log.w(TAG, "GAIA-OES : schéma refusé " + url);
            return false;
        }
        stopPlayer();
        try {
            MediaPlayer mp = new MediaPlayer();
            mp.setSurface(surface);
            mp.setDataSource(url.trim());
            mp.setOnPreparedListener(p -> {
                prepared = true;
                try {
                    p.start();
                    NativeBridge.nativeNotifyOesFrame(
                            p.getVideoWidth(),
                            p.getVideoHeight(),
                            Math.max(0, p.getCurrentPosition()),
                            Math.max(0, p.getDuration()),
                            true);
                } catch (Throwable e) {
                    Log.w(TAG, "GAIA-OES-START: " + e.getMessage());
                }
            });
            mp.setOnCompletionListener(p -> {
                try {
                    NativeBridge.nativeNotifyOesFrame(
                            p.getVideoWidth(),
                            p.getVideoHeight(),
                            Math.max(0, p.getDuration()),
                            Math.max(0, p.getDuration()),
                            false);
                } catch (Throwable ignored) {}
            });
            mp.setOnErrorListener((p, what, extra) -> {
                Log.w(TAG, "GAIA-OES-ERR: what=" + what + " extra=" + extra);
                prepared = false;
                try {
                    NativeBridge.nativeNotifyOesFrame(0, 0, 0, 0, false);
                } catch (Throwable ignored) {}
                return true;
            });
            mp.prepareAsync();
            this.player = mp;
            return true;
        } catch (Throwable e) {
            Log.w(TAG, "GAIA-OES-PREPARE: " + e.getMessage());
            stopPlayer();
            return false;
        }
    }

    /**
     * À appeler sur le thread OpenGL : met à jour la texture externe OES si une frame est prête.
     */
    public boolean updateTexImageIfAvailable(float[] outMatrix16) {
        if (released || !frameAvailable.getAndSet(false)) {
            return false;
        }
        try {
            surfaceTexture.updateTexImage();
            if (outMatrix16 != null && outMatrix16.length >= 16) {
                surfaceTexture.getTransformMatrix(outMatrix16);
            }
            MediaPlayer mp = this.player;
            if (mp != null && prepared) {
                NativeBridge.nativeNotifyOesFrame(
                        mp.getVideoWidth(),
                        mp.getVideoHeight(),
                        Math.max(0, mp.getCurrentPosition()),
                        Math.max(0, mp.getDuration()),
                        mp.isPlaying());
            }
            return true;
        } catch (Throwable e) {
            Log.w(TAG, "GAIA-OES-UPDATE: " + e.getMessage());
            return false;
        }
    }

    public synchronized void setPaused(boolean paused) {
        if (player == null || !prepared) return;
        try {
            if (paused) {
                player.pause();
            } else {
                player.start();
            }
            NativeBridge.nativeNotifyOesFrame(
                    player.getVideoWidth(),
                    player.getVideoHeight(),
                    Math.max(0, player.getCurrentPosition()),
                    Math.max(0, player.getDuration()),
                    !paused);
        } catch (Throwable ignored) {}
    }

    public synchronized void seekToMs(int ms) {
        if (player == null || !prepared) return;
        try {
            player.seekTo(Math.max(0, ms));
        } catch (Throwable ignored) {}
    }

    private void stopPlayer() {
        prepared = false;
        if (player != null) {
            try { player.stop(); } catch (Throwable ignored) {}
            try { player.release(); } catch (Throwable ignored) {}
            player = null;
        }
        try {
            NativeBridge.nativeNotifyOesFrame(0, 0, 0, 0, false);
        } catch (Throwable ignored) {}
    }

    public synchronized void release() {
        if (released) return;
        released = true;
        stopPlayer();
        try { surface.release(); } catch (Throwable ignored) {}
        try { surfaceTexture.release(); } catch (Throwable ignored) {}
    }
}
