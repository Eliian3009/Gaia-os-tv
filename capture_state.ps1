param([string]$OutputBase = "gaia_radial_live")

$Tv = "192.168.2.16:5555"
$Dir = "C:\Users\sangoku\.gemini\antigravity\brain\b8543a5c-aa72-46e8-ad38-2ab6befdbabd"
$LocalPng = Join-Path $Dir "$OutputBase.png"
$LocalJpg = Join-Path $Dir "$OutputBase`_preview.jpg"

adb -s $Tv shell screencap -p /sdcard/snap.png
adb -s $Tv pull /sdcard/snap.png $LocalPng | Out-Null
adb -s $Tv shell rm /sdcard/snap.png

Add-Type -AssemblyName System.Drawing
$bmp = [System.Drawing.Bitmap]::FromFile($LocalPng)
$codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.FormatDescription -eq "JPEG" }
$params = New-Object System.Drawing.Imaging.EncoderParameters(1)
$params.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter([System.Drawing.Imaging.Encoder]::Quality, [long]80)
$bmp.Save($LocalJpg, $codec, $params)
$bmp.Dispose()
Write-Host "Captured $OutputBase`: JPG size = " (Get-Item $LocalJpg).Length "bytes"
