package org.gaiatv.gaia;

import android.app.Activity;
import android.util.Log;

import java.io.BufferedReader;
import java.io.File;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.function.BooleanSupplier;

/**
 * Synchronisation asynchrone Google Calendar (.ics) vers `calendar_live.txt`.
 */
public final class CalendarSyncHelper {
    private CalendarSyncHelper() {}

    public static void startWorker(Activity act, BooleanSupplier isRunning) {
        new Thread(() -> {
            File urlFile = new File(act.getFilesDir(), "calendar_ics_url.txt");
            final File outFile = new File(act.getFilesDir(), "calendar_live.txt");
            while (isRunning.getAsBoolean() && !act.isFinishing()) {
                try {
                    File targetFile = urlFile;
                    if (!targetFile.exists()) {
                        File sdFile = new File("/sdcard/calendar_ics_url.txt");
                        if (sdFile.exists()) targetFile = sdFile;
                    }
                    if (targetFile.exists()) {
                        String icsUrl = new String(Files.readAllBytes(targetFile.toPath())).trim();
                        if (icsUrl.startsWith("https://")) {
                            HttpURLConnection conn = (HttpURLConnection) new URL(icsUrl).openConnection();
                            conn.setConnectTimeout(6000);
                            conn.setReadTimeout(8000);
                            if (conn.getResponseCode() == 200) {
                                BufferedReader br = new BufferedReader(new InputStreamReader(conn.getInputStream()));
                                List<String> events = new ArrayList<>();
                                String line, curTime = "", curSummary = "";
                                boolean inEvent = false;
                                while ((line = br.readLine()) != null) {
                                    if (line.equals("BEGIN:VEVENT")) { inEvent = true; curTime = ""; curSummary = ""; }
                                    else if (line.equals("END:VEVENT") && inEvent) {
                                        if (!curSummary.isEmpty() && !curTime.isEmpty()) events.add(curTime + "|" + curSummary);
                                        inEvent = false;
                                    } else if (inEvent && line.startsWith("DTSTART")) {
                                        int tIdx = line.indexOf('T');
                                        curTime = (tIdx > 0 && tIdx + 5 <= line.length())
                                            ? line.substring(tIdx + 1, tIdx + 3) + ":" + line.substring(tIdx + 3, tIdx + 5)
                                            : "Jour";
                                    } else if (inEvent && line.startsWith("SUMMARY:")) {
                                        curSummary = line.substring(8).trim();
                                    }
                                }
                                br.close();
                                StringBuilder sb = new StringBuilder();
                                int start = Math.max(0, events.size() - 6);
                                for (int i = start; i < events.size(); i++) sb.append(events.get(i)).append('\n');
                                Files.write(outFile.toPath(), sb.toString().getBytes(StandardCharsets.UTF_8));
                                Log.i("GAIA-CAL", "Google Calendar synchronisé (" + events.size() + " événements)");
                            }
                            conn.disconnect();
                        }
                    }
                } catch (Exception e) {
                    Log.w("GAIA-CAL", "Sync agenda: " + e.getMessage());
                }
                try { Thread.sleep(30 * 60 * 1000L); } catch (InterruptedException ignored) { break; }
            }
        }, "gaia-calendar-sync").start();
    }
}
