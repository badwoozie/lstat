param(
  [string]$InstallDir = "$env:LOCALAPPDATA\lstat\bin",
  [string]$Repo = "badwoozie/lstat"
)
$ErrorActionPreference = "Stop"
$asset = "lstat-windows-x86_64.zip"
$url = "https://github.com/$Repo/releases/latest/download/$asset"
$tmp = Join-Path $env:TEMP ("lstat-install-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$zip = Join-Path $tmp $asset
Write-Host "Downloading $url"
Invoke-WebRequest -Uri $url -OutFile $zip
Expand-Archive -Path $zip -DestinationPath $tmp -Force
$exe = Get-ChildItem -Path $tmp -Recurse -Filter "lstat.exe" | Select-Object -First 1
if (-not $exe) { throw "lstat.exe not found in archive" }
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Copy-Item $exe.FullName (Join-Path $InstallDir "lstat.exe") -Force
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($userPath -notlike "*$InstallDir*") {
  [Environment]::SetEnvironmentVariable("Path", ($userPath.TrimEnd(';') + ";" + $InstallDir), "User")
  Write-Host "Added to user PATH: $InstallDir (restart terminal)"
}
Write-Host "Installed: $InstallDir\lstat.exe"
& (Join-Path $InstallDir "lstat.exe") --version