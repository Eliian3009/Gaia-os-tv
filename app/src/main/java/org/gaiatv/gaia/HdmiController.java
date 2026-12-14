package org.gaiatv.gaia;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.media.tv.TvContract;
import android.media.tv.TvInputInfo;
import android.media.tv.TvInputManager;
import android.net.Uri;
import android.os.Build;
import android.util.Log;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;

/**
 * Contrôleur HDMI multi-marques Android TV (TvInputManager passthrough + profils constructeur).
 */
public final class HdmiController {
    private static final String TAG = "GAIA-HDMI";

    private HdmiController() {}

    public static String resolveBrand(Activity act) {
        try {
            File f = new File(act.getFilesDir(), "hdmi_brand.txt");
            if (f.exists()) {
                String saved = new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8).trim().toLowerCase();
                if (!saved.isEmpty() && !"auto".equals(saved)) {
                    return saved;
                }
            }
        } catch (Throwable ignored) {}
        String m = ((Build.MANUFACTURER != null ? Build.MANUFACTURER : "") + " "
                + (Build.BRAND != null ? Build.BRAND : "")).toLowerCase();
        if (m.contains("tcl")) return "tcl";
        if (m.contains("sony")) return "sony";
        if (m.contains("philips") || m.contains("tpv")) return "philips";
        if (m.contains("hisense")) return "hisense";
        if (m.contains("samsung")) return "samsung";
        return "generic";
    }

    public static void switchInput(Activity act, String port, Runnable fallbackApp) {
        String num = port.replaceAll("[^0-9]", "");
        int portIdx = Math.max(0, (num.isEmpty() ? 1 : Integer.parseInt(num)) - 1);
        try {
            TvInputManager tim = (TvInputManager) act.getSystemService(Context.TV_INPUT_SERVICE);
            if (tim != null) {
                List<TvInputInfo> hdmiInputs = new ArrayList<>();
                for (TvInputInfo info : tim.getTvInputList()) {
                    if (info.getType() == TvInputInfo.TYPE_HDMI) {
                        hdmiInputs.add(info);
                        CharSequence cl = (Build.VERSION.SDK_INT >= 24) ? info.loadCustomLabel(act) : null;
                        CharSequence lb = info.loadLabel(act);
                        String idUp = info.getId().toUpperCase();
                        String lblUp = ((cl != null ? cl.toString() : "") + " " + (lb != null ? lb.toString() : "")).toUpperCase();
                        boolean match = (!num.isEmpty() && (lblUp.contains("HDMI " + num) || lblUp.contains("HDMI" + num) || idUp.contains("HDMI" + num)))
                            || ("HDMI1".equals(port) && (idUp.endsWith("HW15") || idUp.endsWith("4128")))
                            || ("HDMI2".equals(port) && (idUp.endsWith("HW16") || idUp.endsWith("4384")))
                            || ("HDMI3".equals(port) && (idUp.endsWith("HW17") || idUp.endsWith("4640")));
                        if (match) {
                            Uri passthrough = TvContract.buildChannelUriForPassthroughInput(info.getId());
                            act.startActivity(new Intent(Intent.ACTION_VIEW, passthrough).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                            Log.i(TAG, "GAIA-HDMI-OK [TvInputManager] -> " + port + " (" + info.getId() + ")");
                            return;
                        }
                    }
                }
                if (portIdx < hdmiInputs.size()) {
                    TvInputInfo info = hdmiInputs.get(portIdx);
                    CharSequence lb = info.loadLabel(act);
                    Uri passthrough = TvContract.buildChannelUriForPassthroughInput(info.getId());
                    act.startActivity(new Intent(Intent.ACTION_VIEW, passthrough).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                    Log.i(TAG, "GAIA-HDMI-OK [TvInputManager.IndexFallback] -> port=" + port
                        + " selectedId=" + info.getId()
                        + " label=" + (lb != null ? lb.toString() : "n/a")
                        + " index=" + portIdx + "/" + hdmiInputs.size());
                    return;
                }
            }
        } catch (Throwable e) {
            Log.w(TAG, "TvInputManager fallback: " + e.getMessage());
        }

        String brand = resolveBrand(act);
        String uriStr = brandFallbackUri(brand, port);
        if (uriStr != null) {
            try {
                act.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(uriStr)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                Log.i(TAG, "GAIA-HDMI-OK [" + brand + "] -> " + port);
                return;
            } catch (Throwable ignored) {}
        }
        if (fallbackApp != null) {
            Log.i(TAG, "GAIA-HDMI-FALLBACK [CustomApp] -> port=" + port + " brand=" + brand);
            fallbackApp.run();
        } else {
            try {
                Log.i(TAG, "GAIA-HDMI-FALLBACK [TvContract.Channels] -> port=" + port + " brand=" + brand);
                act.startActivity(new Intent(Intent.ACTION_VIEW, TvContract.Channels.CONTENT_URI).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            } catch (Throwable ignored) {}
        }
    }

    private static String brandFallbackUri(String brand, String port) {
        if ("tcl".equals(brand)) {
            return "HDMI1".equals(port)
                ? "content://android.media.tv/passthrough/com.tcl.tvinput%2F.hdmi.HdmiInputService%2FHW1413744128"
                : "HDMI2".equals(port)
                ? "content://android.media.tv/passthrough/com.tcl.tvinput%2F.hdmi.HdmiInputService%2FHW1413744384"
                : "content://android.media.tv/passthrough/com.tcl.tvinput%2F.hdmi.HdmiInputService%2FHW1413744640";
        }
        if ("sony".equals(brand)) {
            return "HDMI1".equals(port)
                ? "content://android.media.tv/passthrough/com.sony.dtv.tvinput.external%2F.ExternalTvInputService%2FHW0"
                : "HDMI2".equals(port)
                ? "content://android.media.tv/passthrough/com.sony.dtv.tvinput.external%2F.ExternalTvInputService%2FHW1"
                : "content://android.media.tv/passthrough/com.sony.dtv.tvinput.external%2F.ExternalTvInputService%2FHW2";
        }
        if ("philips".equals(brand)) {
            return "HDMI1".equals(port)
                ? "content://android.media.tv/passthrough/org.droidtv.tvinput%2F.hdmi.HdmiInputService%2FHW0"
                : "HDMI2".equals(port)
                ? "content://android.media.tv/passthrough/org.droidtv.tvinput%2F.hdmi.HdmiInputService%2FHW1"
                : "content://android.media.tv/passthrough/org.droidtv.tvinput%2F.hdmi.HdmiInputService%2FHW2";
        }
        return null;
    }

    public static void exportInputs(Activity act) {
        new Thread(() -> {
            try {
                TvInputManager tvMgr = (TvInputManager) act.getSystemService(Context.TV_INPUT_SERVICE);
                if (tvMgr == null) return;
                StringBuilder sb = new StringBuilder();
                for (TvInputInfo info : tvMgr.getTvInputList()) {
                    if (info.getType() == TvInputInfo.TYPE_HDMI) {
                        CharSequence customLbl = (Build.VERSION.SDK_INT >= 24) ? info.loadCustomLabel(act) : null;
                        CharSequence baseLbl = info.loadLabel(act);
                        String lblStr = (customLbl != null && customLbl.length() > 0) ? customLbl.toString() : (baseLbl != null ? baseLbl.toString() : "");
                        String idUp = info.getId().toUpperCase();
                        String lblUp = lblStr.toUpperCase();
                        String port = (idUp.contains("HDMI1") || idUp.endsWith("HW15") || idUp.endsWith("4128") || lblUp.equals("HDMI 1")) ? "HDMI1"
                                    : (idUp.contains("HDMI2") || idUp.endsWith("HW16") || idUp.endsWith("4384") || lblUp.equals("HDMI 2")) ? "HDMI2"
                                    : (idUp.contains("HDMI3") || idUp.endsWith("HW17") || idUp.endsWith("4640") || lblUp.equals("HDMI 3")) ? "HDMI3" : info.getId();
                        sb.append(port).append('|').append(!lblStr.isEmpty() ? lblStr.replace("|", " ") : port).append('\n');
                    }
                }
                Files.write(
                    new File(act.getFilesDir(), "hdmi_inputs.txt").toPath(),
                    sb.toString().getBytes(StandardCharsets.UTF_8)
                );
                Log.i(TAG, "GAIA-HDMI-EXPORT: " + sb.toString().replace('\n', ';'));
            } catch (Throwable ignored) {}
        }, "gaia-hdmi-export").start();
    }
}
