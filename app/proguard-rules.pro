# GAIA-TV OS — Règles R8 / ProGuard (Lot 12.2)
# Préserve l'ensemble des frontières JNI, composants AndroidManifest et réflexions système.

# 1. Méthodes natives JNI (toute classe confondue)
-keepclasseswithmembernames,includedescriptorclasses class * {
    native <methods>;
}

# 2. Pont JNI Rust <-> Java et constantes générées
-keep class org.gaiatv.gaia.NativeBridge { *; }
-keep class org.gaiatv.gaia.GaiaCmd { *; }

# 3. Composants déclarés dans AndroidManifest.xml (NativeActivity, Services, Receiver)
-keep class org.gaiatv.gaia.MainActivity { *; }
-keep class org.gaiatv.gaia.RestartActivity { *; }
-keep class org.gaiatv.gaia.CloudGamingActivity { *; }
-keep class org.gaiatv.gaia.BootReceiver { *; }
-keep class org.gaiatv.gaia.GaiaVpnService { *; }
-keep class org.gaiatv.gaia.GaiaHomeInterceptorService { *; }

# 4. Helpers instanciés / appelés depuis MainActivity
-keep class org.gaiatv.gaia.CommandDispatcher { *; }
-keep class org.gaiatv.gaia.AirPlayController { *; }
-keep class org.gaiatv.gaia.PhotoPipeline { *; }
-keep class org.gaiatv.gaia.GamepadManager { *; }
-keep class org.gaiatv.gaia.AppLauncher { *; }
-keep class org.gaiatv.gaia.HdmiController { *; }
-keep class org.gaiatv.gaia.MediaHandoffHelper { *; }

# Conserve les attributs de pile utiles en cas de crash terrain
-keepattributes SourceFile,LineNumberTable
-dontwarn android.media.tv.**
