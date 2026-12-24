# Matrice de Compatibilité Matérielle — GAIA-TV OS (Lot 19.2)

Ce document répertorie uniquement les **mesures réellement observées** ainsi que les profils GPU/backend cibles gérés par `src/render/backend.rs` (`Gles32Backend` et `Vulkan11PrototypeBackend`).

## 1. Appareils mesurés

| Appareil | ABI / OS | GPU / Backend | PSS médian | Latence D-Pad | Smoke / CI | Statut |
|---|---|---|---|---|---|---|
| **TCL Smart TV (`rtd6748`, G10)** | `armeabi-v7a` · Android 14 (`UTT2.250416.001`) | PowerVR SGX · `Gles32Backend` (`avoid_discard_tbdr=true`, 128 couches) | **105,4 Mo** (`105 447 Ko`, seuil `<= 125 Mo`) | **12,2 ms** (seuil `< 25 ms`) | `tv_smoke.ps1 -FullMetrics` **42/42**, GZDoom `E1M1`/`E1M2` 1080p, voix offline `< 1 ms` | **Vérifié matériel** |
| **Runner CI Linux (`ubuntu-latest`)** | `x86_64` · Linux | Mesa `llvmpipe` · `Gles32Backend` (`GL 3.3` override) | N/A | N/A | `278+` tests Rust, `cargo-deny`, 5 golden PPM, APK multi-ABI | **Vérifié CI** |

## 2. Profils GPU supportés (`src/render/backend.rs`)

| Profil | Détection | Atlas recommandé | `avoid_discard_tbdr` | ASTC / KTX2 | Statut matériel ARM64 |
|---|---|---|---|---|---|
| `PowerVrSgx` | `powervr` / `rogue` / `imagination` | 128 couches | `true` | ETC2 (KTX2 via prototype Vulkan) | **Vérifié (ARMv7 TCL)** |
| `Adreno` | `adreno` / `qualcomm` | 256 couches | `false` | ETC2 + ASTC (`Vulkan11Proto`) | En attente matériel physique (Shield / Google TV / Sony) |
| `Mali` | `mali` / `arm` | 128 couches | `true` | ETC2 + ASTC | En attente matériel physique (Fire TV / Box ARM64) |
| `MesaSoftware` | `llvmpipe` / `softpipe` / `mesa` | 128 couches | `true` | ETC2 | **Vérifié CI** |
| `Generic` | repli | 128 couches | `true` | ETC2 | Profil de secours sûr |

## 3. Critères de certification d'une nouvelle box ARM64
1. Installer l'APK multi-ABI signé (`adb install -r`) — vérifier `arm64-v8a`.
2. Exécuter `scripts/tv_smoke.ps1 -TvIp <IP> -AdbSerial <IP>:5555 -FullMetrics` → **42/42**, PSS médian `<= 125 000 Ko`, D-Pad `< 25 ms`.
3. Vérifier `GET /api/intent`, `GET /api/retro/status`, sortie HDMI/CEC et session AirPlay 10 min.
4. Ajouter les chiffres bruts et la date dans le tableau ci-dessus.
