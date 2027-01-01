use crate::app::{App, InputMode, SortKey};
use crate::types::{NetKind, Tab, TempKind};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, Borders, Cell, Clear, Gauge, Paragraph, Row, Sparkline,
        Table, Tabs, Wrap,
    },
    Frame,
};

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(5), Constraint::Length(2)])
        .split(area);

    draw_tabs(f, app, chunks[0]);
    match app.tab {
        Tab::Processes => draw_processes(f, app, chunks[1]),
        Tab::Performance => draw_performance(f, app, chunks[1]),
        Tab::Disks => draw_disks(f, app, chunks[1]),
        Tab::Network => draw_network(f, app, chunks[1]),
        Tab::System => draw_system(f, app, chunks[1]),
    }
    draw_footer(f, app, chunks[2]);

    match app.input_mode {
        InputMode::Help => draw_help_modal(f, area),
        InputMode::ConfirmKill => draw_confirm_modal(f, app, area),
        _ => {}
    }
}

fn draw_tabs(f: &mut Frame, app: &App, area: Rect) {
    let titles: Vec<Line> = Tab::ALL
        .iter()
        .map(|t| {
            let n = t.index() + 1;
            Line::from(vec![
                Span::styled(format!(" {} ", n), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::styled(t.title(), Style::default().fg(Color::White)),
            ])
        })
        .collect();
    let tabs = Tabs::new(titles)
        .block(Block::default().borders(Borders::ALL).title(Span::styled(
            " lstat - Linux/Windows System Monitor ",
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )))
        .select(app.tab.index())
        .style(Style::default().fg(Color::DarkGray))
        .highlight_style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD));
    f.render_widget(tabs, area);
}

fn help_text(app: &App) -> &'static str {
    match app.tab {
        Tab::Processes => " 1-5/Tab: switch  ↑↓/jk: select  PgUp/PgDn  ←→: sort  s: dir  /: filter  x/F9: kill  F5: refresh  ?: help  q: quit ",
        Tab::Performance => " 1-5/Tab: switch  ↑↓/jk: select resource  ←→: prev/next tab  F5: refresh  ?: help  q: quit ",
        _ => " 1-5/Tab: switch  ↑↓/jk: select  ←→: prev/next tab  F5: refresh  ?: help  q: quit ",
    }
}

fn draw_footer(f: &mut Frame, app: &App, area: Rect) {
    let (left, bg, fg) = if let Some((msg, _)) = &app.status_msg {
        (format!(" {} ", msg), Color::Rgb(180, 120, 0), Color::Black)
    } else if app.input_mode == InputMode::FilterEditing {
        (format!(" Filter: {}▍  (Enter: apply  Esc: clear  Ctrl+C: quit)", app.filter_input), Color::Blue, Color::White)
    } else if !app.filter.is_empty() && app.tab == Tab::Processes {
        (format!(" Filter: '{}'  (/: edit  Esc clears when editing) | {}", app.filter, help_text(app)), Color::Rgb(30, 80, 120), Color::White)
    } else {
        (help_text(app).to_string(), Color::Cyan, Color::Black)
    };

    let right = format!(" {} | {} | {} ", app.system.hostname, app.system.os_name, fmt_uptime(app.system.uptime_secs));
    let width = area.width as usize;
    let mut line = left;
    let max_left = width.saturating_sub(right.len());
    line = truncate(&line, max_left);
    if line.chars().count() + right.chars().count() < width {
        let pad = width.saturating_sub(line.chars().count() + right.chars().count());
        line.push_str(&" ".repeat(pad));
        line.push_str(&right);
    } else {
        line = truncate(&line, width);
    }
    let p = Paragraph::new(Line::from(Span::styled(line, Style::default().fg(fg).bg(bg))))
        .style(Style::default().bg(bg));
    f.render_widget(p, area);
}

