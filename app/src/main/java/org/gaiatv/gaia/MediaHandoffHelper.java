package org.gaiatv.gaia;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.widget.Toast;

/**
 * Helper Android pour les actions Compagnon PhoneBox :
 * - Hand-off URL (`CAST_URL:`)
 * - Saisie texte deportee (`KBD_TEXT:`)
 * - Diaporama Cadre Photo Zen (`PHOTO_FRAME:`) unifie avec PhotoPipeline (Lot 10.11)
 */
public final class MediaHandoffHelper {
    private static final String TAG = "GAIA";

    private MediaHandoffHelper() {}

    public static void openCastUrl(Activity act, String url) {
        act.runOnUiThread(() -> {
            try {
                act.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            } catch (Throwable e) {
                Log.w(TAG, "GAIA-CAST-ERR: " + e.getMessage());
            }
        });
    }

    public static void copyAndToastText(Activity act, String txt) {
        act.runOnUiThread(() -> {
            try {
                ClipboardManager cm = (ClipboardManager) act.getSystemService(Context.CLIPBOARD_SERVICE);
                if (cm != null) {
                    cm.setPrimaryClip(ClipData.newPlainText("GAIA", txt));
                }
                Toast.makeText(act, "GAIA : " + txt, Toast.LENGTH_LONG).show();
            } catch (Throwable ignored) {}
        });
    }

    public static void showPhotoSlideshow(Activity act, PhotoPipeline pipeline, String initialPath) {
        if (pipeline != null) {
            pipeline.showUnifiedPhotoSlideshow(initialPath);
        } else {
            new PhotoPipeline(act, new Handler(Looper.getMainLooper())).showUnifiedPhotoSlideshow(initialPath);
        }
    }
}
