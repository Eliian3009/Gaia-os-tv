package org.gaiatv.gaia;

import android.app.Activity;
import android.app.Dialog;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.Rect;
import android.media.ExifInterface;
import android.os.Handler;
import android.util.Log;
import android.view.KeyEvent;
import android.widget.ImageView;

import java.io.File;
import java.io.FileOutputStream;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Pipeline Photo unifie (Lots 8.5, 8.6, 10.4 & 10.11) :
 * - Decodage 2 passes anti-OOM (inJustDecodeBounds + inSampleSize) hors thread UI
 * - Rotation & miroirs EXIF 8 orientations
 * - Export 1280x720 .raw_rgba avec eviction LRU a 32 fichiers pour la veille OpenGL
 * - Visionneuse plein ecran unifiee (AirPlay Photo & Cadre Photo Zen PHOTO_FRAME:) avec recyclage Bitmap
 */
public final class PhotoPipeline {
    private static final String TAG = "GAIA";
    private static final int TARGET_W = 1280;
    private static final int TARGET_H = 720;
    private static final int MAX_LRU_PHOTOS = 32;

    private final Activity activity;
    private final Handler mainHandler;
    private final ExecutorService ioExecutor = Executors.newSingleThreadExecutor();

    public PhotoPipeline(Activity activity, Handler mainHandler) {
        this.activity = activity;
        this.mainHandler = mainHandler;
    }

    public void shutdown() {
        ioExecutor.shutdownNow();
    }

    /**
     * Decode un fichier image avec sous-echantillonnage puissance de 2 et correction EXIF.
     */
    public static Bitmap decodeOrientedSubsampled(String srcPath, int reqW, int reqH) {
        if (srcPath == null || srcPath.isEmpty()) return null;
        File src = new File(srcPath);
        if (!src.isFile()) return null;

        BitmapFactory.Options bounds = new BitmapFactory.Options();
        bounds.inJustDecodeBounds = true;
        BitmapFactory.decodeFile(srcPath, bounds);
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null;

        int sample = 1;
        int halfW = bounds.outWidth / 2;
        int halfH = bounds.outHeight / 2;
        while ((halfW / sample) >= reqW && (halfH / sample) >= reqH) {
            sample *= 2;
        }

        BitmapFactory.Options decodeOpts = new BitmapFactory.Options();
        decodeOpts.inSampleSize = sample;
        decodeOpts.inPreferredConfig = Bitmap.Config.ARGB_8888;
        Bitmap bmp = BitmapFactory.decodeFile(srcPath, decodeOpts);
        if (bmp == null || bmp.getWidth() <= 0 || bmp.getHeight() <= 0) return null;

        try {
            ExifInterface exif = new ExifInterface(srcPath);
            int ori = exif.getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL);
            Matrix m = new Matrix();
            boolean needsTransform = true;
            switch (ori) {
                case ExifInterface.ORIENTATION_ROTATE_90:
                    m.postRotate(90f);
                    break;
                case ExifInterface.ORIENTATION_ROTATE_180:
                    m.postRotate(180f);
                    break;
                case ExifInterface.ORIENTATION_ROTATE_270:
                    m.postRotate(270f);
                    break;
                case ExifInterface.ORIENTATION_FLIP_HORIZONTAL:
                    m.postScale(-1f, 1f);
                    break;
                case ExifInterface.ORIENTATION_FLIP_VERTICAL:
                    m.postScale(1f, -1f);
                    break;
                case ExifInterface.ORIENTATION_TRANSPOSE:
                    m.postRotate(90f);
                    m.postScale(-1f, 1f);
                    break;
                case ExifInterface.ORIENTATION_TRANSVERSE:
                    m.postRotate(270f);
                    m.postScale(-1f, 1f);
                    break;
                default:
                    needsTransform = false;
                    break;
            }
            if (needsTransform) {
                Bitmap oriented = Bitmap.createBitmap(bmp, 0, 0, bmp.getWidth(), bmp.getHeight(), m, true);
                if (oriented != null && oriented != bmp) {
                    bmp.recycle();
                    bmp = oriented;
                }
            }
        } catch (Throwable ignored) {}

