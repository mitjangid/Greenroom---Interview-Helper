# Measure cold start and idle memory against the TRD Section 9 budgets.
# Usage: powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/perf-check.ps1
param([string]$Exe = "target\release\greenroom.exe")

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root $Exe
if (-not (Test-Path $exe)) {
    throw "Build the release binary first: $exe"
}

$tmp = Join-Path $env:TEMP ("greenroom-perf-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $tmp | Out-Null
$localExe = Join-Path $tmp "greenroom.exe"
Copy-Item $exe $localExe

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$p = Start-Process -FilePath $localExe -PassThru
$log = Join-Path $tmp "data\logs\app.log"
$startupMs = $null
while ($sw.ElapsedMilliseconds -lt 10000) {
    if (Test-Path $log) {
        $text = Get-Content $log -Raw -ErrorAction SilentlyContinue
        if ($text -match "app start") {
            $startupMs = $sw.ElapsedMilliseconds
            break
        }
    }
    Start-Sleep -Milliseconds 20
}

Start-Sleep -Seconds 3
$proc = Get-Process -Id $p.Id -ErrorAction SilentlyContinue
$rssMb = $null
$cpu = $null
if ($proc) {
    $rssMb = [math]::Round($proc.WorkingSet64 / 1MB, 1)
    $cpu = [math]::Round($proc.CPU, 2)
    Stop-Process -Id $p.Id -Force
}
Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue

Write-Output "Cold start to app start log: $startupMs ms (budget < 2000 ms)"
Write-Output "Idle memory (RSS): $rssMb MB (budget < 150 MB)"
Write-Output "CPU seconds after 3 s: $cpu"

if ($null -eq $startupMs -or $startupMs -ge 2000) {
    Write-Output "FAIL: cold start budget"
    exit 1
}
if ($null -eq $rssMb -or $rssMb -ge 150) {
    Write-Output "FAIL: idle memory budget"
    exit 1
}
Write-Output "PASS: startup and idle memory budgets"
