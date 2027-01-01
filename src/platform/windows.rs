use crate::types::{CpuCore, CpuInfo, DiskInfo, MemoryInfo, NetInfo, NetKind, ProcessInfo, SystemInfo, TempKind, TempReading};
use std::collections::HashMap;
use std::time::Instant;
use sysinfo::{Components, Disks, Networks, Pid, ProcessRefreshKind, System, Users};

pub struct Collector {
    sys: System,
    networks: Networks,
    disks: Disks,
    components: Components,
    users: Users,
    last_net: HashMap<String, (u64, u64)>,
    last_sample: Instant,
    pub net_rates: HashMap<String, (f64, f64)>,
    pub disk_rates: HashMap<String, (f64, f64)>,
}

impl Collector {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_memory();
        sys.refresh_cpu();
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
            last_sample: Instant::now(),
            net_rates: HashMap::new(),
            disk_rates: HashMap::new(),
        }
    }

    pub fn kill_process(&self, pid: u32, _force: bool) -> Result<(), String> {
        let pid = Pid::from_u32(pid);
        if let Some(proc_) = self.sys.process(pid) {
            // On Windows sysinfo::Process::kill() uses TerminateProcess.
            if proc_.kill() { Ok(()) } else { Err("failed to terminate process (permission denied or process exited)".to_string()) }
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

        // Windows: no /proc/diskstats; we don't have portable per-disk byte counters via sysinfo 0.30.
        // Keep rates at zero (UI still shows capacity/usage). This is a safe default.
        self.disk_rates.clear();
        self.last_sample = now;
    }

    pub fn cpu_info(&self) -> CpuInfo {
        let cpus = self.sys.cpus();
        let brand = cpus
            .first()
            .map(|c| c.brand().trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown CPU".to_string());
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
        MemoryInfo {
            total_kib: total,
            available_kib: available,
            used_kib: used,
            free_kib: free,
            buffers_kib: 0,
            cached_kib: 0,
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
        out.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
        out
    }

    pub fn disks(&self) -> Vec<DiskInfo> {
        let mut out = Vec::new();
        for d in self.disks.list() {
            let mount = d.mount_point().to_string_lossy().to_string();
            let fs_type = d.file_system().to_string_lossy().to_string();
            let total = d.total_space();
            let avail = d.available_space();
            let used = total.saturating_sub(avail);
            let name = d.name().to_string_lossy().to_string();
            let model = name.clone();
            let (rotational, kind_label) = match d.kind() {
                sysinfo::DiskKind::HDD => (Some(true), "HDD".to_string()),
                sysinfo::DiskKind::SSD => (Some(false), "SSD".to_string()),
                _ => (None, "Disk".to_string()),
            };
            let removable = d.is_removable();
            let kind_label = if removable { format!("{} (Removable)", kind_label) } else { kind_label };
            out.push(DiskInfo {
                name: mount.clone().trim_end_matches('\\').to_string(),
                model,
                size_bytes: total,
                rotational,
                kind_label,
                fs_type,
                mount_point: mount,
                total_bytes: total,
                used_bytes: used,
                read_bytes: 0,
                write_bytes: 0,
                read_rate_bps: 0.0,
                write_rate_bps: 0.0,
            });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    pub fn networks(&self) -> Vec<NetInfo> {
        let mut out = Vec::new();
        for (name, data) in self.networks.iter() {
            let (rx_rate, tx_rate) = self.net_rates.get(name).cloned().unwrap_or((0.0, 0.0));
            let kind = classify_net(name);
            let display_name = name.clone();
            out.push(NetInfo {
                name: name.clone(),
                display_name,
                kind,
                mac: data.mac_address().to_string(),
                operstate: "up".to_string(),
                mtu: None,
                speed_mbps: None,
                driver: String::new(),
                chip: String::new(),
                rx_bytes: data.total_received(),
                tx_bytes: data.total_transmitted(),
                rx_rate_bps: rx_rate,
                tx_rate_bps: tx_rate,
                rx_packets: data.total_packets_received(),
                tx_packets: data.total_packets_transmitted(),
            });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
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
            os_name: System::long_os_version().or_else(System::name).unwrap_or_else(|| "Windows".to_string()),
            kernel: System::kernel_version().unwrap_or_else(|| System::os_version().unwrap_or_else(|| "-".to_string())),
            uptime_secs: System::uptime(),
            cpu_brand: self
                .sys
                .cpus()
                .first()
                .map(|c| c.brand().trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Unknown CPU".to_string()),
        }
    }
}

fn classify_net(name: &str) -> NetKind {
    let l = name.to_lowercase();
    if l.contains("loopback") || l == "lo" { return NetKind::Loopback; }
    if l.contains("wi-fi") || l.contains("wifi") || l.contains("wlan") || l.contains("wireless") { return NetKind::Wifi; }
    if l.contains("ethernet") || l.starts_with("eth") || l.starts_with("en") { return NetKind::Ethernet; }
    if l.contains("bluetooth") || l.contains("virtual") || l.contains("vethernet") || l.contains("hyper-v") || l.contains("vpn") || l.contains("tailscale") || l.contains("docker") || l.contains("wsl") {
        return NetKind::Virtual;
    }
    NetKind::Other
}

fn classify_temp(label: &str) -> TempKind {
    let l = label.to_lowercase();
    if l.contains("core") { return TempKind::Core; }
    if l.contains("cpu") || l.contains("package") || l.contains("tctl") || l.contains("tdie") { return TempKind::Cpu; }
    if l.contains("gpu") { return TempKind::Gpu; }
    if l.contains("nvme") || l.contains("ssd") || l.contains("disk") || l.contains("storage") { return TempKind::Disk; }
    TempKind::Other
}

