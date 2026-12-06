$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
$debugExe = Join-Path $repoRoot 'src-tauri\target\debug\rapoo-control.exe'
$testRoot = Join-Path $repoRoot ('artifacts\update-install-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Path $testRoot -Force | Out-Null
$reports = @()
foreach ($caseName in @('success', 'startup-failure')) {
    $caseRoot = Join-Path $testRoot $caseName
    $cacheRoot = Join-Path $caseRoot 'updates'
    New-Item -ItemType Directory -Path $cacheRoot -Force | Out-Null
    $target = Join-Path $caseRoot 'RapooControl.exe'
    Copy-Item -LiteralPath $debugExe -Destination $target
    $env:RAPOO_UPDATE_TEST_ROOT = $cacheRoot
    $env:RAPOO_UPDATE_FIXTURE = '1'
    if ($caseName -eq 'startup-failure') { $env:RAPOO_UPDATE_FAIL_START = '1' }
    else { Remove-Item Env:RAPOO_UPDATE_FAIL_START -ErrorAction SilentlyContinue }
    $originalHash = (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash.ToLowerInvariant()
    $parentProcess = Start-Process -FilePath $target -ArgumentList '--update-fixture-parent' -WindowStyle Hidden -PassThru
    if (-not $parentProcess.WaitForExit(15000)) { Stop-Process -Id $parentProcess.Id; throw 'Owned fixture parent timed out' }
    if ($parentProcess.ExitCode -ne 0) { throw 'Fixture preparation failed' }
    $fixture = Get-Content -LiteralPath (Join-Path $cacheRoot 'fixture.json') -Raw -Encoding utf8 | ConvertFrom-Json
    $resultPath = Join-Path $fixture.folder 'result.json'
    $deadline = (Get-Date).AddSeconds(40)
    while (-not (Test-Path -LiteralPath $resultPath)) {
        if ((Get-Date) -ge $deadline) { throw 'Owned fixture helper timed out' }
        Start-Sleep -Milliseconds 100
    }
    $result = Get-Content -LiteralPath $resultPath -Raw -Encoding utf8 | ConvertFrom-Json
    $installedHash = (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($caseName -eq 'success') {
        if (-not $result.ok -or $installedHash -ne $fixture.after) { throw 'Successful replacement did not match the verified package' }
    } else {
        if ($result.ok -or $installedHash -ne $originalHash) { throw 'Failed startup did not restore the original client' }
    }
    $reports += [pscustomobject]@{case=$caseName;ok=$true;expectedOutcome=$result.ok;original=$originalHash;installed=$installedHash;message=$result.message}
}
Remove-Item Env:RAPOO_UPDATE_TEST_ROOT,Env:RAPOO_UPDATE_FIXTURE,Env:RAPOO_UPDATE_FAIL_START -ErrorAction SilentlyContinue
$reportPath = Join-Path $repoRoot 'artifacts\update-install-results.json'
$reports | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $reportPath -Encoding utf8
$reports | ConvertTo-Json -Compress
