# lstat

`lstat` is a cross-platform terminal system monitor (TUI) inspired by Windows Task Manager, built with Rust and `ratatui`.

It runs on **Linux** and **Windows**, giving you a fast, keyboard-driven view of processes, CPU, memory, disks, network interfaces, and system sensors.

[![Release](https://img.shields.io/github/v/release/badwoozie/lstat)](https://github.com/badwoozie/lstat/releases/latest)
[![Release Build](https://github.com/badwoozie/lstat/actions/workflows/release.yml/badge.svg)](https://github.com/badwoozie/lstat/actions/workflows/release.yml)

![Processes tab](assets/processes.jpeg)
![Performance tab](assets/performance.jpeg)

## Features

- **5 Task Manager-style tabs** (`1`–`5`, `Tab` / `BackTab`):
  1. **Processes** — live process list (PID, name, CPU%, memory, user, state, command)
  2. **Performance** — CPU, memory, disk, and network overview with live sparkline graphs
  3. **Disks** — storage devices, model, type, capacity, filesystem, mount point, and read/write throughput
  4. **Network** — Wi-Fi/Ethernet interfaces, adapter/chip details (when available), MAC, link speed, live rates, and totals
  5. **System** — hostname, OS, kernel, uptime, and temperature sensors
- **Process management**:
  - Sort by CPU / Memory / PID / Name (`←`/`→` or `h`/`l` for column, `s` for direction)
  - Live search/filter (`/`) by name, PID, command, or user (case-insensitive)
  - Terminate (`x` or `F9`) or force kill (`K`) the selected process with a `y/N` confirmation prompt
  - Selection stays locked onto the same PID across refreshes and re-sorts
- **Temperature highlights**: CPU/SoC temperatures turn yellow above `70°C` and red above `85°C`
- **Built-in help**: press `?` or `F1` anytime

---

## Install

### Windows (PowerShell, recommended)

```powershell
irm https://raw.githubusercontent.com/badwoozie/lstat/main/scripts/install.ps1 | iex
```

This downloads the latest release, installs `lstat.exe` to `%LOCALAPPDATA%\lstat\bin`, and adds it to your user `PATH` (open a new terminal afterward and run `lstat`).

**Manual Windows ZIP:**
Download `lstat-windows-x86_64.zip` from [Releases](https://github.com/badwoozie/lstat/releases/latest), extract `lstat.exe`, and run it from Windows Terminal or PowerShell.
> **Note:** Because the binary is not code-signed, Windows SmartScreen may show a warning on first launch (*More info → Run anyway*).

### Linux (quick install script)

```bash
curl -fsSL https://raw.githubusercontent.com/badwoozie/lstat/main/scripts/install.sh | bash
```

Installs the latest binary to `/usr/local/bin/lstat` (prompts for `sudo` only if needed).

### Linux (APT / `.deb` — Ubuntu 22.04+, Debian 12+, Linux Mint 21+)

**Option A — APT repository (receives updates via `apt upgrade`):**

```bash
echo "deb [trusted=yes] https://badwoozie.github.io/lstat/apt stable main" | sudo tee /etc/apt/sources.list.d/lstat.list
sudo apt update
sudo apt install lstat
```

**Option B — One-command `.deb` installer:**

```bash
curl -fsSL https://raw.githubusercontent.com/badwoozie/lstat/main/scripts/install-deb.sh | bash
```

Or download the `.deb` package from [Releases](https://github.com/badwoozie/lstat/releases/latest) and install it:

```bash
sudo apt install ./lstat_<version>-1_amd64.deb
```

### Linux (manual `.tar.gz`)

```bash
curl -fLO https://github.com/badwoozie/lstat/releases/latest/download/lstat-linux-x86_64.tar.gz
mkdir -p /tmp/lstat-pkg && tar -xzf lstat-linux-x86_64.tar.gz -C /tmp/lstat-pkg
sudo install -m 0755 /tmp/lstat-pkg/lstat /usr/local/bin/lstat
rm -rf /tmp/lstat-pkg lstat-linux-x86_64.tar.gz
```

### Build from source (all platforms / ARM64)

Requires the Rust toolchain (`cargo`, `rustc`) from [rustup.rs](https://rustup.rs):

```bash
git clone https://github.com/badwoozie/lstat.git
cd lstat
cargo build --release
```

Run `./target/release/lstat` (Linux) or `.\target\release\lstat.exe` (Windows).

---

## Update & Uninstall

### Update
- **APT (Linux):** `sudo apt update && sudo apt upgrade`
- **Install script (Linux / Windows):** Re-run the same `curl` or `irm` install command above to overwrite with the latest release.

### Uninstall
- **APT (Linux):**
  ```bash
  sudo apt remove lstat
  sudo rm -f /etc/apt/sources.list.d/lstat.list
  ```
- **Manual / script install (Linux):** `sudo rm -f /usr/local/bin/lstat`
- **Windows (PowerShell):** Remove `%LOCALAPPDATA%\lstat` (and optionally remove `%LOCALAPPDATA%\lstat\bin` from your user `PATH`).

---

## Usage

```bash
lstat                    # start with defaults (1000ms refresh, Processes tab)
lstat --interval 500     # refresh every 500ms
lstat --tab 2            # start on Performance tab
lstat --tab network      # start on Network tab
lstat --help             # show CLI options
```

Options:
- `-i, --interval <MS>`: refresh interval in milliseconds (default: `1000`, minimum: `100`)
- `-t, --tab <1-5|name>`: initial tab (`1-5` or `processes|performance|disks|network|system`)

## Keyboard Controls

| Key | Action |
| --- | --- |
| `1`–`5`, `Tab`, `BackTab` | Switch tabs |
| `↑` / `↓` or `j` / `k` | Move selection |
| `PgUp` / `PgDn` / `Home` / `End` | Fast navigation |
| `←` / `→` or `h` / `l` | Change sort column (Processes) / switch tabs (other tabs) |
| `s` | Toggle sort direction (Processes) |
| `/` | Filter processes by name, PID, command, or user |
| `Enter` | Apply filter and continue browsing |
| `Esc` | Clear filter (while typing) / close modal / quit |
| `x` or `F9` | Terminate selected process (with confirmation) |
| `K` | Force kill selected process (with confirmation) |
| `F5` | Refresh immediately |
| `?` or `F1` | Toggle help modal |
| `q` or `Ctrl+C` | Quit |

---

## Platform Notes

- **Linux:** Reads detailed hardware metrics (NVMe/SSD/HDD/eMMC/SD/Flash disk types, disk read/write rates, network chip/driver info, and thermal sensors) directly from the kernel when exposed.
- **Windows:** Uses native system APIs for CPU, memory, disks, networks, and processes. Some hardware-specific fields (such as disk I/O throughput, Wi-Fi chip names, or motherboard/CPU temperature sensors) may show `0` or `N/A` depending on driver/permission support.
- **Safety:** Terminating a process is destructive; `lstat` always asks for confirmation (`y/N`) before sending a termination signal.

## License

MIT — see [LICENSE](LICENSE).
