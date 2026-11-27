import gzip
import os
import time
from PIL import Image

TV = "192.168.2.16:5555"
PKG = "org.gaiatv.gaia"

# 1. Trigger fresh GPU screencap
print("Triggering fresh GPU read_pixels screencap...")
os.system(f'adb -s {TV} shell "run-as {PKG} touch files/snap_cmd.txt"')
time.sleep(0.6)

# 2. Pull fresh rgba buffer
temp_gz = os.path.expandvars(r'%TEMP%\screen_gpu.rgba.gz')
if os.path.exists(temp_gz):
    os.remove(temp_gz)

os.system(f'adb -s {TV} exec-out "run-as {PKG} gzip -c files/screen_gpu.rgba" > "{temp_gz}"')

with gzip.open(temp_gz, 'rb') as f:
    raw = f.read()

print(f"Read {len(raw)} bytes from screencap.")
if len(raw) == 1920 * 1080 * 4:
    img = Image.frombytes('RGBA', (1920, 1080), raw)
    img = img.transpose(Image.FLIP_TOP_BOTTOM)
    out_jpg = r'C:\Users\sangoku\.gemini\antigravity\brain\b8543a5c-aa72-46e8-ad38-2ab6befdbabd\tv_live_home_new.jpg'
    img.convert('RGB').save(out_jpg, quality=95)
    print('Successfully saved fresh image to:', out_jpg)
else:
    print("Warning: unexpected buffer size:", len(raw))