fn draw_processes(f: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(5)])
        .split(area);

    let mem_pct = pct(app.memory.used_kib, app.memory.total_kib);
    let filter_info = if app.filter.is_empty() {
        format!("{}", app.procs.len())
    } else {
        format!("{}/{} (filter: '{}')", app.procs.len(), app.procs_all.len(), app.filter)
    };
    let summary = Line::from(vec![
        Span::styled(" CPU ", Style::default().fg(Color::Gray)),
        Span::styled(format!("{:5.1}%", app.cpu.total_usage), Style::default().fg(cpu_color(app.cpu.total_usage)).add_modifier(Modifier::BOLD)),
        Span::styled("  |  MEM ", Style::default().fg(Color::Gray)),
        Span::styled(format!("{:5.1}%  {}/{}", mem_pct, fmt_kib(app.memory.used_kib), fmt_kib(app.memory.total_kib)), Style::default().fg(mem_color(mem_pct)).add_modifier(Modifier::BOLD)),
        Span::styled("  |  Processes ", Style::default().fg(Color::Gray)),
        Span::styled(filter_info, Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
        Span::styled("  |  Sort: ", Style::default().fg(Color::Gray)),
        Span::styled(sort_label(app.proc_sort, app.proc_sort_desc), Style::default().fg(Color::Yellow)),
        Span::styled("  (←/→ col, s dir, / filter)", Style::default().fg(Color::DarkGray)),
    ]);
    f.render_widget(Paragraph::new(summary).block(Block::default().borders(Borders::ALL).title(" Overview ")), chunks[0]);

    let header_cells = ["PID", "Name", "CPU%", "Memory", "Mem%", "User", "State", "Command"]
        .iter()
        .map(|h| Cell::from(*h).style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)));
    let header = Row::new(header_cells).height(1).bottom_margin(0);

    let visible_height = chunks[1].height.saturating_sub(3) as usize;
    let total = app.procs.len();
    let selected = if total == 0 { 0 } else { app.proc_selected.min(total - 1) };
    let start = if total <= visible_height {
        0
    } else {
        let s = if selected >= visible_height { selected + 1 - visible_height } else { 0 };
        s.min(total.saturating_sub(visible_height))
    };
    let end = (start + visible_height).min(total);

    let rows = app.procs.iter().skip(start).take(end.saturating_sub(start)).enumerate().map(|(i, p)| {
        let idx = start + i;
        let style = if idx == selected {
            Style::default().bg(Color::Rgb(40, 60, 90)).fg(Color::White).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::White)
        };
        let cpu_s = format!("{:>5.1}", p.cpu);
        let mem_s = fmt_kib(p.mem_kib);
        let memp_s = format!("{:>5.1}", p.mem_percent);
        let cmd = truncate(&p.command, 60);
        Row::new(vec![
            Cell::from(format!("{}", p.pid)).style(Style::default().fg(Color::DarkGray)),
            Cell::from(truncate(&p.name, 24)).style(Style::default().fg(Color::Cyan)),
            Cell::from(cpu_s).style(Style::default().fg(cpu_color(p.cpu))),
            Cell::from(mem_s).style(Style::default().fg(Color::Magenta)),
            Cell::from(memp_s).style(Style::default().fg(mem_color(p.mem_percent))),
            Cell::from(truncate(&p.user, 12)).style(Style::default().fg(Color::Green)),
            Cell::from(truncate(&p.state, 10)).style(Style::default().fg(Color::Gray)),
            Cell::from(cmd).style(Style::default().fg(Color::White)),
        ]).style(style).height(1)
    });

    let title = if app.filter.is_empty() {
        format!(" Processes ({}-{} of {}) ", if total==0{0}else{start+1}, end, total)
    } else {
        format!(" Processes ({}-{} of {} shown / {} total) filter='{}' ", if total==0{0}else{start+1}, end, total, app.procs_all.len(), app.filter)
    };
    let table = Table::new(
        rows,
        [
            Constraint::Length(8),
            Constraint::Length(24),
            Constraint::Length(7),
            Constraint::Length(10),
            Constraint::Length(7),
            Constraint::Length(12),
            Constraint::Length(10),
            Constraint::Min(10),
        ],
    )
    .header(header)
    .block(Block::default().borders(Borders::ALL).title(title))
    .column_spacing(1);
    f.render_widget(table, chunks[1]);
}

fn draw_performance(f: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(32), Constraint::Min(40)])
        .split(area);
    draw_perf_sidebar(f, app, chunks[0]);
    draw_perf_detail(f, app, chunks[1]);
}

fn perf_items(app: &App) -> Vec<(String, String, Color)> {
    let mut items: Vec<(String, String, Color)> = Vec::new();
    let cpu_pct = app.cpu.total_usage;
    items.push(("CPU".to_string(), format!("{:.0}%  {:.0}C", cpu_pct, cpu_temp(app)), cpu_color(cpu_pct)));
    let mem_pct = pct(app.memory.used_kib, app.memory.total_kib);
    items.push(("Memory".to_string(), format!("{:.0}%  {}", mem_pct, fmt_kib(app.memory.used_kib)), mem_color(mem_pct)));
    for d in &app.disks {
        let label = if d.model.is_empty() { format!("Disk {}", d.name) } else { truncate(&d.model, 22) };
        let rate = format!("R {} / W {}", fmt_bps(d.read_rate_bps), fmt_bps(d.write_rate_bps));
        items.push((label, rate, Color::Magenta));
    }
    for n in &app.nets {
        let name = if n.display_name.is_empty() || n.display_name == n.name { n.name.clone() } else { truncate(&n.display_name, 22) };
        let rate = format!("↓{} ↑{}", fmt_bps(n.rx_rate_bps), fmt_bps(n.tx_rate_bps));
        let color = match n.kind { NetKind::Wifi => Color::Green, NetKind::Ethernet => Color::Blue, _ => Color::Gray };
        items.push((format!("{} ({})", name, n.kind.label()), rate, color));
    }
    items
}

fn cpu_temp(app: &App) -> f32 {
    let mut best: Option<f32> = None;
    let mut core_max: Option<f32> = None;
    for t in &app.temps {
        let l = t.label.to_lowercase();
        match t.kind {
            TempKind::Cpu => {
                if l.contains("package") || l.contains("tctl") || l.contains("tdie") || best.is_none() {
                    if l.contains("package") || l.contains("tctl") || l.contains("tdie") {
                        return t.celsius;
                    }
                    best = Some(t.celsius);
                }
            }
            TempKind::Core => {
                core_max = Some(core_max.map(|v: f32| v.max(t.celsius)).unwrap_or(t.celsius));
            }
            _ => {}
        }
    }
    best.or(core_max).unwrap_or(0.0)
}

