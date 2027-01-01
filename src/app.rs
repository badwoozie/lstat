use crate::platform::Collector;
use crate::types::{CpuInfo, DiskInfo, History, MemoryInfo, NetInfo, ProcessInfo, SystemInfo, Tab};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Cpu,
    Mem,
    Pid,
    Name,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    FilterEditing,
    ConfirmKill,
    Help,
}

#[derive(Clone, Debug)]
pub struct KillConfirm {
    pub pid: u32,
    pub name: String,
    pub force: bool,
}

pub struct App {
    pub should_quit: bool,
    pub tab: Tab,
    pub collector: Collector,

    pub cpu: CpuInfo,
    pub memory: MemoryInfo,
    pub temps: Vec<crate::types::TempReading>,
    pub disks: Vec<DiskInfo>,
    pub nets: Vec<NetInfo>,
    pub procs_all: Vec<ProcessInfo>,
    pub procs: Vec<ProcessInfo>,
    pub system: SystemInfo,
    pub history: History,

    pub proc_selected: usize,
    pub proc_sort: SortKey,
    pub proc_sort_desc: bool,

    pub perf_selected: usize,
    pub disk_selected: usize,
    pub net_selected: usize,

    pub input_mode: InputMode,
    pub filter: String,
    pub filter_input: String,
    pub kill_confirm: Option<KillConfirm>,
    pub status_msg: Option<(String, std::time::Instant)>,
}

impl App {
    pub fn new(start_tab: Tab) -> Self {
        let mut collector = Collector::new();
        std::thread::sleep(std::time::Duration::from_millis(200));
        collector.refresh();
        let cpu = collector.cpu_info();
        let memory = collector.memory_info();
        let temps = collector.temperatures();
        let disks = collector.disks();
        let nets = collector.networks();
        let mut procs_all = collector.processes();
        sort_procs(&mut procs_all, SortKey::Cpu, true);
        let procs = procs_all.clone();
        let system = collector.system_info();
        let mut history = History::new(120);
        let mem_pct = if memory.total_kib > 0 { (memory.used_kib as f32 / memory.total_kib as f32) * 100.0 } else { 0.0 };
        let per_core: Vec<f32> = cpu.per_core.iter().map(|c| c.usage).collect();
        history.push(cpu.total_usage, mem_pct, &per_core, 0.0, 0.0, 0.0, 0.0);

        Self {
            should_quit: false,
            tab: start_tab,
            collector,
            cpu,
            memory,
            temps,
            disks,
            nets,
            procs_all,
            procs,
            system,
            history,
            proc_selected: 0,
            proc_sort: SortKey::Cpu,
            proc_sort_desc: true,
            perf_selected: 0,
            disk_selected: 0,
            net_selected: 0,
            input_mode: InputMode::Normal,
            filter: String::new(),
            filter_input: String::new(),
            kill_confirm: None,
            status_msg: None,
        }
    }

    pub fn tick(&mut self) {
        self.refresh_now();
        self.expire_status();
    }

    pub fn refresh_now(&mut self) {
        let selected_pid = self.procs.get(self.proc_selected).map(|p| p.pid);

        self.collector.refresh();
        self.cpu = self.collector.cpu_info();
        self.memory = self.collector.memory_info();
        self.temps = self.collector.temperatures();
        self.disks = self.collector.disks();
        self.nets = self.collector.networks();
        let mut procs_all = self.collector.processes();
        sort_procs(&mut procs_all, self.proc_sort, self.proc_sort_desc);
        self.procs_all = procs_all;
        self.apply_filter_keep_selection(selected_pid);

        self.system = self.collector.system_info();
        let mem_pct = if self.memory.total_kib > 0 { (self.memory.used_kib as f32 / self.memory.total_kib as f32) * 100.0 } else { 0.0 };
        let per_core: Vec<f32> = self.cpu.per_core.iter().map(|c| c.usage).collect();
        let net_rx: f64 = self.nets.iter().map(|n| n.rx_rate_bps).sum();
        let net_tx: f64 = self.nets.iter().map(|n| n.tx_rate_bps).sum();
        let disk_r: f64 = self.disks.iter().map(|d| d.read_rate_bps).sum();
        let disk_w: f64 = self.disks.iter().map(|d| d.write_rate_bps).sum();
        self.history.push(self.cpu.total_usage, mem_pct, &per_core, net_rx, net_tx, disk_r, disk_w);
        self.clamp_selections();
    }

    fn expire_status(&mut self) {
        if let Some((_, t)) = &self.status_msg {
            if t.elapsed() > std::time::Duration::from_secs(4) {
                self.status_msg = None;
            }
        }
    }

    pub fn set_status<S: Into<String>>(&mut self, msg: S) {
        self.status_msg = Some((msg.into(), std::time::Instant::now()));
    }

