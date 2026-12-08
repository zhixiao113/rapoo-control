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
Copy-Item -LiteralPath $newerExe -Destination (Join-Path $installRoot 'RapooControl.exe')
$newerHash = (Get-FileHash -LiteralPath (Join-Path $installRoot 'RapooControl.exe') -Algorithm SHA256).Hash
$downgrade = Start-Process -FilePath $installer -ArgumentList @('/S', "/D=$installRoot") -WindowStyle Hidden -PassThru
if (!$downgrade.WaitForExit(15000)) { throw 'Fixture downgrade check timed out' }
$downgrade.Refresh()
if ($downgrade.ExitCode -ne 3 -or (Get-FileHash -LiteralPath (Join-Path $installRoot 'RapooControl.exe') -Algorithm SHA256).Hash -ne $newerHash) { throw 'Installer did not block downgrade' }
$uninstaller = Start-Process -FilePath (Join-Path $installRoot 'Uninstall.exe') -ArgumentList '/S' -WindowStyle Hidden -PassThru
if (!$uninstaller.WaitForExit(15000)) { throw "Owned fixture uninstaller $($uninstaller.Id) timed out" }
$deadline = [DateTime]::UtcNow.AddSeconds(20)
while ((Test-Path -LiteralPath $registry) -and [DateTime]::UtcNow -lt $deadline) { Start-Sleep -Milliseconds 100 }
if ((Test-Path -LiteralPath $registry) -or (Test-Path -LiteralPath $uninstallRegistry)) { throw 'Fixture uninstall registry was not removed' }
if (Test-Path -LiteralPath (Join-Path $installRoot 'RapooControl.exe')) { throw 'Fixture payload remains after uninstall' }
if ([IO.File]::ReadAllText($sentinel) -ne 'user data must survive uninstall') { throw 'Uninstall removed unrelated user data' }
$report = @{ ok=$true; version=$version; installRoot=$installRoot; checks=@('fresh install','same-version reinstall','Unicode/spaced directory','exact payload hash','shortcut target','downgrade blocked','uninstall registry','uninstall preserves unrelated files'); productionModified=$false }
$report | ConvertTo-Json -Depth 4 | Set-Content -Encoding utf8 -LiteralPath (Join-Path $repo 'artifacts\installer-smoke.json')
$report | ConvertTo-Json -Compress
