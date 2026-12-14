param(
    [string]$TvIp = "192.168.2.16",
    [int]$Port = 8080,
    [string]$AdbSerial = "192.168.2.16:5555",
    [switch]$FullMetrics
)

[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$ErrorActionPreference = "Stop"
$Base = "http://${TvIp}:${Port}"
$Passed = 0

function Assert-True([bool]$Cond, [string]$Msg) {
    if (-not $Cond) {
        throw "ECHEC SMOKE TEST: $Msg"
    }
    $script:Passed++
    Write-Host "[OK] $Msg" -ForegroundColor Green
}

function Send-RawHttp([string]$RawRequest, [int]$ReadLines = 1) {
    $client = New-Object System.Net.Sockets.TcpClient($TvIp, $Port)
    $client.ReceiveTimeout = 4000
    $client.SendTimeout = 4000
    try {
        $stream = $client.GetStream()
        $bytes = [System.Text.Encoding]::ASCII.GetBytes($RawRequest)
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush()
        $ms = New-Object System.IO.MemoryStream
        $buf = New-Object byte[] 8192
        while ($true) {
            $n = $stream.Read($buf, 0, $buf.Length)
            if ($n -le 0) { break }
            $ms.Write($buf, 0, $n)
        }
        return [System.Text.Encoding]::UTF8.GetString($ms.ToArray())
    } finally {
        $client.Close()
    }
}

Write-Host "=== GAIA-TV OS Smoke Test (:8080 Routeur Type, Lot 9) sur $Base ===" -ForegroundColor Cyan

# 1. Routes lecture seule + presence ACAO: *
foreach ($path in @("/api/status", "/api/health", "/api/telemetry", "/api/airplay/status", "/api/raop/status", "/api/screensaver/photos", "/api/i18n?lang=en", "/api/diag/bundle", "/api/subtitles/status")) {
    $raw = Send-RawHttp "GET $path HTTP/1.1`r`nHost: ${TvIp}:${Port}`r`nConnection: close`r`n`r`n"
    Assert-True ($raw.StartsWith("HTTP/1.1 200 OK")) "GET $path -> 200 OK"
    Assert-True ($raw -match "(?i)Access-Control-Allow-Origin:\s*\*") "GET $path expose ACAO: *"
}

# Pages HTML & PWA
foreach ($page in @("/", "/gamepad", "/diag", "/studio", "/manifest.webmanifest")) {
    $raw = Send-RawHttp "GET $page HTTP/1.1`r`nHost: ${TvIp}:${Port}`r`nConnection: close`r`n`r`n"
    Assert-True ($raw.StartsWith("HTTP/1.1 200 OK")) "GET $page -> 200 OK"
}

# 2. Route inconnue -> 404 JSON (plus de fallback HTML 55 Ko)
$notFound = Send-RawHttp "GET /api/route_inexistante HTTP/1.1`r`nHost: ${TvIp}:${Port}`r`nConnection: close`r`n`r`n"
Assert-True ($notFound.StartsWith("HTTP/1.1 404 Not Found")) "Route inconnue -> 404 Not Found JSON"

# 3. Route mutante -> 200 JSON SANS Access-Control-Allow-Origin: * (Lot 9.3)
$mut = Send-RawHttp "GET /api/queue/clear HTTP/1.1`r`nHost: ${TvIp}:${Port}`r`nConnection: close`r`n`r`n"
Assert-True ($mut.StartsWith("HTTP/1.1 200 OK")) "GET /api/queue/clear -> 200 OK"
Assert-True (-not ($mut -match "(?i)Access-Control-Allow-Origin")) "Route mutante /api/queue/clear n'expose PAS ACAO: *"

# 4. Navigation D-Pad typee -> reponse JSON legere (< 512 octets) au lieu de la page HTML complete
$nav = Send-RawHttp "GET /nav/home HTTP/1.1`r`nHost: ${TvIp}:${Port}`r`nConnection: close`r`n`r`n"
Assert-True ($nav.StartsWith("HTTP/1.1 200 OK") -and $nav.Length -lt 512 -and $nav.Contains('"ok":true')) "GET /nav/home -> JSON compact (<512o)"

# 5. Garde Origin cross-site sur route mutante -> 403 Forbidden (Lot 9.4)
$evil = Send-RawHttp "POST /api/handoff HTTP/1.1`r`nHost: ${TvIp}:${Port}`r`nOrigin: https://evil.example`r`nContent-Length: 2`r`nConnection: close`r`n`r`n{}"
Assert-True ($evil.StartsWith("HTTP/1.1 403 Forbidden")) "POST cross-site Origin -> 403 Forbidden"

# 6. Auth guards : GET /api/pin -> 405, POST /api/auth/logout -> 200 sans ACAO
$pin405 = Send-RawHttp "GET /api/pin HTTP/1.1`r`nHost: ${TvIp}:${Port}`r`nConnection: close`r`n`r`n"
Assert-True ($pin405.StartsWith("HTTP/1.1 405 Method Not Allowed")) "GET /api/pin -> 405 Method Not Allowed"

$logout = Send-RawHttp "POST /api/auth/logout HTTP/1.1`r`nHost: ${TvIp}:${Port}`r`nContent-Length: 0`r`nConnection: close`r`n`r`n"
Assert-True ($logout.StartsWith("HTTP/1.1 200 OK") -and -not ($logout -match "(?i)Access-Control-Allow-Origin")) "POST /api/auth/logout -> 200 sans ACAO"

# 7. POST binaire /api/drop avec octets non-UTF8 + chaine 'GET /nav/left' dans en-tete et corps (Lots 9.1 & 9.2)
$png1x1 = [Convert]::FromBase64String("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC")
$trailer = [System.Text.Encoding]::ASCII.GetBytes("`r`nGET /nav/left HTTP/1.1`r`n")
$payload = New-Object byte[] ($png1x1.Length + $trailer.Length)
[Array]::Copy($png1x1, 0, $payload, 0, $png1x1.Length)
[Array]::Copy($trailer, 0, $payload, $png1x1.Length, $trailer.Length)

$hdr = "POST /api/drop?name=lot9_smoke.png HTTP/1.1`r`nHost: ${TvIp}:${Port}`r`nX-Note: GET /nav/left`r`nContent-Type: image/png`r`nContent-Length: $($payload.Length)`r`nConnection: close`r`n`r`n"
$hdrBytes = [System.Text.Encoding]::ASCII.GetBytes($hdr)

$dropClient = New-Object System.Net.Sockets.TcpClient($TvIp, $Port)
$dropClient.ReceiveTimeout = 5000
try {
    $ds = $dropClient.GetStream()
    # Envoi volontairement fragmente en 2 segments TCP (en-tete puis corps binaire)
    $ds.Write($hdrBytes, 0, $hdrBytes.Length)
    $ds.Flush()
    Start-Sleep -Milliseconds 25
    $ds.Write($payload, 0, $payload.Length)
    $ds.Flush()
    $ms = New-Object System.IO.MemoryStream
    $buf = New-Object byte[] 4096
    while ($true) {
        $n = $ds.Read($buf, 0, $buf.Length)
        if ($n -le 0) { break }
        $ms.Write($buf, 0, $n)
    }
    $dropResp = [System.Text.Encoding]::UTF8.GetString($ms.ToArray())
} finally {
    $dropClient.Close()
}
Assert-True ($dropResp.StartsWith("HTTP/1.1 200 OK") -and $dropResp.Contains('"ok":true') -and $dropResp.Contains('"kind":"Image"') -and -not ($dropResp -match "(?i)Access-Control-Allow-Origin")) "POST /api/drop fragmente binaire + anti-hijack -> 200 OK Image (sans ACAO)"

# 8. 3 clients SSE simultanes sur GET /api/events servis par 1 seul thread gaia-sse (Lot 9.8)
$sseClients = @()
$sseReaders = @()
try {
    for ($i = 0; $i -lt 3; $i++) {
        $c = New-Object System.Net.Sockets.TcpClient($TvIp, $Port)
        $c.ReceiveTimeout = 4500
        $st = $c.GetStream()
        $reqBytes = [System.Text.Encoding]::ASCII.GetBytes("GET /api/events HTTP/1.1`r`nHost: ${TvIp}:${Port}`r`nAccept: text/event-stream`r`n`r`n")
        $st.Write($reqBytes, 0, $reqBytes.Length)
        $st.Flush()
        $sseClients += $c
        $sseReaders += (New-Object System.IO.StreamReader($st, [System.Text.Encoding]::UTF8))
    }

    for ($i = 0; $i -lt 3; $i++) {
        $gotData = $false
        for ($lineIdx = 0; $lineIdx -lt 12; $lineIdx++) {
            $line = $sseReaders[$i].ReadLine()
            if ($null -eq $line) { break }
            if ($line.StartsWith("data: {")) {
                $gotData = $true
                break
            }
        }
        Assert-True $gotData "Client SSE #$($i + 1) recoit un evenement live 'data: {...}'"
    }

    # Verification ADB optionnelle des threads nommes dans /proc/<pid>/task/*/comm
    $adbExe = "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe"
    if (Test-Path $adbExe) {
        $comms = & $adbExe -s $AdbSerial shell "cat /proc/`$(pidof org.gaiatv.gaia)/task/*/comm 2>/dev/null"
        if ($LASTEXITCODE -eq 0 -and $comms) {
            $lines = @($comms -split "`r?`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne "" })
            $sseCount = @($lines | Where-Object { $_ -eq "gaia-sse" }).Count
            $httpCount = @($lines | Where-Object { $_ -like "gaia-http-*" -and $_ -ne "gaia-http-accep" }).Count
            $airplayCount = @($lines | Where-Object { $_ -like "gaia-airplay-*" -and $_ -ne "gaia-airplay-ac" }).Count
            Assert-True ($sseCount -eq 1) "Diffuseur SSE unique : gaia-sse = $sseCount thread pour 3 clients connectes"
            Assert-True ($httpCount -eq 6) "Pool HTTP fixe : gaia-http-0..5 = $httpCount workers"
            Assert-True ($airplayCount -eq 4) "Pool AirPlay fixe : gaia-airplay-0..3 = $airplayCount workers"
        }
        & $adbExe -s $AdbSerial shell "rm -f /sdcard/Pictures/GAIA/lot9_smoke.png" | Out-Null
    }
} finally {
    foreach ($c in $sseClients) {
        try { $c.Close() } catch {}
    }
}

if ($FullMetrics -and $AdbSerial) {
    Write-Host "=== Metriques Lot 12.8 : PSS median (3 releves) + Latence D-Pad + Diurne ===" -ForegroundColor Cyan
    $topLine = (& adb -s $AdbSerial shell dumpsys activity activities 2>$null | Select-String -Pattern "topResumedActivity" | Select-Object -First 1)
    Assert-True ($topLine -match "org\.gaiatv\.gaia") "GAIA au premier plan pour mesure PSS"

    $pssSamples = @()
    for ($k = 1; $k -le 3; $k++) {
        $memOut = & adb -s $AdbSerial shell "dumpsys meminfo org.gaiatv.gaia" 2>$null
        $pssLine = $memOut | Select-String -Pattern "TOTAL PSS:" | Select-Object -First 1
        if ($pssLine -and ($pssLine.Line -match "TOTAL PSS:\s+(\d+)")) {
            $pssSamples += [int]$Matches[1]
        }
        if ($k -lt 3) { Start-Sleep -Seconds 2 }
    }
    Assert-True ($pssSamples.Count -eq 3) "3 releves PSS collectes ($($pssSamples -join ', ') Ko)"
    $sortedPss = $pssSamples | Sort-Object
    $medianPss = $sortedPss[1]
    Assert-True ($medianPss -le 125000) "PSS median ($medianPss Ko, releves: $($pssSamples -join '/')) sous le seuil strict Lot 14.5 (<= 125000 Ko)"

    # 2. Latence D-Pad (5 appuis /nav/right + retour /nav/left + injection ADB keyevent 22/21)
    $dpadLatMs = @()
    for ($k = 1; $k -le 5; $k++) {
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $r = Send-RawHttp "GET /nav/right HTTP/1.1`r`nHost: ${TvIp}:${Port}`r`nConnection: close`r`n`r`n"
        $sw.Stop()
        if ($r -match "200 OK") { $dpadLatMs += $sw.ElapsedMilliseconds }
    }
    for ($k = 1; $k -le 5; $k++) {
        $null = Send-RawHttp "GET /nav/left HTTP/1.1`r`nHost: ${TvIp}:${Port}`r`nConnection: close`r`n`r`n"
    }
    & adb -s $AdbSerial shell input keyevent 22 2>$null | Out-Null
    & adb -s $AdbSerial shell input keyevent 21 2>$null | Out-Null
    $avgDpad = if ($dpadLatMs.Count -gt 0) { [math]::Round(($dpadLatMs | Measure-Object -Average).Average, 1) } else { 999.0 }
    Assert-True ($dpadLatMs.Count -eq 5 -and $avgDpad -lt 25.0) "Latence D-Pad (5 appuis) = $avgDpad ms ($($dpadLatMs -join '/') ms, seuil strict Lot 14.5 < 25 ms)"

    # 3. Controle diurne / theme actif (/api/health)
    $healthBody = (Invoke-WebRequest -UseBasicParsing "$Base/api/health" -TimeoutSec 4).Content
    Assert-True ($healthBody -match '"ok":true' -and $healthBody -match '"ktx_dir":true') "Diurne /api/health sain (ktx_dir=true) : $healthBody"
}

Write-Host "=== SMOKE TEST SUCCES : $Passed verifications passees sur $Base ===" -ForegroundColor Green
