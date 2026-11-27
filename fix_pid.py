# -*- coding: utf-8 -*-
path = r"C:\GAIA-TV\gaia-native\apply_glass_folders_and_build.ps1"
with open(path, "r", encoding="utf-8") as f:
    code = f.read()

target = "$pidVal = (adb -s $Tv shell pidof $Pkg).Trim()"
replacement = '$pidRaw = adb -s $Tv shell pidof $Pkg; $pidVal = if ($null -ne $pidRaw) { $pidRaw.ToString().Trim() } else { "ACTIF" }'

if target in code:
    code = code.replace(target, replacement, 1)
    with open(path, "w", encoding="utf-8") as f:
        f.write(code)
    print("Fixed pidVal line")
else:
    print("Target not found")