fn draw_perf_sidebar(f: &mut Frame, app: &App, area: Rect) {
    let items = perf_items(app);
    let rows: Vec<Row> = items.iter().enumerate().map(|(i, (name, val, color))| {
        let selected = i == app.perf_selected;
        let style = if selected {
            Style::default().bg(Color::Rgb(35, 50, 75)).fg(Color::White).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::White)
        };
        let marker = if selected { "▶ " } else { "  " };
        Row::new(vec![
            Cell::from(format!("{}{}", marker, name)).style(Style::default().fg(*color)),
            Cell::from(val.clone()).style(Style::default().fg(Color::Gray)),
        ]).style(style)
    }).collect();
    let table = Table::new(rows, [Constraint::Min(14), Constraint::Length(16)])
        .block(Block::default().borders(Borders::ALL).title(" Resources "))
        .column_spacing(1);
    f.render_widget(table, area);
}

fn draw_perf_detail(f: &mut Frame, app: &App, area: Rect) {
    let idx = app.perf_selected;
    if idx == 0 {
        draw_perf_cpu(f, app, area);
    } else if idx == 1 {
        draw_perf_memory(f, app, area);
    } else {
        let disk_count = app.disks.len();
        let rel = idx - 2;
        if rel < disk_count {
            if let Some(d) = app.disks.get(rel) {
                draw_perf_disk(f, app, area, d);
            }
        } else {
            let net_idx = rel - disk_count;
            if let Some(n) = app.nets.get(net_idx) {
                draw_perf_net(f, app, area, n);
            }
        }
    }
}

fn draw_perf_cpu(f: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(7), Constraint::Min(8), Constraint::Length(7)])
        .split(area);

    let cpu = &app.cpu;
    let title = format!(" CPU - {} ", cpu.brand);
    let temp_v = cpu_temp(app);
    let info_lines = vec![
        Line::from(vec![
            Span::styled("Utilization ", Style::default().fg(Color::Gray)),
            Span::styled(format!("{:.1}%", cpu.total_usage), Style::default().fg(cpu_color(cpu.total_usage)).add_modifier(Modifier::BOLD)),
            Span::raw("    "),
            Span::styled("Cores ", Style::default().fg(Color::Gray)),
            Span::styled(format!("{} logical", cpu.logical_cores), Style::default().fg(Color::White)),
            cpu.physical_cores.map(|p| Span::styled(format!(" / {} physical", p), Style::default().fg(Color::DarkGray))).unwrap_or_else(|| Span::raw("")),
            Span::raw("    "),
            Span::styled("Freq ", Style::default().fg(Color::Gray)),
            Span::styled(cpu.freq_mhz.map(|f| format!("{} MHz", f)).unwrap_or_else(|| "-".to_string()), Style::default().fg(Color::White)),
            Span::raw("    "),
            Span::styled("Temp ", Style::default().fg(Color::Gray)),
            Span::styled(format_temp(temp_v), Style::default().fg(temp_color(temp_v)).add_modifier(Modifier::BOLD)),
        ]),
    ];
    let header = Paragraph::new(info_lines).block(Block::default().borders(Borders::ALL).title(title));
    f.render_widget(header, chunks[0]);

    let history: Vec<u64> = app.history.cpu_total.iter().cloned().collect();
    let title = format!(" Total CPU Usage ({}s) ", history.len());
    let spark = Sparkline::default()
        .block(Block::default().borders(Borders::ALL).title(title))
        .data(&history)
        .max(100)
        .style(Style::default().fg(Color::Cyan));
    f.render_widget(spark, chunks[1]);

    draw_core_bars(f, app, chunks[2]);
}

fn draw_core_bars(f: &mut Frame, app: &App, area: Rect) {
    let cores = &app.cpu.per_core;
    if cores.is_empty() {
        f.render_widget(Block::default().borders(Borders::ALL).title(" Per-core "), area);
        return;
    }
    let inner = Block::default().borders(Borders::ALL).title(" Per-core usage & temperature ");
    let inner_area = inner.inner(area);
    f.render_widget(inner, area);

    let n = cores.len();
    let cols = if n <= 4 { n } else if n <= 8 { 4 } else if n <= 16 { 4 } else { 8 };
    let rows_count = (n + cols - 1) / cols;
    let row_constraints: Vec<Constraint> = (0..rows_count).map(|_| Constraint::Ratio(1, rows_count as u32)).collect();
    let row_chunks = Layout::default().direction(Direction::Vertical).constraints(row_constraints).split(inner_area);

    let mut core_temps: std::collections::HashMap<usize, f32> = std::collections::HashMap::new();
    for t in &app.temps {
        if t.kind == TempKind::Core {
            let l = t.label.to_lowercase();
            if let Some(pos) = l.find("core") {
                let rest = l[pos+4..].trim();
                let num: String = rest.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(id) = num.parse::<usize>() {
                    core_temps.insert(id, t.celsius);
                }
            }
        }
    }

    for (r, row_area) in row_chunks.iter().enumerate() {
        let col_constraints: Vec<Constraint> = (0..cols).map(|_| Constraint::Ratio(1, cols as u32)).collect();
        let col_chunks = Layout::default().direction(Direction::Horizontal).constraints(col_constraints).split(*row_area);
        for cidx in 0..cols {
            let idx = r * cols + cidx;
            if idx >= n { break; }
            let core = &cores[idx];
            let temp = core_temps.get(&core.id).cloned();
            let label = match temp {
                Some(t) => format!("C{} {:>4.0}% {:>3.0}°C", core.id, core.usage, t),
                None => format!("C{} {:>4.0}%", core.id, core.usage),
            };
            let color = temp.map(temp_color).unwrap_or_else(|| cpu_color(core.usage));
            let gauge = Gauge::default()
                .gauge_style(Style::default().fg(color).bg(Color::Rgb(30, 30, 30)))
                .ratio((core.usage.clamp(0.0, 100.0) / 100.0) as f64)
                .label(Span::styled(label, Style::default().fg(Color::White).add_modifier(Modifier::BOLD)));
            f.render_widget(gauge, col_chunks[cidx]);
        }
    }
}

