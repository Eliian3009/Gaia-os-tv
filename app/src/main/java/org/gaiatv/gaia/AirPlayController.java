package org.gaiatv.gaia;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.net.Uri;
import android.net.nsd.NsdManager;
import android.net.nsd.NsdServiceInfo;
import android.os.Handler;
import android.util.Log;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.MediaController;
import android.widget.VideoView;

/**
 * Controleur AirPlay & RAOP cote Android (Lot 10.4) :
 * - Enregistrement / desenregistrement NSD mDNS (_airplay._tcp & _raop._tcp)
 * - Lecteur VideoView plein ecran avec navigation D-Pad (+/-10s, Play/Pause, Back)
 * - Affichage Photo plein ecran delegue au PhotoPipeline (anti-OOM + EXIF + recyclage)
 */
public final class AirPlayController {
    private static final String TAG = "GAIA";

    private final Activity activity;
    private final Handler mainHandler;
    private final PhotoPipeline photoPipeline;

    private NsdManager nsdManager = null;
    private NsdManager.RegistrationListener airplayListener = null;
    private NsdManager.RegistrationListener raopListener = null;
    private AlertDialog activeDialog = null;
    private VideoView videoView = null;
    private Bitmap activePhotoBitmap = null;

    public AirPlayController(Activity activity, Handler mainHandler, PhotoPipeline photoPipeline) {
        this.activity = activity;
        this.mainHandler = mainHandler;
        this.photoPipeline = photoPipeline;
    }

    public void registerNsd(int port) {
        try {
            unregisterNsd();

            NsdServiceInfo info = new NsdServiceInfo();
            info.setServiceName("GAIA-TV");
            info.setServiceType("_airplay._tcp.");
            info.setPort(port);
            info.setAttribute("deviceid", "58:B6:23:00:A1:10");
            info.setAttribute("features", "0x5A7FFFF7,0x1E");
            info.setAttribute("model", "AppleTV3,2");
            info.setAttribute("srcvers", "220.68");
            info.setAttribute("flags", "0x4");
            info.setAttribute("vv", "2");

            NsdServiceInfo raop = new NsdServiceInfo();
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

            nsdManager = (NsdManager) activity.getSystemService(Context.NSD_SERVICE);
            if (nsdManager != null) {
                airplayListener = new NsdManager.RegistrationListener() {
                    @Override public void onServiceRegistered(NsdServiceInfo s) {
                        Log.i(TAG, "GAIA-AIRPLAY -> mDNS enregistre: " + s.getServiceName());
                    }
                    @Override public void onRegistrationFailed(NsdServiceInfo s, int err) {
                        Log.w(TAG, "GAIA-AIRPLAY -> echec mDNS: " + err);
                    }
                    @Override public void onServiceUnregistered(NsdServiceInfo s) {}
                    @Override public void onUnregistrationFailed(NsdServiceInfo s, int err) {}
                };
                raopListener = new NsdManager.RegistrationListener() {
                    @Override public void onServiceRegistered(NsdServiceInfo s) {
                        Log.i(TAG, "GAIA-RAOP -> mDNS enregistre: " + s.getServiceName());
                    }
                    @Override public void onRegistrationFailed(NsdServiceInfo s, int err) {}
                    @Override public void onServiceUnregistered(NsdServiceInfo s) {}
                    @Override public void onUnregistrationFailed(NsdServiceInfo s, int err) {}
                };
                nsdManager.registerService(info, NsdManager.PROTOCOL_DNS_SD, airplayListener);
                nsdManager.registerService(raop, NsdManager.PROTOCOL_DNS_SD, raopListener);
            }
        } catch (Throwable e) {
            Log.w(TAG, "GAIA-AIRPLAY NSD indisponible: " + e.getMessage());
        }
    }

    public void unregisterNsd() {
        if (nsdManager != null) {
            if (airplayListener != null) {
                try { nsdManager.unregisterService(airplayListener); } catch (Throwable ignored) {}
                airplayListener = null;
            }
            if (raopListener != null) {
                try { nsdManager.unregisterService(raopListener); } catch (Throwable ignored) {}
                raopListener = null;
            }
        }
    }

