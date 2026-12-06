import subprocess, time, sys, os
from PIL import Image

out_name = sys.argv[1] if len(sys.argv) > 1 else 'screen_tv_capture.jpg'
out_path = rf'C:\Users\sangoku\.gemini\antigravity\brain\b8543a5c-aa72-46e8-ad38-2ab6befdbabd\{out_name}'
TV = '192.168.2.16:5555'

# 1. Trigger snapshot via run-as
subprocess.run(['adb', '-s', TV, 'shell', 'run-as org.gaiatv.gaia rm -f files/screen_gpu.rgba /sdcard/Android/data/org.gaiatv.gaia/files/screen_gpu.rgba'])
subprocess.run(['adb', '-s', TV, 'shell', 'run-as org.gaiatv.gaia touch files/snap_cmd.txt'])

# 2. Wait until /sdcard/Android/data/org.gaiatv.gaia/files/screen_gpu.rgba reaches 8294400 bytes
for attempt in range(25):
    time.sleep(0.2)
    res = subprocess.run(['adb', '-s', TV, 'shell', 'ls -l /sdcard/Android/data/org.gaiatv.gaia/files/screen_gpu.rgba'],
                         stdout=subprocess.PIPE, text=True)
    parts = res.stdout.strip().split()
    if len(parts) >= 5 and parts[4] == '8294400':
        print(f'GPU Snapshot ready after {attempt+1} polls')
        break

# 3. Pull file cleanly with adb pull
local_rgba = r'C:\GAIA-TV\gaia-native\screen_pulled.rgba'
if os.path.exists(local_rgba):
    os.remove(local_rgba)
subprocess.run(['adb', '-s', TV, 'pull', '/sdcard/Android/data/org.gaiatv.gaia/files/screen_gpu.rgba', local_rgba], stdout=subprocess.PIPE)

if os.path.exists(local_rgba):
    with open(local_rgba, 'rb') as f:
        data = f.read()
    print(f'Pulled {len(data)} bytes')
    if len(data) == 1920 * 1080 * 4:
        img = Image.frombytes('RGBA', (1920, 1080), data).transpose(Image.Transpose.FLIP_TOP_BOTTOM).convert('RGB')
        img.save(out_path, quality=94)
        print('SUCCESS: Saved capture to', out_path)
    os.remove(local_rgba)
