package org.gaiatv.gaia;

import android.content.Intent;
import android.net.VpnService;
import android.os.ParcelFileDescriptor;
import android.util.Log;

public class GaiaVpnService extends VpnService {
    private static final String TAG = "GAIA-VPN";
    public static final String ACTION_START = "org.gaiatv.gaia.VPN_START";
    public static final String ACTION_STOP  = "org.gaiatv.gaia.VPN_STOP";
    private static volatile GaiaVpnService activeInstance = null;

    public static boolean protectSocketFd(int fd) {
        GaiaVpnService inst = activeInstance;
        return inst != null && inst.protect(fd);
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent == null || ACTION_STOP.equals(intent.getAction())) {
            try { MainActivity.nativeStopVpn(); } catch (Throwable ignored) {}
            activeInstance = null;
            stopSelf();
            return START_NOT_STICKY;
        }

        activeInstance = this;
        String region  = intent.getStringExtra("region");
        String address = intent.getStringExtra("address");
        String dns     = intent.getStringExtra("dns");
        if (region == null)  region  = "qc";
        if (address == null) address = "10.66.66.2/32";
        if (dns == null)     dns     = "1.1.1.1";

        String ip = address.contains("/") ? address.substring(0, address.indexOf('/')) : address;
        int prefix = 32;
        if (address.contains("/")) {
            try { prefix = Integer.parseInt(address.substring(address.indexOf('/') + 1).trim()); } catch (Throwable ignored) {}
        }

        try {
            Builder builder = new Builder()
                .setSession("GAIA-TV VPN (" + region.toUpperCase() + ")")
                .setMtu(1280)
                .addAddress(ip, prefix)
                .addRoute("0.0.0.0", 0)
                .addDnsServer(dns);

            ParcelFileDescriptor pfd = builder.establish();
            if (pfd == null) {
                Log.e(TAG, "VpnService.Builder.establish() returned null");
                stopSelf();
                return START_NOT_STICKY;
            }
            final int fd = pfd.detachFd();
            final String regFinal = region;
            Log.i(TAG, "TUN établi fd=" + fd + " region=" + regFinal + " ip=" + ip + "/" + prefix);
            new Thread(() -> MainActivity.nativeStartVpn(fd, regFinal), "gaia-vpn-init").start();
        } catch (Throwable e) {
            Log.e(TAG, "Erreur démarrage VPN: " + e.getMessage());
            stopSelf();
        }
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        try { MainActivity.nativeStopVpn(); } catch (Throwable ignored) {}
        activeInstance = null;
        super.onDestroy();
    }
}
