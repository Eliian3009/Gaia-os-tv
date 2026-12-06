from PIL import Image
img = Image.open(r"C:\GAIA-TV\gaia-native\tv_home_new.png")
img.thumbnail((960, 540))
img.save(r"C:\Users\sangoku\.gemini\antigravity\brain\b8543a5c-aa72-46e8-ad38-2ab6befdbabd\tv_home_new_thumb.png")
print("Home thumbnail saved!")
