# lstat

`lstat` is a Linux terminal system monitor (TUI) inspired by Windows Task Manager, built with Rust + `ratatui`.

## Features

- **Task Manager-style tabs** (switch with `1-5`, `Tab` / `BackTab`):
  1. **Processes** — live process list (PID, name, CPU%, memory, user, state, command)
  2. **Performance** — CPU, memory, disk, and network details with live graphs (CPU: filled line chart with grid and per-core gauges)
  3. **Disks** — block devices, model/chip name, type (SD Card / eMMC / SPI Flash / NVMe / SSD / HDD), capacity, read/write rates
  4. **Network** — Wi-Fi/Ethernet interfaces, adapter/chip name, driver, speed, rates, totals
  5. **System** — host/OS/kernel/uptime and temperature sensors
- **CPU**
  - total CPU usage history rendered as a filled line chart (Task Manager style) with 0-100% grid
  - per-core usage bars
  - per-core temperatures (when exposed by sensors)
  - CPU package/chip temperature
  - CPU model name, logical/physical core counts, frequency
- **Memory**: used/available/total/buffers/cached/swap
- **Disks/SSD**: device model, size, filesystem, mount, usage, read/write throughput. Media type is detected from sysfs (MMC type, `mtdblock`/SPI device path, NVMe naming, `queue/rotational`), so SD cards and the small on-board SPI flash of boards such as the Orange Pi Zero 2W are **not** reported as SSD/NVMe.
- **Network**: interface type (Wi-Fi/Ethernet/virtual), chip/adapter name, driver, MAC, link speed, up/down rates
- Colorful TUI with keyboard navigation

## Controls

- `1`..`5` or `Tab` / `BackTab`: switch tabs
- `↑`/`↓` or `j`/`k`: move selection in the active tab
- `←`/`→`: change sort column (Processes tab) / switch tabs (other tabs)
- `PgUp` / `PgDn` / `Home` / `End`: fast navigation
- `F5`: refresh now
- `q` or `Esc` or `Ctrl+C`: quit

## Build & Run (Linux)

```bash
# Install Rust if needed
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"

# Build
cargo build --release

# Run directly from the terminal
./target/release/lstat
# or
cargo run --release
```

After a package install (see below), simply run `lstat` in any terminal.

## Debian package (.deb) — `sudo apt install ...`

The repository is ready for [`cargo-deb`](https://github.com/kornelski/cargo-deb).
`maintainer` / `copyright` in `Cargo.toml` are already set to the author.

On the machine you are building on (e.g. the Orange Pi itself for an `arm64` package):

```bash
sudo apt update
sudo apt install -y build-essential curl pkg-config
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"

cargo install cargo-deb
git clone https://github.com/<your-user>/lstat.git
cd lstat
cargo deb

# Install the generated package
sudo apt install ./target/debian/lstat_0.1.0_arm64.deb   # aarch64 / Orange Pi
# sudo apt install ./target/debian/lstat_0.1.0_amd64.deb # x86_64 PC

# Run
lstat
```

> `cargo deb` needs a Linux environment (`dpkg-deb`, `ldd`). On Windows use WSL,
> build on the Orange Pi itself, or let the GitHub Actions workflow below do it.

Using a released .deb directly, without building:

```bash
sudo apt install ./lstat_0.1.0_arm64.deb
lstat
```

`cargo deb` chooses the package architecture from the Rust target. Add
`--target aarch64-unknown-linux-gnu` (or `--target x86_64-unknown-linux-gnu`)
to select it explicitly when the target toolchain is installed.

### GitHub release automation

`.github/workflows/release.yml` builds both `amd64` and `arm64` packages and
attaches them to a GitHub release. Publish by pushing a version tag:

```bash
git tag v0.1.0
git push origin v0.1.0
```

Users can then install with `sudo apt install ./lstat_0.1.0_arm64.deb`.
(The `ubuntu-24.04-arm` runner is free for public repositories; for a private
repo, use a self-hosted ARM runner or build the `arm64` package on the board.)

## Notes / Compatibility

- Designed for Linux (uses `/proc` and `/sys` for chip names, disk/network details, and temperature fallbacks). It should work on "any Linux" where these interfaces are available; some fields depend on kernel/driver exposure.
- Temperature and adapter chip names depend on what the kernel exposes (hwmon/thermal_zone/sysfs/udev database fields). If a sensor or name is not exposed, `lstat` shows the best available fallback (e.g. driver name).
- CPU usage is normalized across logical cores (100% = full machine), similar to Task Manager's overall CPU view.
- No root required for basic monitoring (some sensors may require permissions depending on the system).
