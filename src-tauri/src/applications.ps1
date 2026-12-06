$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$apps = @{}
$games = @{}
$warnings = [System.Collections.Generic.List[string]]::new()
$timer = [Diagnostics.Stopwatch]::StartNew()
Add-Type -AssemblyName System.Drawing
function Add-App([string]$name, [string]$target, [string]$source) {
    if (!$target -or $target.StartsWith('\\') -or [IO.Path]::GetExtension($target) -ine '.exe') { return }
    $exe = [IO.Path]::GetFileName($target).ToLowerInvariant()
    $identity = $target.ToLowerInvariant()
    if ($apps.ContainsKey($identity)) {
        if ($source -eq 'running') { $apps[$identity].running = $true; $apps[$identity].windowTitle = $name }
        return
    }
    $image = ''
    if ($apps.Count -lt 200 -and [IO.File]::Exists($target)) {
        $ico = $null; $bitmap = $null; $stream = $null
        try {
            $ico = [Drawing.Icon]::ExtractAssociatedIcon($target)
            $bitmap = $ico.ToBitmap()
            $stream = [IO.MemoryStream]::new()
            $bitmap.Save($stream, [Drawing.Imaging.ImageFormat]::Png)
            $image = 'data:image/png;base64,' + [Convert]::ToBase64String($stream.ToArray())
        } catch { $image = '' } finally {
            if ($stream) { $stream.Dispose() }; if ($bitmap) { $bitmap.Dispose() }; if ($ico) { $ico.Dispose() }
        }
    }
    $apps[$identity] = @{ name=$name; executable=$exe; path=$target; source=$source; icon=$image; running=($source -eq 'running'); windowTitle='' }
    if ($source -eq 'running') { $apps[$identity].windowTitle = $name }
}
$shell = New-Object -ComObject WScript.Shell
if (!$shell) { $warnings.Add('无法读取开始菜单，可手动选择 EXE。') }
$roots = @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('CommonPrograms'))
foreach ($root in $roots) {
    foreach ($link in (Get-ChildItem -LiteralPath $root -Filter '*.lnk' -Recurse -File | Select-Object -First 1500)) {
        if ($timer.Elapsed.TotalSeconds -gt 15) { break }
        $shortcut = $shell.CreateShortcut($link.FullName)
        # Browser web-app shortcuts share the browser EXE; use title rules for those.
        if ($shortcut.Arguments -match '--app(-id)?=') { continue }
        $target = [Environment]::ExpandEnvironmentVariables($shortcut.TargetPath)
        if ($target -and !$target.StartsWith('\\') -and [IO.File]::Exists($target)) { Add-App $link.BaseName $target 'installed' }
    }
}
if ($shell) { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($shell) }
foreach ($key in @('HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths', 'HKLM:\Software\Microsoft\Windows\CurrentVersion\App Paths', 'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths')) {
    foreach ($entry in (Get-ChildItem -LiteralPath $key | Select-Object -First 500)) {
        $target = [Environment]::ExpandEnvironmentVariables([string]$entry.GetValue('')).Trim('"')
        if (!$target -or $target.StartsWith('\\') -or ![IO.File]::Exists($target)) { continue }
        $name = [Diagnostics.FileVersionInfo]::GetVersionInfo($target).FileDescription
        if (!$name) { $name = [IO.Path]::GetFileNameWithoutExtension($target) }
        Add-App $name $target 'installed'
    }
}
foreach ($process in (Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and ![string]::IsNullOrWhiteSpace($_.MainWindowTitle) } | Select-Object -First 150)) {
    $target = $process.Path
    if (!$target) { continue }
    $name = $process.MainWindowTitle
    if (!$name) { $name = $process.ProcessName }
    Add-App $name $target 'running'
}
$steam = (Get-ItemProperty -LiteralPath 'HKCU:\Software\Valve\Steam').SteamPath
if (!$steam) { $steam = (Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\WOW6432Node\Valve\Steam').InstallPath }
if ($steam) {
    $libraries = [System.Collections.Generic.List[string]]::new()
    $libraries.Add($steam)
    $folders = Join-Path $steam 'steamapps\libraryfolders.vdf'
    if ([IO.File]::Exists($folders)) {
        $content = [IO.File]::ReadAllText($folders)
        foreach ($match in [regex]::Matches($content, '"path"\s+"([^"\r\n]+)"')) {
            $library = $match.Groups[1].Value.Replace('\\', '\')
            if (!$libraries.Contains($library)) { $libraries.Add($library) }
        }
    }
    foreach ($library in $libraries) {
        if ($library.StartsWith('\\')) { continue }
        $steamapps = Join-Path $library 'steamapps'
        foreach ($manifest in (Get-ChildItem -LiteralPath $steamapps -Filter 'appmanifest_*.acf' -File | Select-Object -First 1000)) {
            if ($manifest.Length -gt 1MB) { continue }
            $content = [IO.File]::ReadAllText($manifest.FullName)
            $name = [regex]::Match($content, '"name"\s+"([^"\r\n]+)"').Groups[1].Value
            $directory = [regex]::Match($content, '"installdir"\s+"([^"\r\n]+)"').Groups[1].Value
            if (!$name -or !$directory -or $directory.Contains('..') -or $directory.IndexOfAny([char[]]'\/:') -ge 0) { continue }
            $folder = Join-Path $steamapps ('common\' + $directory)
            if ([IO.Directory]::Exists($folder)) { $games[$folder] = @{name=$name; path=$folder} }
        }
    }
}
@{ applications=@($apps.Values | Sort-Object name); games=@($games.Values | Sort-Object name); warnings=@($warnings) } | ConvertTo-Json -Depth 4 -Compress
