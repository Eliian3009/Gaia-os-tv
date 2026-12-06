import subprocess
import time
from PIL import Image

TV = "192.168.2.16:5555"

def adb(args):
    return subprocess.run(["adb", "-s", TV] + args, capture_output=True, text=True)

def key(k):
    adb(["shell", "input", "keyevent", str(k)])

print("1. Force starting from clean state...")
# Press BACK to ensure we are on Home
key(4)
time.sleep(0.5)
key(4)
time.sleep(0.5)

print("2. Opening GAIA Hub & Solar Globe...")
# On Home: Tile 0 is Videos, move right or down-right to GAIA Hub
# Let's ensure we are at top-left: send UP and LEFT twice
key(19); time.sleep(0.2)
key(21); time.sleep(0.2)

# Move down-right to GAIA Hub (or Chalkboard Screensaver note 6)
# Move right:
key(22); time.sleep(0.4)
key(23); time.sleep(0.6) # Open folder
key(20); time.sleep(0.3)
key(22); time.sleep(0.3)
key(23); time.sleep(1.2) # Launch globe

print("3. Capturing Initial 3D Globe view...")
adb(["shell", "screencap", "-p", "/sdcard/tv_globe_view1.png"])
adb(["pull", "/sdcard/tv_globe_view1.png", r"C:\GAIA-TV\gaia-native\tv_globe_view1.png"])

im1 = Image.open(r"C:\GAIA-TV\gaia-native\tv_globe_view1.png")
im1.thumbnail((960, 540))
im1.save(r"C:\Users\sangoku\.gemini\antigravity\brain\b8543a5c-aa72-46e8-ad38-2ab6befdbabd\tv_globe_view1_thumb.png")
print("Saved tv_globe_view1_thumb.png")

print("4. Cycling countries to day side / Pacific / Southern Hemisphere...")
# 93 is PAGE_DOWN or LB/RB to cycle countries
for _ in range(16):
    key(93)
    time.sleep(0.08)
time.sleep(1.5)

adb(["shell", "screencap", "-p", "/sdcard/tv_globe_view2.png"])
adb(["pull", "/sdcard/tv_globe_view2.png", r"C:\GAIA-TV\gaia-native\tv_globe_view2.png"])

im2 = Image.open(r"C:\GAIA-TV\gaia-native\tv_globe_view2.png")
im2.thumbnail((960, 540))
im2.save(r"C:\Users\sangoku\.gemini\antigravity\brain\b8543a5c-aa72-46e8-ad38-2ab6befdbabd\tv_globe_view2_thumb.png")
print("Saved tv_globe_view2_thumb.png")

print("5. Tilting camera to view South Pole / Antarctica cleanly...")
# 19 is UP, 20 is DOWN (pitch)
for _ in range(8):
    key(19)
    time.sleep(0.1)
time.sleep(1.0)

adb(["shell", "screencap", "-p", "/sdcard/tv_globe_polar.png"])
adb(["pull", "/sdcard/tv_globe_polar.png", r"C:\GAIA-TV\gaia-native\tv_globe_polar.png"])

im3 = Image.open(r"C:\GAIA-TV\gaia-native\tv_globe_polar.png")
im3.thumbnail((960, 540))
im3.save(r"C:\Users\sangoku\.gemini\antigravity\brain\b8543a5c-aa72-46e8-ad38-2ab6befdbabd\tv_globe_polar_thumb.png")
print("Saved tv_globe_polar_thumb.png")
