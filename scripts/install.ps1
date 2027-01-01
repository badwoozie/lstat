param(
  [string]$InstallDir = "$env:LOCALAPPDATA\lstat\bin",
  [string]$Repo = "badwoozie/lstat"
)
$ErrorActionPreference = "Stop"
$asset = "lstat-windows-x86_64.zip"
$url = "https://github.com/$Repo/releases/latest/download/$asset"
$tmp = Join-Path $env:TEMP ("lstat-install-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null

try {
  $zip = Join-Path $tmp $asset
  Write-Host "Downloading $url"
  $oldProgress = $ProgressPreference
  $ProgressPreference = "SilentlyContinue"
  try {
    Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing
  } finally {
    $ProgressPreference = $oldProgress
  }

  Expand-Archive -Path $zip -DestinationPath $tmp -Force
  $exe = Get-ChildItem -Path $tmp -Recurse -Filter "lstat.exe" | Select-Object -First 1
  if (-not $exe) { throw "lstat.exe not found in archive" }

  New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
  Copy-Item $exe.FullName (Join-Path $InstallDir "lstat.exe") -Force

  $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
  $entries = @()
  if ($userPath) { $entries = $userPath -split ';' }
  if ($entries -notcontains $InstallDir) {
    $newPath = (($entries | Where-Object { $_ }) + $InstallDir) -join ';'
    [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
    Write-Host "Added to user PATH: $InstallDir (open a new terminal to use 'lstat' from PATH)"
  }

  Write-Host "Installed: $InstallDir\lstat.exe"
  & (Join-Path $InstallDir "lstat.exe") --version
} finally {
  Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
