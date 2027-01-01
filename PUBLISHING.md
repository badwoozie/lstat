# GitHub Publish + Packaging Guide (lstat)

This guide is tailored for this project (`C:\Users\asus\Desktop\lstat`).

## 1) Prepare the repo locally

1. Initialize git (if not already):
```powershell
cd C:\Users\asus\Desktop\lstat
git init
git add .
git commit -m "Initial release: cross-platform lstat"
```

2. Create a GitHub repo (web UI or `gh` CLI), then add remote:
```powershell
git branch -M main
git remote add origin https://github.com/<YOUR_USER>/lstat.git
git push -u origin main
```

## 2) Build release binaries

### Windows (local machine)
```powershell
cd C:\Users\asus\Desktop\lstat
$env:Path = "C:\msys64\ucrt64\bin;$env:Path"   # only needed for GNU toolchain setup
cargo build --release
```
Output:
- `target\release\lstat.exe`

### Linux (on a Linux machine/CI runner)
```bash
cargo build --release
```
Output:
- `target/release/lstat`

## 3) Create release packages (manual)

Create a `dist/` folder and package per platform.

### Windows (portable zip)
```powershell
cd C:\Users\asus\Desktop\lstat
mkdir dist -Force
$ver = "v0.1.0"
$pkg = "dist\lstat-$ver-windows-x86_64"
mkdir $pkg -Force
copy .\target\release\lstat.exe $pkg\
copy .\README.md $pkg\
copy .\LICENSE $pkg\  # if present
Compress-Archive -Path "$pkg\*" -DestinationPath "dist\lstat-$ver-windows-x86_64.zip" -Force
```

### Linux (tar.gz)
```bash
cd /path/to/lstat
mkdir -p dist
ver="v0.1.0"
pkg="dist/lstat-$ver-linux-x86_64"
mkdir -p "$pkg"
cp target/release/lstat "$pkg/"
cp README.md "$pkg/"
[ -f LICENSE ] && cp LICENSE "$pkg/"
tar -C dist -czf "dist/lstat-$ver-linux-x86_64.tar.gz" "$(basename "$pkg")"
```

## 4) Generate checksums (recommended)

### Windows (PowerShell)
```powershell
cd C:\Users\asus\Desktop\lstat\dist
Get-FileHash .\lstat-v0.1.0-windows-x86_64.zip -Algorithm SHA256 |
  ForEach-Object { "$($_.Hash.ToLower())  $($_.Path | Split-Path -Leaf)" } |
  Tee-Object -FilePath .\SHA256SUMS.txt -Append
```

### Linux
```bash
cd dist
sha256sum lstat-v0.1.0-linux-x86_64.tar.gz >> SHA256SUMS.txt
```

## 5) Tag and publish GitHub Release

### Tag
```powershell
git tag v0.1.0
git push origin v0.1.0
```

### Create release (GitHub CLI)
```powershell
gh release create v0.1.0 `
  .\dist\lstat-v0.1.0-windows-x86_64.zip `
  .\dist\SHA256SUMS.txt `
  --title "lstat v0.1.0" `
  --notes "Cross-platform TUI system monitor (Windows + Linux)."
```

(Upload Linux asset from the Linux build machine/CI too, or create the release first and upload assets later.)

## 6) Recommended release checklist

- `cargo check` passes on Windows and Linux
- `cargo build --release` passes on target platforms
- Manual smoke test: `lstat --help`, `lstat --version`, run TUI, switch tabs, filter (`/`), help (`?`), kill-confirm modal (`x` then `n`)
- README updated (install/run/keys/CLI/platform notes)
- Version bumped in `Cargo.toml` before tagging
- Changelog/release notes written
- Checksums published

## 7) Windows installer/package options

### Option A: Portable ZIP (easiest, recommended first)
- Ship `lstat.exe` + `README.md` (+ `LICENSE`) in a zip.
- Users extract and run.
- Pros: zero installer complexity, no admin needed.

### Option B: Inno Setup installer (`.exe` setup)
Good for "Next/Next/Finish" installer and PATH option.

1. Install Inno Setup.
2. Create a script like `packaging/windows/lstat.iss`:
```iss
[Setup]
AppName=lstat
AppVersion=0.1.0
DefaultDirName={pf}\lstat
DefaultGroupName=lstat
OutputDir=dist
OutputBaseFilename=lstat-v0.1.0-windows-x86_64-setup
Compression=lzma
SolidCompression=yes

[Files]
Source: "target\release\lstat.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\lstat"; Filename: "{app}\lstat.exe"

[Registry]
; Optional PATH append (user must opt-in in a real installer UI; this is a simple example)
```
3. Build with Inno Setup Compiler (GUI) or `ISCC.exe`.

### Option C: winget (after release exists)
- Publish a stable GitHub Release asset first.
- Create a manifest in `microsoft/winget-pkgs` referencing the installer URL + SHA256.
- Good for `winget install <id>` distribution.

### Option D: MSIX (Microsoft Store / enterprise style)
- More work (signing/certificates/identity). Not necessary for this CLI/TUI early on.

## 8) Linux package options

- **Portable binary + tar.gz** (fastest)
- **`.deb`** via `cargo-deb`
- **`.rpm`** via `cargo-generate-rpm`
- **AUR** (Arch) / **Nix** / **Homebrew** tap (later)

Example (Debian package tool):
```bash
cargo install cargo-deb
cargo deb
```

## 9) Optional: GitHub Actions release automation (recommended)

Create `.github/workflows/release.yml` to build on tags (`v*`) for:
- `windows-latest` (x86_64)
- `ubuntu-latest` (x86_64)

Typical flow:
1. Trigger on tag push
2. Install Rust
3. `cargo build --release`
4. Package artifacts (`zip`/`tar.gz`)
5. Generate SHA256 sums
6. Upload to GitHub Release via `softprops/action-gh-release`

This avoids manual cross-machine packaging mistakes.

## 10) Suggested asset names

- `lstat-v0.1.0-windows-x86_64.zip`
- `lstat-v0.1.0-windows-x86_64-setup.exe` (if Inno Setup)
- `lstat-v0.1.0-linux-x86_64.tar.gz`
- `SHA256SUMS.txt`
