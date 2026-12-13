# DroidNest one-line installer
# Usage (PowerShell):  irm https://droidnest.us.ci/install.ps1 | iex
# Downloads the latest DroidNest release from GitHub, verifies SHA-256
# against the digests published by GitHub, installs to
# %USERPROFILE%\DroidNest, creates a desktop shortcut and launches it.
# Uninstall ApkStart first - it conflicts with DroidNest.

$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo = 'sayyidlan/DroidNest'
$InstallDir = Join-Path $env:USERPROFILE 'DroidNest'

function Write-Step($msg) { Write-Host "==> $msg" -ForegroundColor Cyan }

function Get-ReleaseAsset($assets, $names) {
    foreach ($name in $names) {
        $hit = $assets | Where-Object { $_.name -eq $name } | Select-Object -First 1
        if ($hit) { return $hit }
    }
    return $null
}

function Save-Asset($asset, $dest) {
    $url = $asset.browser_download_url
    $sizeMB = [math]::Round($asset.size / 1MB, 1)
    Write-Step "Downloading $($asset.name) ($sizeMB MB)"
    $tmp = "$dest.part"
    $curl = Get-Command curl.exe -ErrorAction SilentlyContinue
    if ($curl) {
        # curl.exe ships with Windows 10/11; -C - resumes a partial file.
        & curl.exe -L --fail --retry 3 -C - -o $tmp $url
        if ($LASTEXITCODE -ne 0) { throw "Download failed: $($asset.name)" }
    } else {
        $ProgressPreference = 'Continue'
        Invoke-WebRequest -Uri $url -OutFile $tmp -UseBasicParsing
    }
    if ((Get-Item $tmp).Length -ne $asset.size) {
        throw "Size mismatch for $($asset.name). Delete $tmp and run the installer again."
    }
    # Verify SHA-256 against the digest GitHub publishes for the asset.
    if ($asset.digest -and $asset.digest -like 'sha256:*') {
        Write-Step "Verifying SHA-256 of $($asset.name)"
        $expected = $asset.digest.Substring(7).ToLower()
        $actual = (Get-FileHash -Path $tmp -Algorithm SHA256).Hash.ToLower()
        if ($actual -ne $expected) {
            Remove-Item $tmp -Force -ErrorAction SilentlyContinue
            throw "SHA-256 mismatch for $($asset.name). Download was corrupt; run the installer again."
        }
    }
    Move-Item $tmp $dest -Force
}

Write-Host ''
Write-Host 'DroidNest installer' -ForegroundColor Green
Write-Host 'Please uninstall ApkStart first if you have it - it conflicts with DroidNest.'
Write-Host ''

Write-Step 'Checking the latest release on GitHub'
$headers = @{ 'User-Agent' = 'DroidNest-Installer'; 'Accept' = 'application/vnd.github+json' }
$release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers $headers
Write-Host "    Latest release: $($release.tag_name)"

$appAsset = Get-ReleaseAsset $release.assets @('DroidNest.exe', 'DroidNest-win64.zip', 'WinDroid.exe', 'WinDroid-rust-win64.zip')
$runtimeAsset = Get-ReleaseAsset $release.assets @('runtime.zip')
if (-not $appAsset) { throw 'No DroidNest.exe (or WinDroid.exe) found in the latest release.' }
if (-not $runtimeAsset) {
    # The runtime package is unchanged since v1.0.0 and is not
    # re-uploaded to every release; fall back to that asset.
    Write-Step 'No runtime.zip in the latest release, using the v1.0.0 runtime package'
    $fallback = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/tags/v1.0.0" -Headers $headers
    $runtimeAsset = Get-ReleaseAsset $fallback.assets @('runtime.zip')
}
if (-not $runtimeAsset) { throw 'No runtime.zip found in the latest or v1.0.0 release.' }

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Write-Step "Installing to $InstallDir"

$exePath = Join-Path $InstallDir 'DroidNest.exe'
if ($appAsset.name -like '*.zip') {
    $zipPath = Join-Path $InstallDir $appAsset.name
    Save-Asset $appAsset $zipPath
    Expand-Archive -Path $zipPath -DestinationPath $InstallDir -Force
    if (-not (Test-Path $exePath)) {
        $found = Get-ChildItem $InstallDir -Recurse -Include 'DroidNest.exe','WinDroid.exe' | Select-Object -First 1
        if (-not $found) { throw 'DroidNest.exe not found after extracting the zip.' }
        $exePath = $found.FullName
    }
} else {
    Save-Asset $appAsset $exePath
}

# runtime.zip goes next to DroidNest.exe; the app unpacks it on first run.
# Skip the 1.36 GB download if a verified copy is already there.
$runtimePath = Join-Path (Split-Path $exePath) 'runtime.zip'
$needRuntime = $true
if ((Test-Path $runtimePath) -and (Get-Item $runtimePath).Length -eq $runtimeAsset.size) {
    if ($runtimeAsset.digest -and $runtimeAsset.digest -like 'sha256:*') {
        $actual = (Get-FileHash -Path $runtimePath -Algorithm SHA256).Hash.ToLower()
        if ($actual -eq $runtimeAsset.digest.Substring(7).ToLower()) { $needRuntime = $false }
    } else { $needRuntime = $false }
}
if ($needRuntime) {
    Save-Asset $runtimeAsset $runtimePath
} else {
    Write-Step 'runtime.zip already present and verified, skipping download'
}

Write-Step 'Creating desktop shortcut'
$desktop = [Environment]::GetFolderPath('Desktop')
$shortcutPath = Join-Path $desktop 'DroidNest.lnk'
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = $exePath
$shortcut.WorkingDirectory = Split-Path $exePath
$shortcut.Description = 'DroidNest - Android with Play Store and root'
$shortcut.Save()

Write-Host ''
Write-Host "DroidNest $($release.tag_name) installed to $InstallDir" -ForegroundColor Green
Write-Step 'Launching DroidNest'
Start-Process -FilePath $exePath -WorkingDirectory (Split-Path $exePath)
