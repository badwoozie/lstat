# lstat

`lstat` is a cross-platform terminal system monitor (TUI) inspired by Windows Task Manager, built with Rust + `ratatui`.

It supports **Linux** and **Windows** with platform-specific data collection backends while keeping the UI/platform model shared.

[![Release](https://img.shields.io/github/v/release/badwoozie/lstat)](https://github.com/badwoozie/lstat/releases/latest)
[![Release Build](https://github.com/badwoozie/lstat/actions/workflows/release.yml/badge.svg)](https://github.com/badwoozie/lstat/actions/workflows/release.yml)

## Hızlı Kurulum (TR)

**Linux (`curl`):**
```bash
curl -fsSL https://raw.githubusercontent.com/badwoozie/lstat/main/scripts/install.sh | bash
```

**Linux (`sudo apt install`):**
```bash
echo "deb [trusted=yes] https://badwoozie.github.io/lstat/apt stable main" | sudo tee /etc/apt/sources.list.d/lstat.list
sudo apt update && sudo apt install lstat
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/badwoozie/lstat/main/scripts/install.ps1 | iex
```

![screenshot 1](foto1.jpeg)
![screenshot 2](foto2.jpeg)

## Features

- **Task Manager-style tabs** (`1-5`, `Tab` / `BackTab`):
  1. **Processes** - live process list (PID, name, CPU%, memory, user, state, command)
  2. **Performance** - CPU, memory, disk, and network details with live graphs
  3. **Disks** - disk/SSD devices, model, type, capacity, read/write rates
  4. **Network** - Wi-Fi/Ethernet interfaces, adapter/chip name (when available), speed, rates, totals
  5. **System** - host/OS/kernel/uptime and temperature sensors
- **Processes**
  - sort by CPU / Memory / PID / Name (`←/→` column, `s` direction)
  - live filter/search (`/`) by name, PID, command, or user (case-insensitive)
  - terminate selected process (`x` or `F9`) with confirmation (`y/N`)
  - selection stays on the same PID across refreshes/resorts
- **CPU / Performance**: total usage graph, per-core bars, per-core temps (when exposed), package/chip temp, model/cores/frequency
- **Memory**: used/available/free/total/buffers/cached/swap
- **Disks/SSD**: model, size, filesystem, mount, usage, read/write throughput
- **Network**: interface type, MAC, state, speed, up/down rates, totals
- **Temperature warnings**: CPU/SoC temps show yellow above `70°C` and red above `85°C`
- **Help modal**: `?` or `F1`
- **CLI options**: configurable refresh interval and startup tab

## Install

### Linux (curl, recommended)

```bash
curl -fsSL https://raw.githubusercontent.com/badwoozie/lstat/main/scripts/install.sh | bash
```

Installs the latest release binary to `/usr/local/bin/lstat` (uses `sudo` only if needed).

### Linux (sudo apt install)

**Option A - APT repository (auto-updates with new releases):**

Debian / Ubuntu x86_64 (Ubuntu 22.04+, glibc >= 2.35):

```bash
echo "deb [trusted=yes] https://badwoozie.github.io/lstat/apt stable main" | sudo tee /etc/apt/sources.list.d/lstat.list
sudo apt update
sudo apt install lstat
```

**Option B - One-command `.deb` download + `sudo apt install`:**

```bash
curl -fsSL https://raw.githubusercontent.com/badwoozie/lstat/main/scripts/install-deb.sh | bash
```

Or manual `.deb` download from [Releases](https://github.com/badwoozie/lstat/releases/latest):

```bash
curl -fLO https://github.com/badwoozie/lstat/releases/latest/download/lstat_0.1.1-1_amd64.deb
sudo apt install ./lstat_0.1.1-1_amd64.deb
```

> Prebuilt Linux binaries and `.deb` packages are built on `ubuntu-22.04` (glibc >= 2.35), so they run on Ubuntu 22.04/24.04+, Debian 12+, Linux Mint 21+, etc. On older distros use `cargo install --git https://github.com/badwoozie/lstat.git` or build from source.

### Linux (manual binary)

```bash
curl -fLO https://github.com/badwoozie/lstat/releases/latest/download/lstat-linux-x86_64.tar.gz
tar -xzf lstat-linux-x86_64.tar.gz
sudo install -m 0755 lstat /usr/local/bin/lstat
```

### Windows (PowerShell)

```powershell
irm https://raw.githubusercontent.com/badwoozie/lstat/main/scripts/install.ps1 | iex
```

Or download `lstat-windows-x86_64.zip` from [Releases](https://github.com/badwoozie/lstat/releases/latest), extract `lstat.exe`, and run it.

### Build from source

Prerequisites: Rust toolchain (`cargo`, `rustc`) from https://rustup.rs

```bash
git clone https://github.com/badwoozie/lstat.git
cd lstat
cargo build --release
```

Run:
- Linux: `./target/release/lstat`
- Windows (PowerShell): `.\target\release\lstat.exe`

> Windows GNU toolchain note (`x86_64-pc-windows-gnu`): you may need MinGW-w64 (`dlltool.exe`) in `PATH`. Example (MSYS2 UCRT64): install `mingw-w64-ucrt-x86_64-toolchain` and add `C:\msys64\ucrt64\bin` to `PATH`.

## Usage

```bash
lstat --help
lstat --interval 500
lstat --tab 2
lstat --tab performance
lstat -i 1000 -t processes
```

Options:
- `-i, --interval <MS>`: refresh interval in milliseconds (default: `1000`, min: `100`)
- `-t, --tab <1-5|name>`: start tab (`1-5` or `processes|performance|disks|network|system`)

## Controls

- `1`..`5` or `Tab` / `BackTab`: switch tabs
- `↑`/`↓` or `j`/`k`: move selection
- `PgUp` / `PgDn` / `Home` / `End`: fast navigation
- `←`/`→`: change sort column (Processes) / switch tabs (other tabs)
- `s`: toggle sort direction (Processes)
- `/`: start process filter (Processes)
- `Enter`: apply filter and keep browsing
- `Esc`: clear filter while editing / close modals / quit (normal mode)
- `x` or `F9`: terminate selected process (confirmation required)
- `F5`: refresh now
- `?` or `F1`: toggle help
- `q` or `Ctrl+C`: quit

## Platform Notes

### Linux (detailed)
- Uses `/proc` and `/sys` plus `sysinfo` for enrichment.
- Disk type detection includes NVMe/SSD/HDD/eMMC/SD/Flash where exposed by the kernel.
- Reads chip names / adapter details / thermal sensors from sysfs/hwmon/thermal zones when available.
- Process termination uses POSIX signals via `sysinfo` (`TERM`, fallback/force behavior as available).

### Windows
- Uses `sysinfo` for cross-platform metrics (CPU, memory, processes, disks, networks, temperatures where available).
- Some Linux-only fields are not exposed the same way on Windows (e.g. `/proc` disk I/O rates, sysfs Wi-Fi chip/driver names). `lstat` shows safe defaults (`-`, empty, or `0`) instead of crashing.
- Process termination uses `sysinfo` process kill (TerminateProcess semantics on Windows).
- Some sensors/counters may require elevated permissions or may not be exposed by hardware/driver.

## Safety Notes

- Process termination is destructive. `lstat` always asks for confirmation before killing a process.
- Killing system processes may destabilize your OS/session.

## Development

```bash
cargo check
cargo build --release
```

Project layout:
- `src/main.rs` - terminal/event loop, CLI args
- `src/app.rs` - app state, input handling, filtering/sorting
- `src/ui.rs` - ratatui rendering
- `src/types.rs` - shared data models
- `src/platform/mod.rs` - platform abstraction (`SystemProvider` + platform collector export)
- `src/platform/linux.rs` - Linux backend (`/proc` + `/sys` + `sysinfo`)
- `src/platform/windows.rs` - Windows backend (`sysinfo` + safe defaults)

## Packaging / Releases

- GitHub Actions workflow (`.github/workflows/release.yml`) builds and publishes everything automatically on version tags (`v*`):
  - Linux: `lstat-linux-x86_64.tar.gz` (plus versioned name), `lstat_*_amd64.deb`, `SHA256SUMS-linux.txt`
  - Windows: `lstat-windows-x86_64.zip` (plus versioned name), `SHA256SUMS-windows.txt`
  - APT repository on the `gh-pages` branch (`apt/`) is refreshed automatically for each new release.

## License

MIT (see `LICENSE`).