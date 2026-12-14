package org.gaiatv.gaia;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.graphics.Color;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.util.Log;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.webkit.CookieManager;
import android.webkit.PermissionRequest;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.widget.Toast;

/**
 * Client Cloud Gaming plein écran embarqué pour GAIA-TV OS (Xbox Game Pass / xCloud).
 * Active les cookies tiers (connexion Microsoft Live), WebRTC, Gamepad API (manettes Xbox/PS5/8BitDo)
 * et le décodage vidéo matériel dans une WebView dédiée.
 */
public final class CloudGamingActivity extends Activity {
    private static final String TAG = "GAIA-CLOUD";
    public static final String EXTRA_PROVIDER = "provider";
    public static final String EXTRA_URL = "url";

    public static final String XBOX_CLOUD_URL = "https://www.xbox.com/play";
    private static final String DESKTOP_CHROME_UA =
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

    private WebView webView;
    private FrameLayout rootContainer;
    private View customFullscreenView;
    private WebChromeClient.CustomViewCallback customViewCallback;
    private long lastBackPressMs = 0L;

    @SuppressLint("SetJavaScriptEnabled")
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        applyImmersiveMode();

        String provider = getIntent() != null ? getIntent().getStringExtra(EXTRA_PROVIDER) : "xbox";
        String targetUrl = getIntent() != null ? getIntent().getStringExtra(EXTRA_URL) : null;
        if (targetUrl == null || targetUrl.trim().isEmpty()) {
            targetUrl = resolveProviderUrl(provider);
        }

        rootContainer = new FrameLayout(this);
        rootContainer.setBackgroundColor(Color.parseColor("#0B0F14"));

        webView = new WebView(this);
        webView.setBackgroundColor(Color.parseColor("#0B0F14"));
        webView.setFocusable(true);
        webView.setFocusableInTouchMode(true);

        WebSettings ws = webView.getSettings();
        ws.setJavaScriptEnabled(true);
        ws.setDomStorageEnabled(true);
        ws.setDatabaseEnabled(true);
        ws.setMediaPlaybackRequiresUserGesture(false);
        ws.setUseWideViewPort(true);
        ws.setLoadWithOverviewMode(true);
        ws.setSupportMultipleWindows(false);
        ws.setJavaScriptCanOpenWindowsAutomatically(true);
        ws.setUserAgentString(DESKTOP_CHROME_UA);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.LOLLIPOP) {
            ws.setMixedContentMode(WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE);
        }

        CookieManager cm = CookieManager.getInstance();
        cm.setAcceptCookie(true);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.LOLLIPOP) {
            cm.setAcceptThirdPartyCookies(webView, true);
        }

        webView.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                return false; // Garder OAuth Microsoft / Xbox dans la même WebView
            }
        });

        webView.setWebChromeClient(new WebChromeClient() {
            @Override
            public void onPermissionRequest(final PermissionRequest request) {
                runOnUiThread(() -> {
                    try {
                        request.grant(request.getResources());
                    } catch (Throwable e) {
                        Log.w(TAG, "PermissionRequest grant err: " + e.getMessage());
                    }
                });
            }

            @Override
            public void onShowCustomView(View view, CustomViewCallback callback) {
                if (customFullscreenView != null) {
                    callback.onCustomViewHidden();
                    return;
                }
                customFullscreenView = view;
                customViewCallback = callback;
                rootContainer.addView(view, new FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT));
                webView.setVisibility(View.GONE);
                applyImmersiveMode();
            }

            @Override
            public void onHideCustomView() {
                if (customFullscreenView == null) return;
                rootContainer.removeView(customFullscreenView);
                customFullscreenView = null;
                if (customViewCallback != null) {
                    customViewCallback.onCustomViewHidden();
                    customViewCallback = null;
                }
                webView.setVisibility(View.VISIBLE);
                applyImmersiveMode();
            }
        });

        rootContainer.addView(webView, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT));
        setContentView(rootContainer);

        Log.i(TAG, "GAIA-CLOUD-OPEN -> provider=" + provider + " url=" + targetUrl);
        Toast.makeText(this, "Xbox Cloud Gaming · Double RETOUR pour revenir à GAIA", Toast.LENGTH_LONG).show();
        webView.requestFocus();
        webView.loadUrl(targetUrl);
    }

    public static String resolveProviderUrl(String provider) {
        if (provider != null) {
            String p = provider.trim().toLowerCase();
            if (p.contains("geforce") || p.contains("gfn")) {
                return "https://play.geforcenow.com";
            }
            if (p.contains("luna")) {
                return "https://luna.amazon.com";
            }
        }
        return XBOX_CLOUD_URL;
    }

    private void applyImmersiveMode() {
        try {
            getWindow().getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                            | View.SYSTEM_UI_FLAG_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
        } catch (Throwable ignored) {}
    }

    @Override
    public boolean onKeyDown(int keyCode, KeyEvent event) {
        if (keyCode == KeyEvent.KEYCODE_BACK) {
            long now = SystemClock.uptimeMillis();
            if (now - lastBackPressMs < 2000L) {
                finish();
                return true;
            }
            lastBackPressMs = now;
            if (webView != null && webView.canGoBack()) {
                webView.goBack();
            }
            Toast.makeText(this, "Appuyez encore sur RETOUR pour quitter vers GAIA-TV", Toast.LENGTH_SHORT).show();
            return true;
        }
        return super.onKeyDown(keyCode, event);
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (webView != null) webView.onResume();
        applyImmersiveMode();
    }

    @Override
    protected void onPause() {
        if (webView != null) webView.onPause();
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        if (webView != null) {
            try {
                rootContainer.removeView(webView);
                webView.stopLoading();
                webView.destroy();
            } catch (Throwable ignored) {}
            webView = null;
        }
        super.onDestroy();
    }
}
