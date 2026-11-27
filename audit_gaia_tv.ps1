#Requires -Version 5.1
param(
    [string]$Tv  = "192.168.2.16:5555",
    [string]$Pkg = "org.gaiatv.gaia"
)

adb connect $Tv | Out-Null
Write-Host "================ AUDIT GAIA-TV OS ($Tv) ================" -ForegroundColor Cyan

$pidVal = (adb -s $Tv shell pidof $Pkg).Trim()
Write-Host ("1. Processus actif     : " + $(if ($pidVal) { "OK (PID $pidVal)" } else { "ARRETE" })) -ForegroundColor $(if ($pidVal) { "Green" } else { "Red" })

Write-Host "2. Empreinte RAM (<35M):" -ForegroundColor Cyan
adb -s $Tv shell dumpsys meminfo $Pkg | Select-String "TOTAL PSS|Native Heap"

$tempRaw = (adb -s $Tv shell "cat /sys/class/thermal/thermal_zone0/temp 2>/dev/null").Trim()
Write-Host "3. Température SoC     : $tempRaw (milli-°C)" -ForegroundColor Cyan

$acc = (adb -s $Tv shell settings get secure enabled_accessibility_services).Trim()
Write-Host "4. Service HOME        : $acc" -ForegroundColor Cyan

Write-Host "5. Quota Flash (11 Go) & Données Live :" -ForegroundColor Cyan
adb -s $Tv shell "du -sh /sdcard/Android/data/$Pkg/files 2>/dev/null"
adb -s $Tv shell "run-as $Pkg ls -lh files/weather_live.txt files/calendar_live.txt files/app_icons_atlas.rgba 2>/dev/null"

Write-Host "6. Derniers logs GAIA / GLSL / FATAL :" -ForegroundColor Cyan
adb -s $Tv logcat -d | Select-String "GAIA|GLSL|FATAL|AndroidRuntime" | Select-Object -Last 20
