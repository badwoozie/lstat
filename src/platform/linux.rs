use crate::types::{CpuCore, CpuInfo, DiskInfo, MemoryInfo, NetInfo, NetKind, ProcessInfo, SystemInfo, TempKind, TempReading};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use sysinfo::{Components, Disks, Networks, Pid, ProcessRefreshKind, Signal, System, Users};

pub struct Collector {
    sys: System,
    networks: Networks,
    disks: Disks,
    components: Components,
    users: Users,
    last_net: HashMap<String, (u64, u64)>,
    last_disk: HashMap<String, (u64, u64)>,
    last_sample: Instant,
    pub net_rates: HashMap<String, (f64, f64)>,
    pub disk_rates: HashMap<String, (f64, f64)>,
}

impl Collector {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_memory();
        sys.refresh_cpu();
        // A second refresh after a short pause gives meaningful CPU usage.
        let networks = Networks::new_with_refreshed_list();
        let disks = Disks::new_with_refreshed_list();
        let components = Components::new_with_refreshed_list();
        let users = Users::new_with_refreshed_list();
        Self {
            sys,
            networks,
            disks,
            components,
            users,
            last_net: HashMap::new(),
            last_disk: HashMap::new(),
            last_sample: Instant::now(),
            net_rates: HashMap::new(),
            disk_rates: HashMap::new(),
        }
    }

    pub fn kill_process(&self, pid: u32, force: bool) -> Result<(), String> {
        let pid = Pid::from_u32(pid);
        if let Some(proc_) = self.sys.process(pid) {
            let signal = if force { Signal::Kill } else { Signal::Term };
            let ok = proc_.kill_with(signal).unwrap_or(false);
            if ok {
                Ok(())
            } else if !force {
                // fallback: try default kill
                if proc_.kill() { Ok(()) } else { Err("signal delivery failed".to_string()) }
            } else {
                if proc_.kill() { Ok(()) } else { Err("signal delivery failed".to_string()) }
            }
        } else {
            Err("process not found".to_string())
        }
    }

    pub fn refresh(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_sample).as_secs_f64().max(0.1);
        self.sys.refresh_memory();
        self.sys.refresh_cpu();
        self.networks.refresh();
        self.disks.refresh_list();
        self.disks.refresh();
        self.components.refresh_list();
        self.components.refresh();
        self.sys.refresh_processes_specifics(ProcessRefreshKind::everything());

        let mut new_net = HashMap::new();
        let mut net_rates = HashMap::new();
        for (name, data) in self.networks.iter() {
            let rx = data.total_received();
            let tx = data.total_transmitted();
            if let Some((prev_rx, prev_tx)) = self.last_net.get(name) {
                let rx_rate = (rx.saturating_sub(*prev_rx)) as f64 / dt;
                let tx_rate = (tx.saturating_sub(*prev_tx)) as f64 / dt;
                net_rates.insert(name.clone(), (rx_rate, tx_rate));
            } else {
                net_rates.insert(name.clone(), (0.0, 0.0));
            }
            new_net.insert(name.clone(), (rx, tx));
        }
        self.last_net = new_net;
        self.net_rates = net_rates;

        let diskstats = read_diskstats();
        let mut disk_rates = HashMap::new();
        for (name, (rbytes, wbytes)) in &diskstats {
            if let Some((pr, pw)) = self.last_disk.get(name) {
                let rr = (rbytes.saturating_sub(*pr)) as f64 / dt;
                let wr = (wbytes.saturating_sub(*pw)) as f64 / dt;
                disk_rates.insert(name.clone(), (rr, wr));
            } else {
                disk_rates.insert(name.clone(), (0.0, 0.0));
            }
        }
        self.last_disk = diskstats;
        self.disk_rates = disk_rates;
        self.last_sample = now;
    }

    pub fn cpu_info(&self) -> CpuInfo {
        let cpus = self.sys.cpus();
        let brand = cpus
            .first()
            .map(|c| c.brand().trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| read_cpu_brand_fallback());
        let per_core: Vec<CpuCore> = cpus
            .iter()
            .enumerate()
            .map(|(i, c)| CpuCore {
                id: i,
                usage: c.cpu_usage(),
                freq_mhz: {
                    let f = c.frequency();
                    if f > 0 { Some(f) } else { None }
                },
            })
            .collect();
        let total_usage = if per_core.is_empty() {
            0.0
        } else {
            per_core.iter().map(|c| c.usage).sum::<f32>() / per_core.len() as f32
        };
        let freq_mhz = per_core.iter().filter_map(|c| c.freq_mhz).max();
        CpuInfo {
            brand,
            physical_cores: self.sys.physical_core_count(),
            logical_cores: cpus.len(),
            total_usage,
            per_core,
            freq_mhz,
        }
    }

    pub fn memory_info(&self) -> MemoryInfo {
        let total = self.sys.total_memory() / 1024;
        let available = self.sys.available_memory() / 1024;
        let used = self.sys.used_memory() / 1024;
        let free = self.sys.free_memory() / 1024;
        let swap_total = self.sys.total_swap() / 1024;
        let swap_free = self.sys.free_swap() / 1024;
        let swap_used = swap_total.saturating_sub(swap_free);
        let (buffers, cached) = read_meminfo_buffers_cached();
        MemoryInfo {
            total_kib: total,
            available_kib: available,
            used_kib: used,
            free_kib: free,
            buffers_kib: buffers,
            cached_kib: cached,
            swap_total_kib: swap_total,
            swap_free_kib: swap_free,
            swap_used_kib: swap_used,
        }
    }

    pub fn temperatures(&self) -> Vec<TempReading> {
        let mut out: Vec<TempReading> = Vec::new();
        for c in self.components.list() {
            let label = c.label().to_string();
            let temp = c.temperature();
            let kind = classify_temp(&label);
            let max_c = c.max();
            let crit_c = c.critical();
            out.push(TempReading {
                label,
                celsius: temp,
                max_celsius: if max_c > 0.0 { Some(max_c) } else { None },
                crit_celsius: crit_c,
                sensor: "component".to_string(),
                kind,
            });
        }
        for t in read_hwmon_temps() {
            if !out.iter().any(|x| x.label == t.label && (x.celsius - t.celsius).abs() < 0.1) {
                out.push(t);
            }
        }
        for t in read_thermal_zone_temps() {
            if !out.iter().any(|x| x.label == t.label) {
                out.push(t);
            }
        }
        out.sort_by(|a, b| {
            fn rank(k: TempKind, label: &str) -> (u8, String) {
                let l = label.to_lowercase();
                let r = match k {
                    TempKind::Cpu => if l.contains("package") || l.contains("tctl") || l.contains("tdie") { 0 } else { 1 },
                    TempKind::Core => 2,
                    TempKind::Gpu => 3,
                    TempKind::Disk => 4,
                    TempKind::Other => 5,
                };
                (r, l)
            }
            rank(a.kind, &a.label).cmp(&rank(b.kind, &b.label))
        });
        out
    }

    pub fn disks(&self) -> Vec<DiskInfo> {
        let mut out = Vec::new();
        let rates = &self.disk_rates;
        let stats = read_diskstats();
        let mut seen: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
        for d in self.disks.list() {
            let mount = d.mount_point().to_string_lossy().to_string();
            let fs_type = d.file_system().to_string_lossy().to_string();
            let total = d.total_space();
            let avail = d.available_space();
            let used = total.saturating_sub(avail);
            let name_os = d.name().to_string_lossy().to_string();
            let dev_short = name_os
                .rsplit('/')
                .next()
                .unwrap_or(&name_os)
                .trim_start_matches("mapper/")
                .to_string();
            let base = base_block_device(&dev_short);
            let key = (base.clone(), mount.clone());
            if !seen.insert(key) {
                continue;
            }
            let (read_bytes, write_bytes) = stats.get(&base).cloned().unwrap_or((0, 0));
            let (rr, wr) = rates.get(&base).cloned().unwrap_or((0.0, 0.0));
            let (model, rotational, size_bytes) = read_block_device_info(&base);
            let kind_label = disk_kind_label(rotational, &base, &model);
            out.push(DiskInfo {
                name: if base.is_empty() { dev_short.clone() } else { base.clone() },
                model,
                size_bytes,
                rotational,
                kind_label,
                fs_type,
                mount_point: mount,
                total_bytes: total,
                used_bytes: used,
                read_bytes,
                write_bytes,
                read_rate_bps: rr,
                write_rate_bps: wr,
            });
        }

        if let Ok(entries) = fs::read_dir("/sys/block") {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("fd") {
                    continue;
                }
                if out.iter().any(|d| d.name == name) {
                    continue;
                }
                let (model, rotational, size_bytes) = read_block_device_info(&name);
                let (read_bytes, write_bytes) = stats.get(&name).cloned().unwrap_or((0, 0));
                let (rr, wr) = rates.get(&name).cloned().unwrap_or((0.0, 0.0));
                out.push(DiskInfo {
                    name: name.clone(),
                    model: model.clone(),
                    size_bytes,
                    rotational,
                    kind_label: disk_kind_label(rotational, &name, &model),
                    fs_type: String::new(),
                    mount_point: String::from("(not mounted)"),
                    total_bytes: 0,
                    used_bytes: 0,
                    read_bytes,
                    write_bytes,
                    read_rate_bps: rr,
                    write_rate_bps: wr,
                });
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    pub fn networks(&self) -> Vec<NetInfo> {
        let mut out = Vec::new();
        for (name, data) in self.networks.iter() {
            let (rx_rate, tx_rate) = self.net_rates.get(name).cloned().unwrap_or((0.0, 0.0));
            let sysn = read_net_sys(name);
            let kind = classify_net(name, &sysn);
            let chip = read_net_chip(name);
            let display_name = if sysn.product.is_empty() { name.clone() } else { sysn.product.clone() };
            out.push(NetInfo {
                name: name.clone(),
                display_name,
                kind,
                mac: data.mac_address().to_string(),
                operstate: sysn.operstate.clone(),
                mtu: sysn.mtu,
                speed_mbps: sysn.speed_mbps,
                driver: sysn.driver.clone(),
                chip,
                rx_bytes: data.total_received(),
                tx_bytes: data.total_transmitted(),
                rx_rate_bps: rx_rate,
                tx_rate_bps: tx_rate,
                rx_packets: data.total_packets_received(),
                tx_packets: data.total_packets_transmitted(),
            });
        }
        out.sort_by(|a, b| {
            fn rank(k: NetKind) -> u8 {
                match k {
                    NetKind::Wifi => 0,
                    NetKind::Ethernet => 1,
                    NetKind::Bridge => 2,
                    NetKind::Virtual => 3,
                    NetKind::Loopback => 4,
                    NetKind::Other => 5,
                }
            }
            rank(a.kind).cmp(&rank(b.kind)).then(a.name.cmp(&b.name))
        });
        out
    }

    pub fn processes(&self) -> Vec<ProcessInfo> {
        let total_mem = self.sys.total_memory().max(1) as f32;
        let mut out: Vec<ProcessInfo> = self
            .sys
            .processes()
            .iter()
            .map(|(pid, p)| {
                let mem_bytes = p.memory();
                let mem_kib = mem_bytes / 1024;
                let mem_percent = (mem_bytes as f32 / total_mem) * 100.0;
                let user = p
                    .user_id()
                    .and_then(|uid| self.users.get_user_by_id(uid))
                    .map(|u| u.name().to_string())
                    .unwrap_or_else(|| "-".to_string());
                let name = p.name().to_string();
                let cmd_vec = p.cmd();
                let cmd = if cmd_vec.is_empty() {
                    format!("[{}]", name)
                } else {
                    cmd_vec.join(" ")
                };
                ProcessInfo {
                    pid: pid.as_u32(),
                    name,
                    cpu: p.cpu_usage(),
                    mem_kib,
                    mem_percent,
                    user,
                    state: format!("{:?}", p.status()),
                    command: cmd,
                }
            })
            .collect();
        let ncpu = self.sys.cpus().len().max(1) as f32;
        for p in &mut out {
            p.cpu = p.cpu / ncpu;
        }
        out
    }

    pub fn system_info(&self) -> SystemInfo {
        SystemInfo {
            hostname: System::host_name().unwrap_or_else(|| "-".to_string()),
            os_name: System::long_os_version().or_else(System::name).unwrap_or_else(|| "Linux".to_string()),
            kernel: System::kernel_version().unwrap_or_else(|| "-".to_string()),
            uptime_secs: System::uptime(),
            cpu_brand: self
                .sys
                .cpus()
                .first()
                .map(|c| c.brand().trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| read_cpu_brand_fallback()),
        }
    }
}

fn disk_kind_label(rotational: Option<bool>, name: &str, model: &str) -> String {
    let n = name.to_lowercase();
    let m = model.to_lowercase();
    if n.starts_with("nvme") || m.contains("nvme") { return "NVMe SSD".to_string(); }
    if n.starts_with("mmcblk") || m.contains("mmc") || m.contains("emmc") { return "eMMC/SD".to_string(); }
    if n.starts_with("mtd") || m.contains("spi") || m.contains("flash") { return "Flash".to_string(); }
    match rotational {
        Some(false) => "SSD".to_string(),
        Some(true) => "HDD".to_string(),
        None => "Disk".to_string(),
    }
}

fn read_cpu_brand_fallback() -> String {
    if let Ok(s) = fs::read_to_string("/proc/cpuinfo") {
        for line in s.lines() {
            if let Some(v) = line.strip_prefix("model name") {
                if let Some((_, name)) = v.split_once(':') {
                    let t = name.trim();
                    if !t.is_empty() { return t.to_string(); }
                }
            }
        }
    }
    "Unknown CPU".to_string()
}

fn read_meminfo_buffers_cached() -> (u64, u64) {
    let mut buffers = 0u64;
    let mut cached = 0u64;
    if let Ok(s) = fs::read_to_string("/proc/meminfo") {
        for line in s.lines() {
            if let Some(v) = line.strip_prefix("Buffers:") {
                buffers = parse_meminfo_kib(v);
            } else if let Some(v) = line.strip_prefix("Cached:") {
                cached = parse_meminfo_kib(v);
            }
        }
    }
    (buffers, cached)
}

fn parse_meminfo_kib(v: &str) -> u64 {
    v.split_whitespace().next().and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn read_diskstats() -> HashMap<String, (u64, u64)> {
    let mut map = HashMap::new();
    if let Ok(s) = fs::read_to_string("/proc/diskstats") {
        for line in s.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 14 { continue; }
            let name = parts[2].to_string();
            let sectors_read: u64 = parts[5].parse().unwrap_or(0);
            let sectors_written: u64 = parts[9].parse().unwrap_or(0);
            map.insert(name, (sectors_read * 512, sectors_written * 512));
        }
    }
    map
}

fn base_block_device(name: &str) -> String {
    let n = name.trim();
    if n.is_empty() { return String::new(); }
    let path = PathBuf::from(format!("/sys/class/block/{}", n));
    if path.join("partition").exists() {
        if let Some(parent) = parent_disk_name(n) {
            return parent;
        }
    }
    n.to_string()
}

fn parent_disk_name(name: &str) -> Option<String> {
    if name.contains("nvme") || name.contains("mmcblk") || name.contains("loop") {
        if let Some(idx) = name.rfind('p') {
            let (head, tail) = name.split_at(idx);
            if tail.len() > 1 && tail[1..].chars().all(|c| c.is_ascii_digit()) && head.chars().last().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                return Some(head.to_string());
            }
        }
        return None;
    }
    let trimmed = name.trim_end_matches(|c: char| c.is_ascii_digit()).to_string();
    if trimmed.is_empty() || trimmed == name { None } else { Some(trimmed) }
}

