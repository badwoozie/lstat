# lstat

`lstat` is a cross-platform terminal system monitor (TUI) inspired by Windows Task Manager, built with Rust + `ratatui`.

It supports **Linux** and **Windows** with platform-specific data collection backends while keeping the UI/platform model shared.

## Features

- **Task Manager-style tabs** (`1-5`, `Tab` / `BackTab`):
  1. **Processes** - live process list (PID, name, CPU%, memory, user, state, command)
  2. **Performance** - CPU, memory, disk, and network details with live graphs
  3. **Disks** - disk/SSD devices, model, type, capacity, read/write rates
  4. **Network** - Wi-Fi/Ethernet interfaces, adapter/chip name (when available), speed, rates, totals
  5. **System** - host/OS/kernel/uptime and temperature sensors
- **Processes**
  - sort by CPU / Memory / PID / Name (`←/→` to change column, `s` to toggle direction)
  - live filter/search (`/`) by name, PID, command, or user (case-insensitive)
  - terminate selected process (`x` or `F9`) with confirmation modal (`y/N`)
  - selection stays on the same PID across refreshes/resorts
- **CPU / Performance**
  - total CPU usage history graph
  - per-core usage bars
  - per-core temperatures (when exposed)
  - CPU package/chip temperature (when exposed)
  - CPU model, logical/physical core counts, frequency
- **Memory**: used/available/free/total/buffers/cached/swap
- **Disks/SSD**: model, size, filesystem, mount, usage, read/write throughput
- **Network**: interface type, MAC, state, speed, up/down rates, totals
- **Temperature warnings**: CPU/SoC temps show yellow above `70°C` and red above `85°C` (System + Performance)
- **Help modal**: press `?` or `F1`
- **CLI options**: configurable refresh interval and startup tab

## Controls

- `1`..`5` or `Tab` / `BackTab`: switch tabs
- `↑`/`↓` or `j`/`k`: move selection
- `PgUp` / `PgDn` / `Home` / `End`: fast navigation
- `←`/`→`: change sort column (Processes tab) / switch tabs (other tabs)
- `s`: toggle sort direction (Processes tab)
- `/`: start process filter (Processes tab)
- `Enter`: apply filter and keep browsing
- `Esc`: clear filter while editing / close modals / quit (normal mode)
- `x` or `F9`: terminate selected process (confirmation required)
- `F5`: refresh now
- `?` or `F1`: toggle help
- `q` or `Ctrl+C`: quit

## CLI

```bash
lstat --help
lstat --interval 500
lstat --tab 2
lstat --tab performance
lstat -i 1000 -t processes
```

Options:
- `-i, --interval <MS>`: refresh interval in milliseconds (default: `1000`, minimum enforced: `100`)
- `-t, --tab <1-5|name>`: start tab (`1-5` or `processes|performance|disks|network|system`)

## Build (from source)

### Prerequisites
- Rust toolchain (`cargo`, `rustc`) via https://rustup.rs

### Linux
```bash
cargo build --release
./target/release/lstat
```

### Windows (PowerShell)
```powershell
cargo build --release
.\target\release\lstat.exe
```

> Note: On Windows GNU toolchain (`x86_64-pc-windows-gnu`) you may need MinGW-w64 tools (including `dlltool.exe`) available in `PATH`.
> Example (MSYS2 UCRT64): install `mingw-w64-ucrt-x86_64-toolchain` and add `C:\msys64\ucrt64\bin` to `PATH`.

## Install / Run (prebuilt binary)

### Windows
1. Download `lstat.exe` (or packaged zip) from GitHub Releases.
2. Put it in a folder like `C:\Tools\lstat\`.
3. (Optional) Add that folder to your user `PATH`.
4. Run:
```powershell
lstat.exe
# or
.\lstat.exe --interval 500 --tab performance
```

### Linux
1. Download the Linux binary/archive from GitHub Releases.
2. Make it executable and run:
```bash
chmod +x ./lstat
./lstat
```
3. (Optional) install to PATH:
```bash
sudo install -m 0755 ./lstat /usr/local/bin/lstat
```

## Platform Notes

### Linux (preserved detailed behavior)
- Uses `/proc` and `/sys` plus `sysinfo` for enrichment.
- Disk type detection includes NVMe/SSD/HDD/eMMC/SD/Flash where exposed by the kernel.
- Reads chip names / adapter details / thermal sensors from sysfs/hwmon/thermal zones when available.
- Process termination uses POSIX signals via `sysinfo` (`TERM`, fallback/force behavior as available).

### Windows
- Uses `sysinfo` for cross-platform metrics (CPU, memory, processes, disks, networks, temperatures where available).
- Some Linux-only fields are not exposed the same way on Windows (e.g. `/proc` disk I/O rates, sysfs Wi-Fi chip/driver names). `lstat` shows safe defaults (`-`, empty, or `0`) instead of crashing.
- Process termination uses `sysinfo` process kill (TerminateProcess semantics on Windows).
- Some sensors/counters may require elevated permissions or may not be exposed by the hardware/driver.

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
