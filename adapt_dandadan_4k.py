import os
import struct
import etcpak
import numpy as np
from PIL import Image, ImageFilter, ImageEnhance

UPLOAD_DIR = r"C:\Users\sangoku/.gemini/antigravity/brain/b8543a5c-aa72-46e8-ad38-2ab6befdbabd/.user_uploaded"
PC_OUT = r"C:\GAIA-TV\gaia-native\assets\diurnal_dandadan_pc"
KTX_OUT = r"C:\GAIA-TV\gaia-native\assets\diurnal_dandadan_ktx_4k"
REF_KTX = r"C:\GAIA-TV\gaia-native\assets\diurnal_ktx_4k\00_01h30.ktx"

os.makedirs(PC_OUT, exist_ok=True)
os.makedirs(KTX_OUT, exist_ok=True)

# All 13 key diurnal slots mapped directly to uploaded Dan Da Dan images (Parts 1-5)
KEY_MAP = {
    "00_01h30": "media_1795701863710_3755dc4c.webp",  # Deep Night UFO Vortex + Beams
    "01_04h00": "media_1795700807804_ba132464.webp",  # Late Night UFO Single Beam
    "02_06h00": "media_1795700812769_1055f8c8.webp",  # Pre-Dawn Purple-Pink
    "03_07h30": "media_1795700839521_b9486521.webp",  # Dawn Violet-Orange
    "04_09h00": "media_1795700840993_cbcde9d6.webp",  # Sunrise Golden
    "05_12h00": "media_1795700855572_7d1047de.webp",  # High Zenith Sun
    "06_14h15": "media_1795700856725_1a6ea029.webp",  # Afternoon Clear
    "07_16h30": "media_1795700861337_0e146d55.webp",  # Late Afternoon Sun Left
    "08_17h45": "media_1795701139429_0cb615a0.webp",  # Crimson Sun + Yokai Wisps
    "09_18h45": "media_1795701140733_6a09c08c.webp",  # Fiery Starburst Sunset
    "10_19h30": "media_1795701868301_7e54a3c7.webp",  # Twilight Fireflies & Yokai Mist
    "11_20h30": "media_1795701866804_9a2295e8.webp",  # Night Starry Crescent Moon
    "12_23h30": "media_1795701865203_80c15a4c.webp",  # Deep Night Aurora + Moon + Yokai Wisps
}

with open(REF_KTX, "rb") as f:
    ktx_hdr = f.read(68)  # 64-byte KTX header + 4-byte imageSize

def load_upscale_4k(fname):
    p = os.path.join(UPLOAD_DIR, fname)
    im = Image.open(p).convert("RGB")
    im4k = im.resize((3840, 2160), Image.Resampling.LANCZOS)
    im4k = im4k.filter(ImageFilter.UnsharpMask(radius=1.1, percent=55, threshold=2))
    return im4k

print("Upscaling all 13 Dan Da Dan key images to 4K (3840x2160)...")
keys_img = {}
for k, fname in KEY_MAP.items():
    keys_img[k] = load_upscale_4k(fname)
    print(f"  4K ready: {k}")

ORDERED_KEYS = [
    "00_01h30", "01_04h00", "02_06h00", "03_07h30", "04_09h00", "05_12h00",
    "06_14h15", "07_16h30", "08_17h45", "09_18h45", "10_19h30", "11_20h30", "12_23h30"
]
INTERP_NAMES = [
    "00b_02h45", "01b_05h00", "02b_06h45", "03b_08h15", "04b_10h30", "05b_13h08",
    "06b_15h22", "07b_17h08", "08b_18h15", "09b_19h08", "10b_20h00", "11b_22h00", "12b_00h30"
]

# Write 13 key KTX 4K + 26 PC raw_rgb
for i, k in enumerate(ORDERED_KEYS):
    im = keys_img[k]
    raw_path = os.path.join(PC_OUT, f"{k}.raw_rgb")
    with open(raw_path, "wb") as f:
        f.write(im.tobytes())

    # Compress ETC2 RGB8 using etcpak (requires RGBA bytes)
    rgba = im.convert("RGBA").tobytes()
    etc2_bytes = etcpak.compress_etc2_rgb(rgba, 3840, 2160)
    ktx_path = os.path.join(KTX_OUT, f"{k}.ktx")
    with open(ktx_path, "wb") as f:
        f.write(ktx_hdr)
        f.write(etc2_bytes)
    print(f"  Encoded KTX 4K: {k}.ktx ({os.path.getsize(ktx_path)} bytes)")

    # Also write intermediate .raw_rgb for PC
    nxt = keys_img[ORDERED_KEYS[(i + 1) % len(ORDERED_KEYS)]]
    mid = Image.blend(im, nxt, 0.5)
    mid_path = os.path.join(PC_OUT, f"{INTERP_NAMES[i]}.raw_rgb")
    with open(mid_path, "wb") as f:
        f.write(mid.tobytes())

print("ALL_DONE_DANDADAN_4K")