fn read_block_device_info(name: &str) -> (String, Option<bool>, u64) {
    if name.is_empty() { return (String::new(), None, 0); }
    let base = format!("/sys/block/{}", name);
    let model = fs::read_to_string(format!("{}/device/model", base))
        .or_else(|_| fs::read_to_string(format!("{}/device/name", base)))
        .unwrap_or_default().trim().to_string();
    let vendor = fs::read_to_string(format!("{}/device/vendor", base))
        .unwrap_or_default().trim().to_string();
    let full_model = match (vendor.is_empty(), model.is_empty()) {
        (false, false) => format!("{} {}", vendor, model),
        (true, false) => model,
        (false, true) => vendor,
        (true, true) => String::new(),
    };
    let rotational = fs::read_to_string(format!("{}/queue/rotational", base))
        .ok().and_then(|s| s.trim().parse::<u8>().ok()).map(|v| v == 1);
    let size_bytes = fs::read_to_string(format!("{}/size", base))
        .ok().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0) * 512;
    (full_model, rotational, size_bytes)
}

#[derive(Default)]
struct NetSys {
    operstate: String,
    mtu: Option<u32>,
    speed_mbps: Option<u64>,
    driver: String,
    product: String,
    is_wireless: bool,
}

fn read_net_sys(name: &str) -> NetSys {
    let base = format!("/sys/class/net/{}", name);
    let operstate = fs::read_to_string(format!("{}/operstate", base)).unwrap_or_default().trim().to_string();
    let mtu = fs::read_to_string(format!("{}/mtu", base)).ok().and_then(|s| s.trim().parse().ok());
    let speed_mbps = fs::read_to_string(format!("{}/speed", base)).ok().and_then(|s| s.trim().parse::<i64>().ok()).and_then(|v| if v >= 0 { Some(v as u64) } else { None });
    let driver = fs::read_link(format!("{}/device/driver", base))
        .ok().and_then(|p| p.file_name().map(|s| s.to_string_lossy().to_string())).unwrap_or_default();
    let product = read_uevent_product(&format!("{}/device/uevent", base))
        .or_else(|| {
            let m = fs::read_to_string(format!("{}/device/model", base)).ok()?;
            let t = m.trim().to_string();
            if t.is_empty() { None } else { Some(t) }
        })
        .unwrap_or_default();
    let is_wireless = Path::new(&format!("{}/wireless", base)).exists() || Path::new(&format!("{}/phy80211", base)).exists();
    NetSys { operstate, mtu, speed_mbps, driver, product, is_wireless }
}