fn draw_perf_memory(f: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(7), Constraint::Min(6), Constraint::Length(8)])
        .split(area);

    let m = &app.memory;
    let used_pct = pct(m.used_kib, m.total_kib);
    let info = vec![
        Line::from(vec![
            Span::styled("In use ", Style::default().fg(Color::Gray)),
            Span::styled(format!("{} ({:.1}%)", fmt_kib(m.used_kib), used_pct), Style::default().fg(mem_color(used_pct)).add_modifier(Modifier::BOLD)),
            Span::raw("    "),
            Span::styled("Available ", Style::default().fg(Color::Gray)),
            Span::styled(fmt_kib(m.available_kib), Style::default().fg(Color::Green)),
            Span::raw("    "),
            Span::styled("Total ", Style::default().fg(Color::Gray)),
            Span::styled(fmt_kib(m.total_kib), Style::default().fg(Color::White)),
        ]),
        Line::from(vec![
            Span::styled("Free ", Style::default().fg(Color::Gray)),
            Span::styled(fmt_kib(m.free_kib), Style::default().fg(Color::Green)),
            Span::raw("    "),
            Span::styled("Buffers/Cached ", Style::default().fg(Color::Gray)),
            Span::styled(format!("{} / {}", fmt_kib(m.buffers_kib), fmt_kib(m.cached_kib)), Style::default().fg(Color::Cyan)),
            Span::raw("    "),
            Span::styled("Swap ", Style::default().fg(Color::Gray)),
            Span::styled(format!("{} / {}", fmt_kib(m.swap_used_kib), fmt_kib(m.swap_total_kib)), Style::default().fg(Color::Yellow)),
        ]),
    ];
    f.render_widget(Paragraph::new(info).block(Block::default().borders(Borders::ALL).title(" Memory ")), chunks[0]);

    let history: Vec<u64> = app.history.mem_used_pct.iter().cloned().collect();
    let title = format!(" Memory Usage ({}s) ", history.len());
    let spark = Sparkline::default()
        .block(Block::default().borders(Borders::ALL).title(title))
        .data(&history)
        .max(100)
        .style(Style::default().fg(Color::Magenta));
    f.render_widget(spark, chunks[1]);

    let gauge = Gauge::default()
        .block(Block::default().borders(Borders::ALL).title(" Memory composition "))
        .gauge_style(Style::default().fg(Color::Magenta).bg(Color::Rgb(30, 30, 30)))
        .ratio((used_pct.clamp(0.0, 100.0) / 100.0) as f64)
        .label(format!("Used {} / {} ({:.1}%) | Available {}", fmt_kib(m.used_kib), fmt_kib(m.total_kib), used_pct, fmt_kib(m.available_kib)));
    f.render_widget(gauge, chunks[2]);
}

