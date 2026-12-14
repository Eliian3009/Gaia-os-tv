package org.gaiatv.gaia;

import android.content.Context;
import android.content.Intent;
import android.net.VpnService;
import android.os.Build;
import android.os.ParcelFileDescriptor;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import android.util.Log;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.KeyStore;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

public class GaiaVpnService extends VpnService {
    private static final String TAG = "GAIA-VPN";
    private static final String KEYSTORE_ALIAS = "gaia_wg_aes256_gcm_v1";
    private static final String KEYSTORE_PREFIX = "GAIAKS1:";
    public static final String ACTION_START = "org.gaiatv.gaia.VPN_START";
    public static final String ACTION_STOP  = "org.gaiatv.gaia.VPN_STOP";
    private static volatile GaiaVpnService activeInstance = null;

    private static SecretKey getOrCreateKeystoreKey() throws Exception {
        KeyStore ks = KeyStore.getInstance("AndroidKeyStore");
        ks.load(null);
        if (ks.containsAlias(KEYSTORE_ALIAS)) {
            KeyStore.Entry entry = ks.getEntry(KEYSTORE_ALIAS, null);
            if (entry instanceof KeyStore.SecretKeyEntry) {
                return ((KeyStore.SecretKeyEntry) entry).getSecretKey();
            }
        }
        KeyGenerator kg = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            kg.init(new KeyGenParameterSpec.Builder(
                KEYSTORE_ALIAS,
                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build());
        }
        return kg.generateKey();
    }

    /** Chiffre une config WireGuard via Android Keystore (AES-256-GCM) avant écriture disque (Lot 13.4). */
    public static boolean encryptAndSaveWgConf(Context ctx, String region, String plaintext) {
        try {
            SecretKey key = getOrCreateKeystoreKey();
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, key);
            byte[] iv = cipher.getIV();
            byte[] ct = cipher.doFinal(plaintext.getBytes(StandardCharsets.UTF_8));
            String payload = KEYSTORE_PREFIX
                + Base64.encodeToString(iv, Base64.NO_WRAP) + ":"
                + Base64.encodeToString(ct, Base64.NO_WRAP);
            File out = new File(ctx.getFilesDir(), "vpn_" + region + ".conf.ks");
            Files.write(out.toPath(), payload.getBytes(StandardCharsets.UTF_8));
            return true;
        } catch (Throwable e) {
            Log.e(TAG, "Keystore AES-GCM encrypt err: " + e.getMessage());
            return false;
        }
    }

    /** Déchiffre une config WireGuard protégée par Android Keystore (AES-256-GCM). */
    public static String loadDecryptedWgConf(Context ctx, String region) {
        try {
            File f = new File(ctx.getFilesDir(), "vpn_" + region + ".conf.ks");
            if (!f.exists()) return null;
            String raw = new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8).trim();
            if (!raw.startsWith(KEYSTORE_PREFIX)) return raw;
            String[] parts = raw.substring(KEYSTORE_PREFIX.length()).split(":", 2);
            if (parts.length != 2) return null;
            byte[] iv = Base64.decode(parts[0], Base64.NO_WRAP);
            byte[] ct = Base64.decode(parts[1], Base64.NO_WRAP);
            SecretKey key = getOrCreateKeystoreKey();
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(128, iv));
            return new String(cipher.doFinal(ct), StandardCharsets.UTF_8);
        } catch (Throwable e) {
            Log.e(TAG, "Keystore AES-GCM decrypt err: " + e.getMessage());
            return null;
        }
    }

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