fn read_uevent_product(path: &str) -> Option<String> {
    let s = fs::read_to_string(path).ok()?;
    let mut model = None;
    let mut vendor = None;
    for line in s.lines() {
        if let Some(v) = line.strip_prefix("ID_MODEL_FROM_DATABASE=") {
            model = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("ID_VENDOR_FROM_DATABASE=") {
            vendor = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("ID_MODEL_ENC=") {
            if model.is_none() { model = Some(decode_uevent_escapes(v.trim())); }
        }
    }
    match (vendor, model) {
        (Some(v), Some(m)) => Some(format!("{} {}", v, m)),
        (None, Some(m)) => Some(m),
        (Some(v), None) => Some(v),
        (None, None) => None,
    }
}

fn decode_uevent_escapes(s: &str) -> String {
    // ID_MODEL_ENC uses \x20 for spaces etc.
    let mut out = String::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 3 < bytes.len() && bytes[i + 1] == b'x' {
            let h1 = bytes[i + 2] as char;
            let h2 = bytes[i + 3] as char;
            if let (Some(a), Some(b)) = (h1.to_digit(16), h2.to_digit(16)) {
                out.push(((a * 16 + b) as u8) as char);
                i += 4;
                continue;
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

fn classify_net(name: &str, sys: &NetSys) -> NetKind {
    if name == "lo" { return NetKind::Loopback; }
    if sys.is_wireless || name.starts_with("wl") { return NetKind::Wifi; }
    if name.starts_with("en") || name.starts_with("eth") { return NetKind::Ethernet; }
    if name.starts_with("br") { return NetKind::Bridge; }
    if name.starts_with("docker") || name.starts_with("veth") || name.starts_with("virbr") || name.starts_with("tun") || name.starts_with("tap") || name.starts_with("wg") || name.starts_with("zt") {
        return NetKind::Virtual;
    }
    NetKind::Other
}

fn read_net_chip(name: &str) -> String {
    let uevent = format!("/sys/class/net/{}/device/uevent", name);
    if let Some(p) = read_uevent_product(&uevent) { return p; }
    let driver = fs::read_link(format!("/sys/class/net/{}/device/driver", name))
        .ok().and_then(|p| p.file_name().map(|s| s.to_string_lossy().to_string())).unwrap_or_default();
    if !driver.is_empty() { return format!("driver: {}", driver); }
    String::new()
}

fn classify_temp(label: &str) -> TempKind {
    let l = label.to_lowercase();
    if l.contains("core") { return TempKind::Core; }
    if l.contains("cpu") || l.contains("package") || l.contains("tctl") || l.contains("tdie") || l.contains("k10temp") || l.contains("coretemp") || l.contains("soc") { return TempKind::Cpu; }
    if l.contains("gpu") || l.contains("amdgpu") || l.contains("nvidia") || l.contains("radeon") { return TempKind::Gpu; }
    if l.contains("nvme") || l.contains("ssd") || l.contains("disk") || l.contains("hdd") || l.contains("composite") { return TempKind::Disk; }
    TempKind::Other
}

fn read_hwmon_temps() -> Vec<TempReading> {
    let mut out = Vec::new();
    let hwmon_dir = Path::new("/sys/class/hwmon");
    let entries = match fs::read_dir(hwmon_dir) { Ok(e) => e, Err(_) => return out };
    for e in entries.flatten() {
        let dir = e.path();
        let chip_name = fs::read_to_string(dir.join("name")).unwrap_or_default().trim().to_string();
        let Ok(files) = fs::read_dir(&dir) else { continue };
        for f in files.flatten() {
            let fname = f.file_name().to_string_lossy().to_string();
            if !fname.starts_with("temp") || !fname.ends_with("_input") { continue; }
            let prefix = fname.trim_end_matches("_input");
            let Some(celsius) = read_temp_file(&f.path()) else { continue };
            let label = fs::read_to_string(dir.join(format!("{}_label", prefix))).unwrap_or_default().trim().to_string();
            let max = read_temp_file(&dir.join(format!("{}_max", prefix)));
            let crit = read_temp_file(&dir.join(format!("{}_crit", prefix)));
            let final_label = if label.is_empty() {
                if chip_name.is_empty() { prefix.to_string() } else { format!("{} {}", chip_name, prefix) }
            } else if chip_name.is_empty() || label.to_lowercase().contains(&chip_name.to_lowercase()) {
                label
            } else {
                format!("{} {}", chip_name, label)
            };
            let kind = classify_temp(&format!("{} {}", chip_name, final_label));
            out.push(TempReading { label: final_label, celsius, max_celsius: max, crit_celsius: crit, sensor: chip_name.clone(), kind });
        }
    }
    out
}

fn read_thermal_zone_temps() -> Vec<TempReading> {
    let mut out = Vec::new();
    let base = Path::new("/sys/class/thermal");
    let entries = match fs::read_dir(base) { Ok(e) => e, Err(_) => return out };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.starts_with("thermal_zone") { continue; }
        let dir = e.path();
        let typ = fs::read_to_string(dir.join("type")).unwrap_or_default().trim().to_string();
        let Some(celsius) = read_temp_file(&dir.join("temp")) else { continue };
        let label = if typ.is_empty() { name.clone() } else { typ.clone() };
        let kind = classify_temp(&label);
        out.push(TempReading { label, celsius, max_celsius: None, crit_celsius: None, sensor: "thermal_zone".to_string(), kind });
    }
    out
}

fn read_temp_file(path: &Path) -> Option<f32> {
    let s = fs::read_to_string(path).ok()?;
    let v: f32 = s.trim().parse().ok()?;
    let c = if v > 1000.0 || v < -1000.0 { v / 1000.0 } else { v };
    if !c.is_finite() || c < -50.0 || c > 200.0 { return None; }
    Some(c)
}