fn draw_perf_disk(f: &mut Frame, _app: &App, area: Rect, d: &crate::types::DiskInfo) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(8), Constraint::Length(5), Constraint::Min(4)])
        .split(area);
    let kind = if d.kind_label.is_empty() {
        match d.rotational { Some(true) => "HDD".to_string(), Some(false) => "SSD".to_string(), None => "Disk".to_string() }
    } else {
        d.kind_label.clone()
    };
    let model = if d.model.is_empty() { "(unknown model)".to_string() } else { d.model.clone() };
    let usage_pct = if d.total_bytes > 0 { (d.used_bytes as f64 / d.total_bytes as f64) * 100.0 } else { 0.0 };
    let lines = vec![
        Line::from(vec![Span::styled("Device ", Style::default().fg(Color::Gray)), Span::styled(&d.name, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)), Span::raw("    "), Span::styled("Model ", Style::default().fg(Color::Gray)), Span::styled(model, Style::default().fg(Color::White))]),
        Line::from(vec![Span::styled("Type ", Style::default().fg(Color::Gray)), Span::styled(kind, Style::default().fg(Color::Yellow)), Span::raw("    "), Span::styled("Size ", Style::default().fg(Color::Gray)), Span::styled(fmt_bytes(d.size_bytes), Style::default().fg(Color::White)), Span::raw("    "), Span::styled("FS ", Style::default().fg(Color::Gray)), Span::styled(if d.fs_type.is_empty() { "-" } else { &d.fs_type }, Style::default().fg(Color::White))]),
        Line::from(vec![Span::styled("Mount ", Style::default().fg(Color::Gray)), Span::styled(&d.mount_point, Style::default().fg(Color::Green))]),
        Line::from(vec![Span::styled("Read ", Style::default().fg(Color::Gray)), Span::styled(fmt_bps(d.read_rate_bps), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)), Span::raw("    "), Span::styled("Write ", Style::default().fg(Color::Gray)), Span::styled(fmt_bps(d.write_rate_bps), Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)), Span::raw("    "), Span::styled("Total read ", Style::default().fg(Color::Gray)), Span::styled(fmt_bytes(d.read_bytes), Style::default().fg(Color::DarkGray)), Span::raw("  "), Span::styled("Total written ", Style::default().fg(Color::Gray)), Span::styled(fmt_bytes(d.write_bytes), Style::default().fg(Color::DarkGray))]),
    ];
    f.render_widget(Paragraph::new(lines).block(Block::default().borders(Borders::ALL).title(format!(" Disk {} ", d.name))).wrap(Wrap { trim: true }), chunks[0]);

    let gauge = Gauge::default()
        .block(Block::default().borders(Borders::ALL).title(" Capacity "))
        .gauge_style(Style::default().fg(Color::Magenta).bg(Color::Rgb(30,30,30)))
        .ratio((usage_pct.clamp(0.0, 100.0) / 100.0) as f64)
        .label(if d.total_bytes > 0 { format!("{} / {} ({:.1}%)", fmt_bytes(d.used_bytes), fmt_bytes(d.total_bytes), usage_pct) } else { "No mounted volume".to_string() });
    f.render_widget(gauge, chunks[1]);

    let hint = Paragraph::new("Tip: select a disk from the left list. Per-disk I/O rates are sampled from /proc/diskstats (Linux). On Windows rates may be unavailable.")
        .style(Style::default().fg(Color::DarkGray))
        .block(Block::default().borders(Borders::ALL).title(" Notes "))
        .wrap(Wrap { trim: true });
    f.render_widget(hint, chunks[2]);
}

fn draw_perf_net(f: &mut Frame, _app: &App, area: Rect, n: &crate::types::NetInfo) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(9), Constraint::Min(5)])
        .split(area);
    let chip = if !n.chip.is_empty() { n.chip.clone() } else if !n.driver.is_empty() { format!("driver: {}", n.driver) } else { "(unknown adapter)".to_string() };
    let speed = n.speed_mbps.map(|s| format!("{} Mbps", s)).unwrap_or_else(|| "-".to_string());
    let mtu = n.mtu.map(|m| m.to_string()).unwrap_or_else(|| "-".to_string());
    let lines = vec![
        Line::from(vec![Span::styled("Interface ", Style::default().fg(Color::Gray)), Span::styled(&n.name, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)), Span::raw("    "), Span::styled("Type ", Style::default().fg(Color::Gray)), Span::styled(n.kind.label(), Style::default().fg(Color::Yellow)), Span::raw("    "), Span::styled("State ", Style::default().fg(Color::Gray)), Span::styled(&n.operstate, Style::default().fg(if n.operstate == "up" { Color::Green } else { Color::Red }))]),
        Line::from(vec![Span::styled("Name/Chip ", Style::default().fg(Color::Gray)), Span::styled(chip, Style::default().fg(Color::White))]),
        Line::from(vec![Span::styled("Driver ", Style::default().fg(Color::Gray)), Span::styled(if n.driver.is_empty() { "-" } else { &n.driver }, Style::default().fg(Color::White)), Span::raw("    "), Span::styled("MAC ", Style::default().fg(Color::Gray)), Span::styled(&n.mac, Style::default().fg(Color::White))]),
        Line::from(vec![Span::styled("Speed ", Style::default().fg(Color::Gray)), Span::styled(speed, Style::default().fg(Color::White)), Span::raw("    "), Span::styled("MTU ", Style::default().fg(Color::Gray)), Span::styled(mtu, Style::default().fg(Color::White))]),
        Line::from(vec![Span::styled("Download ", Style::default().fg(Color::Gray)), Span::styled(fmt_bps(n.rx_rate_bps), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)), Span::raw("    "), Span::styled("Upload ", Style::default().fg(Color::Gray)), Span::styled(fmt_bps(n.tx_rate_bps), Style::default().fg(Color::Blue).add_modifier(Modifier::BOLD))]),
        Line::from(vec![Span::styled("Total RX ", Style::default().fg(Color::Gray)), Span::styled(fmt_bytes(n.rx_bytes), Style::default().fg(Color::DarkGray)), Span::raw("    "), Span::styled("Total TX ", Style::default().fg(Color::Gray)), Span::styled(fmt_bytes(n.tx_bytes), Style::default().fg(Color::DarkGray)), Span::raw("    "), Span::styled("Packets RX/TX ", Style::default().fg(Color::Gray)), Span::styled(format!("{} / {}", n.rx_packets, n.tx_packets), Style::default().fg(Color::DarkGray))]),
    ];
    f.render_widget(Paragraph::new(lines).block(Block::default().borders(Borders::ALL).title(format!(" Network {} ", n.name))).wrap(Wrap { trim: true }), chunks[0]);

    let note = Paragraph::new("Wi-Fi/Ethernet chip name is read from sysfs on Linux. On Windows, adapter details may be limited depending on available system data.")
        .style(Style::default().fg(Color::DarkGray))
        .block(Block::default().borders(Borders::ALL).title(" Notes "))
        .wrap(Wrap { trim: true });
    f.render_widget(note, chunks[1]);
}

