from PIL import Image
import glob
import os

out_dir = r"C:\Users\sangoku\.gemini\antigravity\brain\b8543a5c-aa72-46e8-ad38-2ab6befdbabd"
for raw_path in glob.glob(os.path.join(out_dir, "screen_pc_*.raw")):
    jpg_path = raw_path[:-4] + ".jpg"
    with open(raw_path, "rb") as f:
        data = f.read()
    img = Image.frombytes("RGBA", (1920, 1080), data)
    rgb = img.convert("RGB")
    rgb.save(jpg_path, "JPEG", quality=92)
    print("Converti :", os.path.basename(jpg_path), f"({os.path.getsize(jpg_path)} octets)")