        return bmp;
    }

    /**
     * Prepare une photo en arriere-plan pour le diaporama OpenGL (.raw_rgba 1280x720 + LRU 32).
     */
    public void preparePhotoForScreensaver(final String srcPath) {
        if (srcPath == null || srcPath.isEmpty()) return;
        ioExecutor.execute(() -> {
            Bitmap bmp = null;
            Bitmap scaled = null;
            try {
                File src = new File(srcPath);
                if (!src.isFile()) return;

                BitmapFactory.Options bounds = new BitmapFactory.Options();
                bounds.inJustDecodeBounds = true;
                BitmapFactory.decodeFile(srcPath, bounds);
                int sample = 1;
                int halfW = bounds.outWidth / 2;
                int halfH = bounds.outHeight / 2;
                while ((halfW / sample) >= TARGET_W && (halfH / sample) >= TARGET_H) {
                    sample *= 2;
                }

                bmp = decodeOrientedSubsampled(srcPath, TARGET_W, TARGET_H);
                if (bmp == null) return;

                scaled = Bitmap.createBitmap(TARGET_W, TARGET_H, Bitmap.Config.ARGB_8888);
                Canvas canvas = new Canvas(scaled);
                canvas.drawColor(Color.BLACK);

                float srcW = bmp.getWidth();
                float srcH = bmp.getHeight();
                float scale = Math.max(TARGET_W / srcW, TARGET_H / srcH);
                float cropW = TARGET_W / scale;
                float cropH = TARGET_H / scale;
                int left = Math.max(0, Math.round((srcW - cropW) * 0.5f));
                int top = Math.max(0, Math.round((srcH - cropH) * 0.5f));
                Rect srcRect = new Rect(
                        left, top,
                        Math.min(bmp.getWidth(), left + Math.round(cropW)),
                        Math.min(bmp.getHeight(), top + Math.round(cropH)));
                Rect dstRect = new Rect(0, 0, TARGET_W, TARGET_H);
                Paint paint = new Paint(Paint.FILTER_BITMAP_FLAG);
                canvas.drawBitmap(bmp, srcRect, dstRect, paint);

                ByteBuffer bb = ByteBuffer.allocate(TARGET_W * TARGET_H * 4);
                scaled.copyPixelsToBuffer(bb);

                File outDir = new File(activity.getFilesDir(), "photos");
                if (!outDir.exists()) outDir.mkdirs();
                String base = src.getName();
                int dot = base.lastIndexOf('.');
                if (dot > 0) base = base.substring(0, dot);
                base = base.replaceAll("[^a-zA-Z0-9._-]", "_");
                if (base.isEmpty()) base = "photo";

                File dst = new File(outDir, base + ".raw_rgba");
                if (!dst.exists()) {
                    File[] existing = outDir.listFiles((d, nm) -> nm.endsWith(".raw_rgba"));
                    if (existing != null && existing.length >= MAX_LRU_PHOTOS) {
                        Arrays.sort(existing, (a, b) -> Long.compare(a.lastModified(), b.lastModified()));
                        int toRemove = (existing.length - MAX_LRU_PHOTOS) + 1;
                        for (int i = 0; i < toRemove && i < existing.length; i++) {
                            String evicted = existing[i].getName();
                            if (existing[i].delete()) {
                                Log.i(TAG, "GAIA-PREP-PHOTO-LRU evicted " + evicted);
                            }
                        }
                    }
                }
                File tmp = new File(outDir, base + ".raw_rgba.tmp");
                try (FileOutputStream fos = new FileOutputStream(tmp)) {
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
                if (bmp != null && !bmp.isRecycled()) bmp.recycle();
            }
        });
    }

    /**
     * Chemin unique de diaporama / cadre photo (Lot 10.11) :
     * synchronise la photo dans le cache OpenGL (.raw_rgba) ET ouvre la visionneuse D-Pad
     * en decodant hors thread UI avec inSampleSize + EXIF + recyclage Bitmap propre.
     */
    public void showUnifiedPhotoSlideshow(final String initialPath) {
        if (initialPath != null && !initialPath.isEmpty()) {
            preparePhotoForScreensaver(initialPath);
        }
        ioExecutor.execute(() -> {
            File dir = new File("/sdcard/Pictures/GAIA");
            final ArrayList<String> list = new ArrayList<>();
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
            if (list.isEmpty() && initialPath != null && !initialPath.isEmpty()) {
                list.add(initialPath);
            }
            if (list.isEmpty()) return;

            final int startIdx = Math.max(0, initialPath != null ? list.indexOf(initialPath) : 0);
            final Bitmap firstBmp = decodeOrientedSubsampled(list.get(startIdx), 1920, 1080);
            if (firstBmp == null) return;

            mainHandler.post(() -> {
                if (activity.isFinishing()) {
                    firstBmp.recycle();
                    return;
                }
                try {
                    final int[] idx = new int[] { startIdx };
                    final Bitmap[] currentBmp = new Bitmap[] { firstBmp };
                    final Dialog dlg = new Dialog(activity, android.R.style.Theme_Black_NoTitleBar_Fullscreen);
                    final ImageView iv = new ImageView(activity);
                    iv.setBackgroundColor(0xFF000000);
                    iv.setScaleType(ImageView.ScaleType.FIT_CENTER);
                    iv.setImageBitmap(firstBmp);
                    iv.setOnClickListener(v -> dlg.dismiss());
                    dlg.setOnDismissListener(d -> {
                        iv.setImageBitmap(null);
                        if (currentBmp[0] != null && !currentBmp[0].isRecycled()) {
                            currentBmp[0].recycle();
                            currentBmp[0] = null;
                        }
                    });
                    dlg.setOnKeyListener((d, keyCode, event) -> {
                        if (event.getAction() != KeyEvent.ACTION_DOWN) return false;
                        if ((keyCode == KeyEvent.KEYCODE_DPAD_RIGHT || keyCode == KeyEvent.KEYCODE_DPAD_LEFT) && list.size() > 1) {
                            int step = (keyCode == KeyEvent.KEYCODE_DPAD_RIGHT) ? 1 : (list.size() - 1);
                            final int nextIdx = (idx[0] + step) % list.size();
                            idx[0] = nextIdx;
                            final String targetPath = list.get(nextIdx);
                            preparePhotoForScreensaver(targetPath);
                            ioExecutor.execute(() -> {
                                final Bitmap nextBmp = decodeOrientedSubsampled(targetPath, 1920, 1080);
                                if (nextBmp == null) return;
                                mainHandler.post(() -> {
                                    if (!dlg.isShowing()) {
                                        nextBmp.recycle();
                                        return;
                                    }
                                    Bitmap old = currentBmp[0];
                                    currentBmp[0] = nextBmp;
                                    iv.setImageBitmap(nextBmp);
                                    if (old != null && old != nextBmp && !old.isRecycled()) {
                                        old.recycle();
                                    }
                                });
                            });
                            return true;
                        } else if (keyCode == KeyEvent.KEYCODE_DPAD_CENTER
                                || keyCode == KeyEvent.KEYCODE_ENTER
                                || keyCode == KeyEvent.KEYCODE_BACK) {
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
        });
    }
}