    public void playVideo(final String url) {
        if (url == null || (!url.startsWith("http://") && !url.startsWith("https://"))) {
            return;
        }
        mainHandler.post(() -> {
            try {
                dismissActiveDialog();
                FrameLayout box = new FrameLayout(activity);
                box.setBackgroundColor(Color.BLACK);
                VideoView vv = new VideoView(activity);
                FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        Gravity.CENTER);
                box.addView(vv, lp);
                MediaController mc = new MediaController(activity);
                mc.setAnchorView(vv);
                vv.setMediaController(mc);
                vv.setVideoURI(Uri.parse(url));
                AlertDialog dlg = new AlertDialog.Builder(
                        activity, android.R.style.Theme_Black_NoTitleBar_Fullscreen)
                        .setView(box)
                        .create();
                dlg.setOnDismissListener(d -> {
                    try { vv.stopPlayback(); } catch (Throwable ignored) {}
                    videoView = null;
                });
                dlg.setOnKeyListener((dialog, keyCode, event) -> {
                    if (event.getAction() != KeyEvent.ACTION_DOWN) return false;
                    try {
                        if (keyCode == KeyEvent.KEYCODE_DPAD_CENTER
                                || keyCode == KeyEvent.KEYCODE_ENTER
                                || keyCode == KeyEvent.KEYCODE_NUMPAD_ENTER
                                || keyCode == KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE
                                || keyCode == KeyEvent.KEYCODE_SPACE) {
                            if (vv.isPlaying()) vv.pause(); else vv.start();
                            mc.show(3000);
                            return true;
                        } else if (keyCode == KeyEvent.KEYCODE_MEDIA_PLAY) {
                            if (!vv.isPlaying()) vv.start();
                            mc.show(3000);
                            return true;
                        } else if (keyCode == KeyEvent.KEYCODE_MEDIA_PAUSE) {
                            if (vv.isPlaying()) vv.pause();
                            mc.show(3000);
                            return true;
                        } else if (keyCode == KeyEvent.KEYCODE_DPAD_RIGHT
                                || keyCode == KeyEvent.KEYCODE_MEDIA_FAST_FORWARD) {
                            int dur = vv.getDuration();
                            int next = vv.getCurrentPosition() + 10000;
                            if (dur > 0 && next > dur) next = dur;
                            vv.seekTo(next);
                            mc.show(3000);
                            return true;
                        } else if (keyCode == KeyEvent.KEYCODE_DPAD_LEFT
                                || keyCode == KeyEvent.KEYCODE_MEDIA_REWIND) {
                            int prev = Math.max(0, vv.getCurrentPosition() - 10000);
                            vv.seekTo(prev);
                            mc.show(3000);
                            return true;
                        } else if (keyCode == KeyEvent.KEYCODE_BACK) {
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
                        activity.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url))
                                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                    } catch (Throwable ignored) {}
                    return true;
                });
                videoView = vv;
                activeDialog = dlg;
                dlg.show();
                Log.i(TAG, "GAIA-AIRPLAY-VIDEO -> " + url);
            } catch (Throwable e) {
                Log.w(TAG, "GAIA-AIRPLAY-VIDEO err: " + e.getMessage());
            }
        });
    }

    public void showPhoto(final String path) {
        photoPipeline.preparePhotoForScreensaver(path);
        new Thread(() -> {
            final Bitmap bmp = PhotoPipeline.decodeOrientedSubsampled(path, 1920, 1080);
            if (bmp == null) return;
            mainHandler.post(() -> {
                if (activity.isFinishing()) {
                    bmp.recycle();
                    return;
                }
                try {
                    dismissActiveDialog();
                    activePhotoBitmap = bmp;
                    ImageView iv = new ImageView(activity);
                    iv.setBackgroundColor(Color.BLACK);
                    iv.setScaleType(ImageView.ScaleType.FIT_CENTER);
                    iv.setImageBitmap(bmp);
                    AlertDialog dlg = new AlertDialog.Builder(
                            activity, android.R.style.Theme_Black_NoTitleBar_Fullscreen)
                            .setView(iv)
                            .create();
                    dlg.setOnDismissListener(d -> {
                        iv.setImageBitmap(null);
                        if (activePhotoBitmap != null && !activePhotoBitmap.isRecycled()) {
                            activePhotoBitmap.recycle();
                        }
                        activePhotoBitmap = null;
                    });
                    iv.setOnClickListener(v -> dlg.dismiss());
                    videoView = null;
                    activeDialog = dlg;
                    dlg.show();
                    Log.i(TAG, "GAIA-AIRPLAY-PHOTO -> " + path);
                } catch (Throwable e) {
                    Log.w(TAG, "GAIA-AIRPLAY-PHOTO err: " + e.getMessage());
                }
            });
        }, "gaia-airplay-photo").start();
    }

    public void setRate(final float rate) {
        mainHandler.post(() -> {
            if (videoView != null) {
                if (rate <= 0.01f) videoView.pause();
                else videoView.start();
            }
        });
    }

    public void seekSeconds(final float sec) {
        final int ms = Math.max(0, Math.round(sec * 1000.0f));
        mainHandler.post(() -> {
            if (videoView != null) videoView.seekTo(ms);
        });
    }

    public void stop() {
        mainHandler.post(this::dismissActiveDialog);
        Log.i(TAG, "GAIA-AIRPLAY-STOP");
    }

    public void shutdown() {
        unregisterNsd();
        dismissActiveDialog();
    }

    private void dismissActiveDialog() {
        if (activeDialog != null && activeDialog.isShowing()) {
            try { activeDialog.dismiss(); } catch (Throwable ignored) {}
        }
        activeDialog = null;
        videoView = null;
    }
}
