# -*- coding: utf-8 -*-
import re

with open(r"C:\GAIA-TV\gaia-native\update_polish_renderer.py", "r", encoding="utf-8") as f:
    pol_code = f.read()

# Extract NEW_GLASS_FRAG and NEW_MODAL_FN
frag_match = re.search(r'NEW_GLASS_FRAG = r\'\'\'(.*?)\'\'\'', pol_code, re.DOTALL)
modal_match = re.search(r'NEW_MODAL_FN = r\'\'\'(.*?)\'\'\'', pol_code, re.DOTALL)

new_frag = frag_match.group(1).strip()
new_modal = modal_match.group(1).strip()

ps1_path = r"C:\GAIA-TV\gaia-native\apply_glass_folders_and_build.ps1"
with open(ps1_path, "r", encoding="utf-8") as f:
    ps1 = f.read()

# Replace $newGlassFrag
ps1 = re.sub(r'\$newGlassFrag = @\'\s*pub const GLASS_CARD_FRAG.*?\s*\'@', f"$newGlassFrag = @'\n{new_frag}\n'@", ps1, flags=re.DOTALL)

# Replace $folderModalFn
ps1 = re.sub(r'\$folderModalFn = @\'\s*/// Rendu en GRANDE TUILE.*?\s*\'@', f"$folderModalFn = @'\n\n{new_modal}\n'@", ps1, flags=re.DOTALL)

with open(ps1_path, "w", encoding="utf-8") as f:
    f.write(ps1)

print("[OK] apply_glass_folders_and_build.ps1 updated with new glass frag and batched modal.")