    fn apply_filter_keep_selection(&mut self, selected_pid: Option<u32>) {
        let q = self.active_filter().trim().to_lowercase();
        if q.is_empty() {
            self.procs = self.procs_all.clone();
        } else {
            self.procs = self
                .procs_all
                .iter()
                .filter(|p| {
                    p.name.to_lowercase().contains(&q)
                        || p.command.to_lowercase().contains(&q)
                        || p.pid.to_string().contains(&q)
                        || p.user.to_lowercase().contains(&q)
                })
                .cloned()
                .collect();
        }
        if let Some(pid) = selected_pid {
            if let Some(pos) = self.procs.iter().position(|p| p.pid == pid) {
                self.proc_selected = pos;
            }
        }
        self.clamp_selections();
    }

    fn active_filter(&self) -> &str {
        if self.input_mode == InputMode::FilterEditing { &self.filter_input } else { &self.filter }
    }

    pub fn start_filter(&mut self) {
        if self.tab != Tab::Processes { return; }
        self.input_mode = InputMode::FilterEditing;
        self.filter_input = self.filter.clone();
    }
    pub fn cancel_filter(&mut self) {
        self.input_mode = InputMode::Normal;
        self.filter_input.clear();
        self.filter.clear();
        let pid = self.procs.get(self.proc_selected).map(|p| p.pid);
        self.apply_filter_keep_selection(pid);
    }
    pub fn confirm_filter(&mut self) {
        self.filter = self.filter_input.clone();
        self.input_mode = InputMode::Normal;
        let pid = self.procs.get(self.proc_selected).map(|p| p.pid);
        self.apply_filter_keep_selection(pid);
    }
    pub fn filter_push(&mut self, c: char) {
        if self.input_mode != InputMode::FilterEditing { return; }
        self.filter_input.push(c);
        let pid = self.procs.get(self.proc_selected).map(|p| p.pid);
        self.apply_filter_keep_selection(pid);
        if self.proc_selected >= self.procs.len() { self.proc_selected = self.procs.len().saturating_sub(1); }
    }
    pub fn filter_backspace(&mut self) {
        if self.input_mode != InputMode::FilterEditing { return; }
        self.filter_input.pop();
        let pid = self.procs.get(self.proc_selected).map(|p| p.pid);
        self.apply_filter_keep_selection(pid);
    }

    pub fn ask_kill(&mut self) {
        if self.tab != Tab::Processes { return; }
        if let Some(p) = self.procs.get(self.proc_selected) {
            self.kill_confirm = Some(KillConfirm { pid: p.pid, name: p.name.clone(), force: false });
            self.input_mode = InputMode::ConfirmKill;
        }
    }
    pub fn ask_kill_force(&mut self) {
        if self.tab != Tab::Processes { return; }
        if let Some(p) = self.procs.get(self.proc_selected) {
            self.kill_confirm = Some(KillConfirm { pid: p.pid, name: p.name.clone(), force: true });
            self.input_mode = InputMode::ConfirmKill;
        }
    }
    pub fn cancel_kill(&mut self) {
        self.kill_confirm = None;
        self.input_mode = InputMode::Normal;
    }
    pub fn confirm_kill(&mut self) {
        if let Some(k) = self.kill_confirm.clone() {
            match self.collector.kill_process(k.pid, k.force) {
                Ok(()) => self.set_status(format!("Sent {} to {} (PID {})", if k.force { "KILL" } else { "TERM" }, k.name, k.pid)),
                Err(e) => self.set_status(format!("Failed to kill {} (PID {}): {}", k.name, k.pid, e)),
            }
        }
        self.kill_confirm = None;
        self.input_mode = InputMode::Normal;
        self.refresh_now();
    }

    pub fn toggle_help(&mut self) {
        self.input_mode = match self.input_mode {
            InputMode::Help => InputMode::Normal,
            _ => { self.kill_confirm = None; InputMode::Help }
        };
    }

    fn clamp_selections(&mut self) {
        if self.procs.is_empty() { self.proc_selected = 0; }
        else if self.proc_selected >= self.procs.len() { self.proc_selected = self.procs.len() - 1; }
        let perf_len = self.perf_items_len();
        if perf_len == 0 { self.perf_selected = 0; }
        else if self.perf_selected >= perf_len { self.perf_selected = perf_len - 1; }
        if self.disks.is_empty() { self.disk_selected = 0; }
        else if self.disk_selected >= self.disks.len() { self.disk_selected = self.disks.len() - 1; }
        if self.nets.is_empty() { self.net_selected = 0; }
        else if self.net_selected >= self.nets.len() { self.net_selected = self.nets.len() - 1; }
    }

    pub fn set_tab(&mut self, idx: usize) {
        if let Some(t) = Tab::ALL.get(idx) { self.tab = *t; }
    }
    pub fn next_tab(&mut self) { let i = (self.tab.index() + 1) % Tab::ALL.len(); self.tab = Tab::ALL[i]; }
    pub fn prev_tab(&mut self) { let i = if self.tab.index() == 0 { Tab::ALL.len() - 1 } else { self.tab.index() - 1 }; self.tab = Tab::ALL[i]; }