fn draw_disks(f: &mut Frame, app: &App, area: Rect) {
    let rows = app.disks.iter().enumerate().map(|(i, d)| {
        let selected = i == app.disk_selected;
        let style = if selected { Style::default().bg(Color::Rgb(40,60,90)).add_modifier(Modifier::BOLD) } else { Style::default() };
        let kind = if d.kind_label.is_empty() {
            match d.rotational { Some(true) => "HDD".to_string(), Some(false) => "SSD".to_string(), None => "-".to_string() }
        } else {
            d.kind_label.clone()
        };
        let usage = if d.total_bytes > 0 { format!("{:.0}%", (d.used_bytes as f64 / d.total_bytes as f64) * 100.0) } else { "-".to_string() };
        let cap = if d.total_bytes > 0 { format!("{} / {}", fmt_bytes(d.used_bytes), fmt_bytes(d.total_bytes)) } else { fmt_bytes(d.size_bytes) };
        Row::new(vec![
            Cell::from(d.name.clone()).style(Style::default().fg(Color::Cyan)),
            Cell::from(truncate(&d.model, 28)).style(Style::default().fg(Color::White)),
            Cell::from(kind).style(Style::default().fg(Color::Yellow)),
            Cell::from(cap).style(Style::default().fg(Color::Magenta)),
            Cell::from(usage),
            Cell::from(fmt_bps(d.read_rate_bps)).style(Style::default().fg(Color::Green)),
            Cell::from(fmt_bps(d.write_rate_bps)).style(Style::default().fg(Color::Red)),
            Cell::from(if d.fs_type.is_empty() { "-" } else { &d.fs_type }.to_string()).style(Style::default().fg(Color::DarkGray)),
            Cell::from(truncate(&d.mount_point, 28)).style(Style::default().fg(Color::Gray)),
        ]).style(style)
    });
    let table = Table::new(rows, [
        Constraint::Length(10), Constraint::Length(28), Constraint::Length(10), Constraint::Length(20), Constraint::Length(6),
        Constraint::Length(12), Constraint::Length(12), Constraint::Length(10), Constraint::Min(10),
    ])
    .header(Row::new(["Device","Model","Type","Capacity/Used","Use%","Read/s","Write/s","FS","Mount"]).style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
    .block(Block::default().borders(Borders::ALL).title(" Disks / SSDs "))
    .column_spacing(1);
    f.render_widget(table, area);
}

fn draw_network(f: &mut Frame, app: &App, area: Rect) {
    let rows = app.nets.iter().enumerate().map(|(i, n)| {
        let selected = i == app.net_selected;
        let style = if selected { Style::default().bg(Color::Rgb(40,60,90)).add_modifier(Modifier::BOLD) } else { Style::default() };
        let kind_color = match n.kind { NetKind::Wifi => Color::Green, NetKind::Ethernet => Color::Blue, NetKind::Loopback => Color::DarkGray, _ => Color::Gray };
        let chip = if !n.chip.is_empty() { n.chip.clone() } else { n.driver.clone() };
        let speed = n.speed_mbps.map(|s| format!("{} Mbps", s)).unwrap_or_else(|| "-".to_string());
        Row::new(vec![
            Cell::from(n.name.clone()).style(Style::default().fg(Color::Cyan)),
            Cell::from(n.kind.label().to_string()).style(Style::default().fg(kind_color)),
            Cell::from(truncate(&chip, 30)).style(Style::default().fg(Color::White)),
            Cell::from(n.operstate.clone()).style(Style::default().fg(if n.operstate=="up"{Color::Green}else{Color::Red})),
            Cell::from(speed),
            Cell::from(fmt_bps(n.rx_rate_bps)).style(Style::default().fg(Color::Green)),
            Cell::from(fmt_bps(n.tx_rate_bps)).style(Style::default().fg(Color::Blue)),
            Cell::from(fmt_bytes(n.rx_bytes)).style(Style::default().fg(Color::DarkGray)),
            Cell::from(fmt_bytes(n.tx_bytes)).style(Style::default().fg(Color::DarkGray)),
            Cell::from(n.mac.clone()).style(Style::default().fg(Color::DarkGray)),
        ]).style(style)
    });
    let table = Table::new(rows, [
        Constraint::Length(12), Constraint::Length(9), Constraint::Length(30), Constraint::Length(8), Constraint::Length(10),
        Constraint::Length(12), Constraint::Length(12), Constraint::Length(10), Constraint::Length(10), Constraint::Min(17),
    ])
    .header(Row::new(["Iface","Type","Chip / Adapter","State","Speed","Down/s","Up/s","Total RX","Total TX","MAC"]).style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
    .block(Block::default().borders(Borders::ALL).title(" Network Interfaces (Wi-Fi / Ethernet) "))
    .column_spacing(1);
    f.render_widget(table, area);
}

fn draw_system(f: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(8), Constraint::Min(6)])
        .split(area);
    let sys = &app.system;
    let m = &app.memory;
    let cpu_t = cpu_temp(app);
    let lines = vec![
        Line::from(vec![Span::styled("Host: ", Style::default().fg(Color::Gray)), Span::styled(&sys.hostname, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)), Span::raw("    "), Span::styled("OS: ", Style::default().fg(Color::Gray)), Span::styled(&sys.os_name, Style::default().fg(Color::White))]),
        Line::from(vec![Span::styled("Kernel: ", Style::default().fg(Color::Gray)), Span::styled(&sys.kernel, Style::default().fg(Color::White)), Span::raw("    "), Span::styled("Uptime: ", Style::default().fg(Color::Gray)), Span::styled(fmt_uptime(sys.uptime_secs), Style::default().fg(Color::Green))]),
        Line::from(vec![Span::styled("CPU: ", Style::default().fg(Color::Gray)), Span::styled(&sys.cpu_brand, Style::default().fg(Color::Yellow)), Span::raw("    "), Span::styled("Cores: ", Style::default().fg(Color::Gray)), Span::styled(format!("{} logical / {} physical", app.cpu.logical_cores, app.cpu.physical_cores.map(|v| v.to_string()).unwrap_or_else(|| "?".to_string())), Style::default().fg(Color::White))]),
        Line::from(vec![Span::styled("Memory: ", Style::default().fg(Color::Gray)), Span::styled(format!("{} / {} ({:.1}%)", fmt_kib(m.used_kib), fmt_kib(m.total_kib), pct(m.used_kib, m.total_kib)), Style::default().fg(Color::Magenta)), Span::raw("    "), Span::styled("Swap: ", Style::default().fg(Color::Gray)), Span::styled(format!("{} / {}", fmt_kib(m.swap_used_kib), fmt_kib(m.swap_total_kib)), Style::default().fg(Color::Yellow))]),
        Line::from(vec![Span::styled("Processes: ", Style::default().fg(Color::Gray)), Span::styled(format!("{}", app.procs_all.len()), Style::default().fg(Color::White)), Span::raw("    "), Span::styled("CPU Temp: ", Style::default().fg(Color::Gray)), Span::styled(format_temp(cpu_t), Style::default().fg(temp_color(cpu_t)).add_modifier(Modifier::BOLD))]),
    ];
    f.render_widget(Paragraph::new(lines).block(Block::default().borders(Borders::ALL).title(" System ")).wrap(Wrap { trim: true }), chunks[0]);

    let rows = app.temps.iter().map(|t| {
        let kind = match t.kind { TempKind::Cpu => "CPU", TempKind::Core => "Core", TempKind::Gpu => "GPU", TempKind::Disk => "Disk", TempKind::Other => "Other" };
        let max = t.max_celsius.map(|v| format!("{:.1}°C", v)).unwrap_or_else(|| "-".to_string());
        let crit = t.crit_celsius.map(|v| format!("{:.1}°C", v)).unwrap_or_else(|| "-".to_string());
        let color = temp_color(t.celsius);
        Row::new(vec![
            Cell::from(t.label.clone()).style(Style::default().fg(Color::White)),
            Cell::from(kind).style(Style::default().fg(Color::Cyan)),
            Cell::from(format!("{:.1}°C", t.celsius)).style(Style::default().fg(color).add_modifier(Modifier::BOLD)),
            Cell::from(max).style(Style::default().fg(Color::Yellow)),
            Cell::from(crit).style(Style::default().fg(Color::Red)),
            Cell::from(t.sensor.clone()).style(Style::default().fg(Color::DarkGray)),
        ])
    });
    let table = Table::new(rows, [
        Constraint::Min(24), Constraint::Length(8), Constraint::Length(10), Constraint::Length(10), Constraint::Length(10), Constraint::Length(16),
    ])
    .header(Row::new(["Sensor / Label","Kind","Temp","Max","Critical","Source"]).style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
    .block(Block::default().borders(Borders::ALL).title(" Temperatures (CPU / cores / GPU / disk) — yellow >70°C, red >85°C "))
    .column_spacing(1);
    f.render_widget(table, area);
}

