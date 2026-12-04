package org.gaiatv.gaia;

import android.app.Activity;
import android.app.Dialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.net.Uri;
import android.util.Log;
import android.view.KeyEvent;
import android.widget.ImageView;
import android.widget.Toast;

import java.io.File;
import java.util.ArrayList;
import java.util.Arrays;

/**
 * Helper Android pour les actions Compagnon PhoneBox :
 * - Hand-off URL (`CAST_URL:`)
 * - Saisie texte déportée (`KBD_TEXT:`)
 * - Diaporama Cadre Photo Zen (`PHOTO_FRAME:`) avec navigation D-Pad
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

    public static void showPhotoSlideshow(Activity act, String initialPath) {
        act.runOnUiThread(() -> {
            try {
                File dir = new File("/sdcard/Pictures/GAIA");
                ArrayList<String> list = new ArrayList<>();
                File[] files = dir.listFiles();
                if (files != null) {
                    Arrays.sort(files, (a, b) -> Long.compare(b.lastModified(), a.lastModified()));
                    for (File f : files) {
                        String n = f.getName().toLowerCase();
                        if (f.isFile() && (n.endsWith(".jpg") || n.endsWith(".jpeg") || n.endsWith(".png") || n.endsWith(".webp"))) {
                            list.add(f.getAbsolutePath());
                        }
                    }
                }
                if (list.isEmpty()) list.add(initialPath);
                final int[] idx = new int[] { Math.max(0, list.indexOf(initialPath)) };
                Dialog dlg = new Dialog(act, android.R.style.Theme_Black_NoTitleBar_Fullscreen);
                ImageView iv = new ImageView(act);
                iv.setBackgroundColor(0xFF000000);
                iv.setScaleType(ImageView.ScaleType.FIT_CENTER);
                Bitmap first = BitmapFactory.decodeFile(list.get(idx[0]));
                if (first != null) iv.setImageBitmap(first);
                iv.setOnClickListener(v -> dlg.dismiss());
                dlg.setOnKeyListener((d, keyCode, event) -> {
                    if (event.getAction() != KeyEvent.ACTION_DOWN) return false;
                    if (keyCode == KeyEvent.KEYCODE_DPAD_RIGHT && list.size() > 1) {
                        idx[0] = (idx[0] + 1) % list.size();
                        Bitmap b = BitmapFactory.decodeFile(list.get(idx[0]));
                        if (b != null) iv.setImageBitmap(b);
                        return true;
                    } else if (keyCode == KeyEvent.KEYCODE_DPAD_LEFT && list.size() > 1) {
                        idx[0] = (idx[0] - 1 + list.size()) % list.size();
                        Bitmap b = BitmapFactory.decodeFile(list.get(idx[0]));
                        if (b != null) iv.setImageBitmap(b);
                        return true;
                    } else if (keyCode == KeyEvent.KEYCODE_DPAD_CENTER || keyCode == KeyEvent.KEYCODE_ENTER || keyCode == KeyEvent.KEYCODE_BACK) {
                        dlg.dismiss();
                        return true;
                    }
                    return false;
                });
                dlg.setContentView(iv);
                dlg.show();
            } catch (Throwable e) {
                Log.w(TAG, "GAIA-PHOTO-ERR: " + e.getMessage());
            }
        });
    }
}
