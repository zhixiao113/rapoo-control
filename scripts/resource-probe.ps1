param(
  [string]$Executable = 'src-tauri/target/debug/rapoo-control.exe',
  [string]$Report = 'artifacts/resource-probe.json',
  [switch]$Soak
)
$ErrorActionPreference = 'Stop'
$probeExe = (Resolve-Path -LiteralPath $Executable).Path
$probeMarker = 'RAPOO_RESOURCE_PROBE_DEBUG_ONLY_V1'
if (![Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($probeExe)).Contains($probeMarker)) {
  throw 'Executable has no debug-only resource probe marker. Refusing to launch a production build.'
}
$probeArguments = if ($Soak) { @('--resource-probe', '--resource-probe-soak') } else { @('--resource-probe') }
$probeProcess = Start-Process -FilePath $probeExe -ArgumentList $probeArguments -WorkingDirectory (Get-Location).Path -WindowStyle Hidden -PassThru
$probeId = $probeProcess.Id
$probeFolder = Join-Path 'artifacts' "resource-probe-$probeId"
$probeClock = [Diagnostics.Stopwatch]::StartNew()
$probeSamples = @()
$probeTimeout = if ($Soak) { 440 } else { 160 }
while (!$probeProcess.HasExited -and $probeClock.Elapsed.TotalSeconds -lt $probeTimeout) {
  $probeRows = @(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'")
  $probeIds = @($probeId)
  for ($probeDepth=0; $probeDepth -lt 8; $probeDepth++) {
    $probeChildren = @($probeRows | Where-Object { $probeIds -contains [int]$_.ParentProcessId -and $probeIds -notcontains [int]$_.ProcessId } | ForEach-Object { [int]$_.ProcessId })
    if ($probeChildren.Count -eq 0) { break }
    $probeIds = @($probeIds + $probeChildren | Select-Object -Unique)
  }
  $probeItems = @(Get-Process -Id $probeIds -ErrorAction SilentlyContinue | ForEach-Object { [pscustomobject]@{id=$_.Id;workingSet=$_.WorkingSet64;privateBytes=$_.PrivateMemorySize64;cpuSeconds=$_.TotalProcessorTime.TotalSeconds;handles=$_.HandleCount;threads=$_.Threads.Count} })
  $probePhasePath = Join-Path $probeFolder 'phase.txt'
  $probePhase = if (Test-Path -LiteralPath $probePhasePath) { [IO.File]::ReadAllText((Join-Path (Get-Location).Path $probePhasePath)) } else { 'starting' }
  $probeSamples += [pscustomobject]@{seconds=$probeClock.Elapsed.TotalSeconds;phase=$probePhase;processes=$probeItems}
  $probeSamples | ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8 -LiteralPath "$Report.samples.json"
  Start-Sleep -Seconds 1
  $probeProcess.Refresh()
}
if (!$probeProcess.HasExited) { throw "Probe $probeId timed out; inspect this isolated process only" }
$probeResult = Get-Content -LiteralPath (Join-Path $probeFolder 'result.json') -Raw | ConvertFrom-Json
if ($probeResult.marker -ne $probeMarker) { throw 'Unexpected probe result marker' }
$probeSummary = @($probeSamples | Group-Object phase | ForEach-Object {
  $probeGroup = $_.Group
  $probeStable = $probeGroup[-1]
  [pscustomobject]@{ phase=$_.Name;lastSeconds=$probeStable.seconds;processCount=$probeStable.processes.Count;rootPrivate=($probeStable.processes | Where-Object id -eq $probeId).privateBytes;totalPrivate=($probeStable.processes | Measure-Object privateBytes -Sum).Sum;totalWorkingSet=($probeStable.processes | Measure-Object workingSet -Sum).Sum;handles=($probeStable.processes | Where-Object id -eq $probeId).handles }
})
[pscustomobject]@{pid=$probeId;exitCode=$probeProcess.ExitCode;result=$probeResult;summary=$probeSummary;samples=$probeSamples} | ConvertTo-Json -Depth 8 | Set-Content -Encoding utf8 -LiteralPath $Report
$probeSummary | ConvertTo-Json
if (!$probeResult.ok) { throw 'Resource probe failed' }