    pub fn next_item(&mut self) {
        match self.tab {
            Tab::Processes => { if !self.procs.is_empty() { self.proc_selected = (self.proc_selected + 1).min(self.procs.len() - 1); } }
            Tab::Performance => { let len = self.perf_items_len(); if len > 0 { self.perf_selected = (self.perf_selected + 1).min(len - 1); } }
            Tab::Disks => { if !self.disks.is_empty() { self.disk_selected = (self.disk_selected + 1).min(self.disks.len() - 1); } }
            Tab::Network => { if !self.nets.is_empty() { self.net_selected = (self.net_selected + 1).min(self.nets.len() - 1); } }
            Tab::System => {}
        }
    }
    pub fn prev_item(&mut self) {
        match self.tab {
            Tab::Processes => { self.proc_selected = self.proc_selected.saturating_sub(1); }
            Tab::Performance => { self.perf_selected = self.perf_selected.saturating_sub(1); }
            Tab::Disks => { self.disk_selected = self.disk_selected.saturating_sub(1); }
            Tab::Network => { self.net_selected = self.net_selected.saturating_sub(1); }
            Tab::System => {}
        }
    }
    pub fn page_down(&mut self) {
        match self.tab {
            Tab::Processes => { let len = self.procs.len(); if len > 0 { self.proc_selected = (self.proc_selected + 15).min(len - 1); } }
            _ => { for _ in 0..5 { self.next_item(); } }
        }
    }
    pub fn page_up(&mut self) {
        match self.tab {
            Tab::Processes => { self.proc_selected = self.proc_selected.saturating_sub(15); }
            _ => { for _ in 0..5 { self.prev_item(); } }
        }
    }
    pub fn home(&mut self) {
        match self.tab {
            Tab::Processes => self.proc_selected = 0,
            Tab::Performance => self.perf_selected = 0,
            Tab::Disks => self.disk_selected = 0,
            Tab::Network => self.net_selected = 0,
            Tab::System => {}
        }
    }
    pub fn end(&mut self) {
        match self.tab {
            Tab::Processes => if !self.procs.is_empty() { self.proc_selected = self.procs.len() - 1; },
            Tab::Performance => { let l = self.perf_items_len(); if l>0 { self.perf_selected = l-1; } }
            Tab::Disks => if !self.disks.is_empty() { self.disk_selected = self.disks.len()-1; },
            Tab::Network => if !self.nets.is_empty() { self.net_selected = self.nets.len()-1; },
            Tab::System => {}
        }
    }
    pub fn toggle_sort_dir(&mut self) {
        if self.tab == Tab::Processes {
            self.proc_sort_desc = !self.proc_sort_desc;
            self.resort_procs();
        }
    }
    pub fn left(&mut self) {
        if self.tab == Tab::Processes {
            self.proc_sort = match self.proc_sort {
                SortKey::Cpu => SortKey::Name,
                SortKey::Mem => SortKey::Cpu,
                SortKey::Pid => SortKey::Mem,
                SortKey::Name => SortKey::Pid,
            };
            self.resort_procs();
        } else {
            self.prev_tab();
        }
    }
    pub fn right(&mut self) {
        if self.tab == Tab::Processes {
            self.proc_sort = match self.proc_sort {
                SortKey::Cpu => SortKey::Mem,
                SortKey::Mem => SortKey::Pid,
                SortKey::Pid => SortKey::Name,
                SortKey::Name => SortKey::Cpu,
            };
            self.resort_procs();
        } else {
            self.next_tab();
        }
    }

    fn resort_procs(&mut self) {
        let selected_pid = self.procs.get(self.proc_selected).map(|p| p.pid);
        sort_procs(&mut self.procs_all, self.proc_sort, self.proc_sort_desc);
        self.apply_filter_keep_selection(selected_pid);
    }

    pub fn perf_items_len(&self) -> usize {
        2 + self.disks.len() + self.nets.len()
    }
}

fn sort_procs(procs: &mut [ProcessInfo], key: SortKey, desc: bool) {
    procs.sort_by(|a, b| {
        let ord = match key {
            SortKey::Cpu => a.cpu.partial_cmp(&b.cpu).unwrap_or(std::cmp::Ordering::Equal).then(a.mem_kib.cmp(&b.mem_kib)),
            SortKey::Mem => a.mem_kib.cmp(&b.mem_kib).then(a.cpu.partial_cmp(&b.cpu).unwrap_or(std::cmp::Ordering::Equal)),
            SortKey::Pid => a.pid.cmp(&b.pid),
            SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        };
        if desc { ord.reverse() } else { ord }
    });
}