fn draw_confirm_modal(f: &mut Frame, app: &App, area: Rect) {
    let Some(k) = &app.kill_confirm else { return; };
    let text = vec![
        Line::from(""),
        Line::from(Span::styled("Confirm process termination", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))),
        Line::from(""),
        Line::from(vec![
            Span::styled("Terminate ", Style::default().fg(Color::White)),
            Span::styled(format!("{}", k.name), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::styled(format!(" (PID: {})?", k.pid), Style::default().fg(Color::White)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("Signal: ", Style::default().fg(Color::Gray)),
            Span::styled(if k.force { "FORCE (KILL/TerminateProcess)" } else { "TERM (graceful) / TerminateProcess on Windows" }, Style::default().fg(if k.force { Color::Red } else { Color::Yellow })),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("[y/Y] ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            Span::styled("confirm    ", Style::default().fg(Color::Gray)),
            Span::styled("[n/N/Esc] ", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
            Span::styled("cancel", Style::default().fg(Color::Gray)),
        ]),
    ];
    let block = Block::default().borders(Borders::ALL).title(" Kill Process ").style(Style::default().bg(Color::Rgb(40, 20, 20)));
    let para = Paragraph::new(text).block(block).alignment(Alignment::Center).wrap(Wrap { trim: true });
    let area = centered_rect(60, 30, area);
    f.render_widget(Clear, area);
    f.render_widget(para, area);
}

fn draw_help_modal(f: &mut Frame, area: Rect) {
    let lines = vec![
        Line::from(Span::styled("lstat - keyboard shortcuts", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))),
        Line::from(""),
        Line::from(vec![Span::styled("Global", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))]),
        Line::from("  1-5 / Tab / BackTab      Switch tabs (Processes/Performance/Disks/Network/System)"),
        Line::from("  ← / →                    Prev/Next tab (or sort column in Processes)"),
        Line::from("  F5                       Refresh now"),
        Line::from("  ? / F1                   Toggle this help"),
        Line::from("  q / Esc / Ctrl+C         Quit"),
        Line::from(""),
        Line::from(vec![Span::styled("Processes", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))]),
        Line::from("  ↑/↓ or j/k               Move selection"),
        Line::from("  PgUp/PgDn/Home/End       Fast navigation"),
        Line::from("  ← / →                    Change sort column"),
        Line::from("  s                        Toggle sort direction (asc/desc)"),
        Line::from("  /                        Live filter (name/pid/command/user)"),
        Line::from("  Enter (in filter)        Apply filter and keep browsing"),
        Line::from("  Esc (in filter)          Clear filter"),
        Line::from("  x / F9                   Terminate selected process (confirm)"),
        Line::from("  K                        Force kill selected process (confirm)"),
        Line::from(""),
        Line::from(vec![Span::styled("CLI", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))]),
        Line::from("  lstat --interval 500     Refresh interval in milliseconds"),
        Line::from("  lstat --tab 2            Start on tab (1-5 or name)"),
        Line::from(""),
        Line::from(Span::styled("Press Esc or ? to close", Style::default().fg(Color::DarkGray))),
    ];
    let block = Block::default().borders(Borders::ALL).title(" Help ").style(Style::default().bg(Color::Rgb(20, 25, 40)));
    let para = Paragraph::new(lines).block(block).alignment(Alignment::Left).wrap(Wrap { trim: false });
    let area = centered_rect(78, 70, area);
    f.render_widget(Clear, area);
    f.render_widget(para, area);
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

