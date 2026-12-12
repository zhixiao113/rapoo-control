$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$version = (Get-Content -LiteralPath (Join-Path $repo 'package.json') -Raw | ConvertFrom-Json).version
$installer = Join-Path $repo "artifacts\publish-v$version\RapooControl-Setup-Fixture.exe"
$build = Get-Content -LiteralPath (Join-Path $repo "artifacts\publish-v$version\installer-fixture-build.json") -Raw | ConvertFrom-Json
if ($build.fixture -ne $true -or $build.version -ne $version -or $build.sha256 -ne (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash.ToLowerInvariant() -or (Get-Item -LiteralPath $installer).VersionInfo.ProductName -ne 'Rapoo Control Installer Fixture') {
  throw 'Refusing to execute an installer without matching fixture metadata, SHA256 and ProductName'
}
$registry = 'HKCU:\Software\RapooControl-InstallFixture'
$uninstallRegistry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\RapooControl-InstallFixture'
if ((Test-Path -LiteralPath $registry) -or (Test-Path -LiteralPath $uninstallRegistry)) { throw 'Fixture registry already exists; inspect it before running another test' }
$testRoot = Join-Path $repo ('artifacts\installer-smoke-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
$installRoot = Join-Path $testRoot '程序入口 with spaces'
New-Item -ItemType Directory -Path $installRoot -Force | Out-Null
$sentinel = Join-Path $installRoot 'keep-user-file.txt'
[IO.File]::WriteAllText($sentinel, 'user data must survive uninstall')
$expected = (Get-FileHash -LiteralPath (Join-Path $repo 'artifacts\release\RapooControl.exe') -Algorithm SHA256).Hash
foreach ($round in 1..2) {
  $setup = Start-Process -FilePath $installer -ArgumentList @('/S', "/D=$installRoot") -WindowStyle Hidden -PassThru
  if (!$setup.WaitForExit(30000)) { throw "Owned fixture installer $($setup.Id) timed out" }
  $setup.Refresh()
  if ($setup.ExitCode -ne 0) { throw "Fixture installation failed: $($setup.ExitCode)" }
  if ((Get-FileHash -LiteralPath (Join-Path $installRoot 'RapooControl.exe') -Algorithm SHA256).Hash -ne $expected) { throw 'Installed payload hash mismatch' }
  if ((Get-ItemProperty -LiteralPath $registry).InstallDir -ne $installRoot) { throw 'Incorrect registered install directory' }
  if ((Get-ItemProperty -LiteralPath $uninstallRegistry).DisplayVersion -ne $version) { throw 'Incorrect uninstall version' }
  $shell = New-Object -ComObject WScript.Shell
  $link = $shell.CreateShortcut((Join-Path $installRoot 'Rapoo Control.lnk'))
  if ($link.TargetPath -ne (Join-Path $installRoot 'RapooControl.exe')) { throw 'Shortcut target mismatch' }
  [Runtime.InteropServices.Marshal]::FinalReleaseComObject($link) | Out-Null
  [Runtime.InteropServices.Marshal]::FinalReleaseComObject($shell) | Out-Null
}
$movedRoot = Join-Path $testRoot '自选磁盘 New location'
# An invalid target must not change the existing registered installation.
$occupiedRoot = Join-Path $testRoot 'occupied'
New-Item -ItemType Directory -Path $occupiedRoot | Out-Null
[IO.File]::WriteAllText((Join-Path $occupiedRoot 'RapooControl.exe'), 'unrelated executable')
$occupied = Start-Process -FilePath $installer -ArgumentList @('/S', "/D=$occupiedRoot") -WindowStyle Hidden -PassThru
if (!$occupied.WaitForExit(15000)) { throw 'Occupied directory check timed out' }
$occupied.Refresh()
if ($occupied.ExitCode -ne 6 -or (Get-ItemProperty -LiteralPath $registry).InstallDir -ne $installRoot -or [IO.File]::ReadAllText((Join-Path $occupiedRoot 'RapooControl.exe')) -ne 'unrelated executable') { throw 'Occupied target was not rejected safely' }
# Hold the old uninstaller open to force a migration error after its EXE moves.
$lockedUninstall = [IO.File]::Open((Join-Path $installRoot 'Uninstall.exe'), 'Open', 'Read', 'Read')
try {
  $failedMove = Start-Process -FilePath $installer -ArgumentList @('/S', "/D=$movedRoot") -WindowStyle Hidden -PassThru
  if (!$failedMove.WaitForExit(15000)) { throw 'Migration failure check timed out' }
  $failedMove.Refresh()
  if ($failedMove.ExitCode -ne 5 -or (Get-ItemProperty -LiteralPath $registry).InstallDir -ne $installRoot -or (Get-FileHash -LiteralPath (Join-Path $installRoot 'RapooControl.exe') -Algorithm SHA256).Hash -ne $expected) { throw 'Failed migration did not restore the original installation' }
} finally { $lockedUninstall.Dispose() }
if (Test-Path -LiteralPath (Join-Path $movedRoot 'RapooControl.exe')) { throw 'Failed migration left an active target executable' }
# Force an entry-point commit error after file replacement and registry writes.
$lockedLinkPath = Join-Path $movedRoot 'Rapoo Control.lnk'
Copy-Item -LiteralPath (Join-Path $installRoot 'Rapoo Control.lnk') -Destination $lockedLinkPath
$lockedLinkHash = (Get-FileHash -LiteralPath $lockedLinkPath -Algorithm SHA256).Hash
$lockedLink = [IO.File]::Open($lockedLinkPath, 'Open', 'Read', 'Read')
try {
  $failedEntry = Start-Process -FilePath $installer -ArgumentList @('/S', "/D=$movedRoot") -WindowStyle Hidden -PassThru
  if (!$failedEntry.WaitForExit(15000)) { throw 'Entry-point failure check timed out' }
  $failedEntry.Refresh()
  if ($failedEntry.ExitCode -ne 5 -or (Get-ItemProperty -LiteralPath $registry).InstallDir -ne $installRoot -or (Get-ItemProperty -LiteralPath $uninstallRegistry).InstallLocation -ne $installRoot -or (Get-FileHash -LiteralPath (Join-Path $installRoot 'RapooControl.exe') -Algorithm SHA256).Hash -ne $expected -or (Get-FileHash -LiteralPath $lockedLinkPath -Algorithm SHA256).Hash -ne $lockedLinkHash) { throw 'Entry-point failure did not restore binaries, registration and original shortcut' }
} finally { $lockedLink.Dispose() }
if ((Test-Path -LiteralPath (Join-Path $movedRoot 'RapooControl.exe')) -or (Test-Path -LiteralPath (Join-Path $movedRoot 'Uninstall.exe'))) { throw 'Failed entry-point commit left active program files' }
$moved = Start-Process -FilePath $installer -ArgumentList @('/S', "/D=$movedRoot") -WindowStyle Hidden -PassThru
if (!$moved.WaitForExit(15000)) { throw 'Custom directory migration timed out' }
$moved.Refresh()
if ($moved.ExitCode -ne 0 -or (Get-ItemProperty -LiteralPath $registry).InstallDir -ne $movedRoot -or (Get-FileHash -LiteralPath (Join-Path $movedRoot 'RapooControl.exe') -Algorithm SHA256).Hash -ne $expected) { throw 'Custom directory migration failed' }
if ((Test-Path -LiteralPath (Join-Path $installRoot 'RapooControl.exe')) -or (Test-Path -LiteralPath (Join-Path $installRoot 'Uninstall.exe')) -or [IO.File]::ReadAllText($sentinel) -ne 'user data must survive uninstall') { throw 'Migration failed to retire owned files or preserve unrelated data' }
$previousRoot = $installRoot
$installRoot = $movedRoot
# Without /D, reinstall must use the registered custom path, not C: default.
$repeat = Start-Process -FilePath $installer -ArgumentList '/S' -WindowStyle Hidden -PassThru
if (!$repeat.WaitForExit(15000)) { throw 'Registered custom path reinstall timed out' }
$repeat.Refresh()
if ($repeat.ExitCode -ne 0 -or (Get-ItemProperty -LiteralPath $registry).InstallDir -ne $installRoot) { throw 'Reinstall did not retain custom directory' }
$newerScript = Join-Path $testRoot 'newer-fixture.nsi'
$newerExe = Join-Path $testRoot 'newer-fixture.exe'
$newerCode = @"
Unicode true
OutFile "$newerExe"
RequestExecutionLevel user
VIProductVersion "99.0.0.0"
VIAddVersionKey "ProductName" "Rapoo Version Resource Fixture"
VIAddVersionKey "FileDescription" "Isolated version resource fixture"
VIAddVersionKey "FileVersion" "99.0.0"
VIAddVersionKey "LegalCopyright" ""
Section
SectionEnd
"@
[IO.File]::WriteAllText($newerScript, $newerCode, [Text.UTF8Encoding]::new($false))
& (Join-Path $repo 'artifacts\installer-tools\nsis-3.11\makensis.exe') /V2 /WX /INPUTCHARSET UTF8 $newerScript
if ($LASTEXITCODE -ne 0) { throw 'Could not compile version resource fixture' }
# Version-resource readers may briefly retain a read-only image mapping. Move
# the owned fixture aside instead of overwriting an existing mapped PE file.
Move-Item -LiteralPath (Join-Path $installRoot 'RapooControl.exe') -Destination (Join-Path $testRoot 'original-installation.exe')
Copy-Item -LiteralPath $newerExe -Destination (Join-Path $installRoot 'RapooControl.exe')
$newerHash = (Get-FileHash -LiteralPath (Join-Path $installRoot 'RapooControl.exe') -Algorithm SHA256).Hash
$downgrade = Start-Process -FilePath $installer -ArgumentList @('/S', "/D=$installRoot") -WindowStyle Hidden -PassThru
if (!$downgrade.WaitForExit(15000)) { throw 'Fixture downgrade check timed out' }
$downgrade.Refresh()
if ($downgrade.ExitCode -ne 3 -or (Get-FileHash -LiteralPath (Join-Path $installRoot 'RapooControl.exe') -Algorithm SHA256).Hash -ne $newerHash) { throw 'Installer did not block downgrade' }
$downgradeMove = Start-Process -FilePath $installer -ArgumentList @('/S', "/D=$(Join-Path $testRoot 'downgrade-move')") -WindowStyle Hidden -PassThru
if (!$downgradeMove.WaitForExit(15000)) { throw 'Migration downgrade check timed out' }
$downgradeMove.Refresh()
if ($downgradeMove.ExitCode -ne 3 -or (Get-ItemProperty -LiteralPath $registry).InstallDir -ne $installRoot) { throw 'Moving directory bypassed downgrade protection' }
$uninstaller = Start-Process -FilePath (Join-Path $installRoot 'Uninstall.exe') -ArgumentList '/S' -WindowStyle Hidden -PassThru
if (!$uninstaller.WaitForExit(15000)) { throw "Owned fixture uninstaller $($uninstaller.Id) timed out" }
$deadline = [DateTime]::UtcNow.AddSeconds(20)
while ((Test-Path -LiteralPath $registry) -and [DateTime]::UtcNow -lt $deadline) { Start-Sleep -Milliseconds 100 }
if ((Test-Path -LiteralPath $registry) -or (Test-Path -LiteralPath $uninstallRegistry)) { throw 'Fixture uninstall registry was not removed' }
if (Test-Path -LiteralPath (Join-Path $installRoot 'RapooControl.exe')) { throw 'Fixture payload remains after uninstall' }
if ([IO.File]::ReadAllText($sentinel) -ne 'user data must survive uninstall') { throw 'Uninstall removed unrelated user data' }
$report = @{ ok=$true; version=$version; installRoot=$installRoot; previousRoot=$previousRoot; checks=@('fresh install','same-version reinstall','Unicode/spaced directory','exact payload hash','shortcut target','occupied target rejected','failed migration rollback','entry-point commit rollback','custom directory migration','old owned files retired','unrelated old files retained','registered custom path reuse','downgrade blocked','downgrade blocked across directories','uninstall registry','uninstall preserves unrelated files'); productionModified=$false }
$report | ConvertTo-Json -Depth 4 | Set-Content -Encoding utf8 -LiteralPath (Join-Path $repo 'artifacts\installer-smoke.json')
$report | ConvertTo-Json -Compress
