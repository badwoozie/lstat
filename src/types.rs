use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Processes,
    Performance,
    Disks,
    Network,
    System,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::Processes,
        Tab::Performance,
        Tab::Disks,
        Tab::Network,
        Tab::System,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Processes => "Processes",
            Tab::Performance => "Performance",
            Tab::Disks => "Disks",
            Tab::Network => "Network",
            Tab::System => "System",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Tab::Processes => 0,
            Tab::Performance => 1,
            Tab::Disks => 2,
            Tab::Network => 3,
            Tab::System => 4,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CpuCore {
    pub id: usize,
    pub usage: f32,
    pub freq_mhz: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct CpuInfo {
    pub brand: String,
    pub physical_cores: Option<usize>,
    pub logical_cores: usize,
    pub total_usage: f32,
    pub per_core: Vec<CpuCore>,
    pub freq_mhz: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct MemoryInfo {
    pub total_kib: u64,
    pub available_kib: u64,
    pub used_kib: u64,
    pub free_kib: u64,
    pub buffers_kib: u64,
    pub cached_kib: u64,
    pub swap_total_kib: u64,
    #[allow(dead_code)]
    pub swap_free_kib: u64,
    pub swap_used_kib: u64,
}

#[derive(Clone, Debug)]
pub struct TempReading {
    pub label: String,
    pub celsius: f32,
    pub max_celsius: Option<f32>,
    pub crit_celsius: Option<f32>,
    pub sensor: String,
    pub kind: TempKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempKind {
    Cpu,
    Core,
    Gpu,
    Disk,
    Other,
}

#[derive(Clone, Debug)]
pub struct DiskInfo {
    pub name: String,
    pub model: String,
    pub size_bytes: u64,
    pub rotational: Option<bool>,
    pub kind_label: String,
    pub fs_type: String,
    pub mount_point: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub read_bytes: u64,
    pub write_bytes: u64,
    pub read_rate_bps: f64,
    pub write_rate_bps: f64,
}

#[derive(Clone, Debug)]
pub struct NetInfo {
    pub name: String,
    pub display_name: String,
    pub kind: NetKind,
    pub mac: String,
    pub operstate: String,
    pub mtu: Option<u32>,
    pub speed_mbps: Option<u64>,
    pub driver: String,
    pub chip: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_rate_bps: f64,
    pub tx_rate_bps: f64,
    pub rx_packets: u64,
    pub tx_packets: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetKind {
    Wifi,
    Ethernet,
    Loopback,
    #[allow(dead_code)]
    Bridge,
    Virtual,
    Other,
}

impl NetKind {
    pub fn label(self) -> &'static str {
        match self {
            NetKind::Wifi => "Wi-Fi",
            NetKind::Ethernet => "Ethernet",
            NetKind::Loopback => "Loopback",
            NetKind::Bridge => "Bridge",
            NetKind::Virtual => "Virtual",
            NetKind::Other => "Other",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    pub mem_kib: u64,
    pub mem_percent: f32,
    pub user: String,
    pub state: String,
    pub command: String,
}

#[derive(Clone, Debug, Default)]
pub struct SystemInfo {
    pub hostname: String,
    pub os_name: String,
    pub kernel: String,
    pub uptime_secs: u64,
    pub cpu_brand: String,
}

#[derive(Clone, Debug)]
pub struct History {
    pub cpu_total: VecDeque<u64>,
    pub mem_used_pct: VecDeque<u64>,
    pub per_core: Vec<VecDeque<u64>>,
    pub net_rx: VecDeque<u64>,
    pub net_tx: VecDeque<u64>,
    pub disk_read: VecDeque<u64>,
    pub disk_write: VecDeque<u64>,
    pub capacity: usize,
}

impl History {
    pub fn new(capacity: usize) -> Self {
        Self {
            cpu_total: VecDeque::with_capacity(capacity),
            mem_used_pct: VecDeque::with_capacity(capacity),
            per_core: Vec::new(),
            net_rx: VecDeque::with_capacity(capacity),
            net_tx: VecDeque::with_capacity(capacity),
            disk_read: VecDeque::with_capacity(capacity),
            disk_write: VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    fn push_bounded(buf: &mut VecDeque<u64>, capacity: usize, value: u64) {
        if buf.len() == capacity {
            buf.pop_front();
        }
        buf.push_back(value);
    }

    pub fn push(
        &mut self,
        cpu_total: f32,
        mem_pct: f32,
        per_core: &[f32],
        net_rx_bps: f64,
        net_tx_bps: f64,
        disk_read_bps: f64,
        disk_write_bps: f64,
    ) {
        Self::push_bounded(&mut self.cpu_total, self.capacity, cpu_total.clamp(0.0, 100.0) as u64);
        Self::push_bounded(&mut self.mem_used_pct, self.capacity, mem_pct.clamp(0.0, 100.0) as u64);
        if self.per_core.len() != per_core.len() {
            self.per_core = per_core
                .iter()
                .map(|_| VecDeque::with_capacity(self.capacity))
                .collect();
        }
        for (i, v) in per_core.iter().enumerate() {
            if let Some(b) = self.per_core.get_mut(i) {
                Self::push_bounded(b, self.capacity, v.clamp(0.0, 100.0) as u64);
            }
        }
        let rx = (net_rx_bps / 1024.0) as u64; // KB/s
        let tx = (net_tx_bps / 1024.0) as u64;
        let dr = (disk_read_bps / 1024.0) as u64;
        let dw = (disk_write_bps / 1024.0) as u64;
        Self::push_bounded(&mut self.net_rx, self.capacity, rx);
        Self::push_bounded(&mut self.net_tx, self.capacity, tx);
        Self::push_bounded(&mut self.disk_read, self.capacity, dr);
        Self::push_bounded(&mut self.disk_write, self.capacity, dw);
    }
}