fn fmt_kib(kib: u64) -> String {
    let bytes = kib as f64 * 1024.0;
    fmt_bytes(bytes as u64)
}

fn fmt_bytes(b: u64) -> String {
    const K: f64 = 1024.0;
    let b = b as f64;
    if b >= K*K*K*K { format!("{:.1} TiB", b/(K*K*K*K)) }
    else if b >= K*K*K { format!("{:.1} GiB", b/(K*K*K)) }
    else if b >= K*K { format!("{:.1} MiB", b/(K*K)) }
    else if b >= K { format!("{:.1} KiB", b/K) }
    else { format!("{} B", b as u64) }
}

fn fmt_bps(bps: f64) -> String {
    const K: f64 = 1024.0;
    if bps >= K*K*K { format!("{:.1} GB/s", bps/(K*K*K)) }
    else if bps >= K*K { format!("{:.1} MB/s", bps/(K*K)) }
    else if bps >= K { format!("{:.1} KB/s", bps/K) }
    else { format!("{:.0} B/s", bps) }
}

fn fmt_uptime(secs: u64) -> String {
    let d = secs / 86400;
    let h = (secs % 86400) / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if d > 0 { format!("{}d {:02}h {:02}m {:02}s", d,h,m,s) }
    else { format!("{:02}h {:02}m {:02}s", h,m,s) }
}

fn pct(used: u64, total: u64) -> f32 {
    if total == 0 { 0.0 } else { (used as f32 / total as f32) * 100.0 }
}

fn cpu_color(v: f32) -> Color {
    if v >= 85.0 { Color::Red } else if v >= 60.0 { Color::Yellow } else { Color::Green }
}
fn mem_color(v: f32) -> Color {
    if v >= 90.0 { Color::Red } else if v >= 70.0 { Color::Yellow } else { Color::Magenta }
}
fn temp_color(v: f32) -> Color {
    if v <= 0.0 { Color::DarkGray } else if v >= 85.0 { Color::Red } else if v >= 70.0 { Color::Yellow } else { Color::Green }
}
fn format_temp(v: f32) -> String {
    if v <= 0.0 { "-".to_string() } else { format!("{:.1}°C", v) }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max { return s.to_string(); }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn sort_label(k: SortKey, desc: bool) -> String {
    let name = match k { SortKey::Cpu => "CPU", SortKey::Mem => "Memory", SortKey::Pid => "PID", SortKey::Name => "Name" };
    format!("{} {}", name, if desc { "↓" } else { "↑" })
}
