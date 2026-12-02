//! data.rs - pulse's sampler: reads /proc and keeps the history.
//! See main.rs for the user interface.
//!
//! `Data::proc_root` is "/proc" except in tests, which point it at a
//! captured snapshot ($PULSE_PROC).

use crate::sys;
use std::cmp::Ordering;
use std::collections::HashMap;

pub const HIST: usize = 512; // history samples kept for graphs
pub const MAXPROC: usize = 512;
pub const MAXCPU: usize = 8; // cores tracked individually

#[derive(Clone, Copy, PartialEq)]
pub enum SortKey {
    Cpu,
    Mem,
    Pid,
    Name,
}

impl SortKey {
    /// The s key cycles cpu, mem, pid, name.
    pub fn next(self) -> SortKey {
        match self {
            SortKey::Cpu => SortKey::Mem,
            SortKey::Mem => SortKey::Pid,
            SortKey::Pid => SortKey::Name,
            SortKey::Name => SortKey::Cpu,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            SortKey::Cpu => "cpu",
            SortKey::Mem => "mem",
            SortKey::Pid => "pid",
            SortKey::Name => "name",
        }
    }
}

pub struct Proc {
    pub pid: i32,
    /// At most 23 bytes, cut as C cuts it (maybe inside a UTF-8 sequence).
    pub name: Vec<u8>,
    pub state: u8,
    pub threads: i32,
    pub rss_kb: u64,
    pub ticks: u64, // CPU time, user and system
    pub cpu_pm: i32, // permille of one core (can exceed 1000)
}

/// A history of HIST samples, newest last.
pub struct Hist {
    pub v: Vec<u32>,
}

impl Hist {
    fn new() -> Hist {
        Hist { v: vec![0; HIST] }
    }

    fn push(&mut self, x: u32) {
        // tinyrust gap G252: no <[T]>::copy_within; rotate_left does the same here
        self.v.rotate_left(1);
        self.v[HIST - 1] = x;
    }
}

pub struct Data {
    pub proc_root: String,
    pub uts: sys::Uts,
    pub ncpu: i32,

    pub cpu_pm: i32, // permille
    pub usr_pm: i32,
    pub sys_pm: i32,
    pub irq_pm: i32,
    pub io_pm: i32,
    pub core_pm: [i32; MAXCPU], // per-core busy, permille
    pub ncore: usize,           // cores in core_pm/h_core (<= MAXCPU)
    pub ctxt_rate: u64,
    pub intr_rate: u64,
    pub load: [String; 3],
    pub tasks_running: i32,
    pub tasks_total: i32,
    pub uptime_s: u64,

    pub mem_total: u64,
    pub mem_free: u64,
    pub mem_avail: u64,
    pub mem_buffers: u64,
    pub mem_cached: u64,
    pub mem_used: u64,
    pub mem_used_pm: i32,

    pub net_name: String,
    pub rx_cur: u64,
    pub tx_cur: u64,
    pub rx_rate: u64,
    pub tx_rate: u64,

    pub disk_name: String,
    pub rd_rate: u64,
    pub wr_rate: u64,
    pub disk_busy_pm: i32,
    pub fs_total: u64,
    pub fs_used: u64,

    pub h_cpu: Hist,
    pub h_mem: Hist,
    pub h_rx: Hist,
    pub h_tx: Hist,
    pub h_disk: Hist,
    pub h_core: Vec<Hist>, // MAXCPU of them
    pub h_count: usize,

    pub procs: Vec<Proc>,
    pub page_kb: u64,
    pub sort_key: SortKey,
    pub sort_rev: bool,
    pub sel: usize,
    pub sel_pid: Option<i32>,

    // sampler-private state
    cpu_prev: [u64; 8],
    cpu_cur: [u64; 8],
    cpu_delta: u64,
    core_busy: [u64; MAXCPU],
    core_tot: [u64; MAXCPU],
    ctxt_prev: u64,
    ctxt_cur: u64,
    intr_prev: u64,
    intr_cur: u64,
    rx_prev: u64,
    tx_prev: u64,
    rd_prev: u64,
    wr_prev: u64,
    busy_prev: u64,
    rd_cur: u64,
    wr_cur: u64,
    busy_cur: u64,
    primed: bool,
    last_sample_us: i64,
    sample_dt_us: i64,
}

/// Up to out.len() unsigned numbers from s, as sscanf's "%llu %llu ..."
/// reads them: each after optional blanks, stopping at the first that
/// isn't one. Returns how many it read.
fn scan_u64s(s: &[u8], out: &mut [u64]) -> usize {
    let mut i = 0;
    let mut n = 0;
    while n < out.len() {
        while i < s.len() && (s[i] == b' ' || s[i] == b'\t') {
            i += 1;
        }
        let start = i;
        let mut v: u64 = 0;
        while i < s.len() && s[i].is_ascii_digit() {
            v = v.wrapping_mul(10).wrapping_add((s[i] - b'0') as u64);
            i += 1;
        }
        if i == start {
            break;
        }
        out[n] = v;
        n += 1;
    }
    n
}

/// The first number in s (0 if there is none), as sscanf("%lu").
fn scan_u64(s: &[u8]) -> u64 {
    let mut v = [0u64; 1];
    scan_u64s(s, &mut v);
    v[0]
}

/// A whitespace-separated field parsed as a (signed) decimal integer.
fn int_field(f: Option<&[u8]>) -> Option<i64> {
    let f = f?;
    let (neg, digits) = match f.first() {
        Some(&b'-') => (true, &f[1..]),
        Some(&b'+') => (false, &f[1..]),
        _ => (false, f),
    };
    if digits.is_empty() || !digits.iter().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let v = sys::atoi(digits);
    Some(if neg { -v } else { v })
}

fn fields(s: &[u8]) -> impl Iterator<Item = &[u8]> {
    s.split(|c| *c == b' ' || *c == b'\t').filter(|f| !f.is_empty())
}

/// The lines of a /proc file, up to the first empty one (as C's
/// `while (line && *line)`).
fn lines(buf: &[u8]) -> impl Iterator<Item = &[u8]> {
    buf.split(|c| *c == b'\n').take_while(|l| !l.is_empty())
}

/// At most max bytes of s, as a String.
fn clip(s: &[u8], max: usize) -> String {
    let n = if s.len() > max { max } else { s.len() };
    // tinyrust gap G253: from_utf8_lossy returns String, not Cow<str>, so
    // .into_owned() is missing; to_string() works on both
    String::from_utf8_lossy(&s[..n]).to_string()
}

pub fn fmt_bytes(b: u64) -> String {
    const UNITS: &[u8] = b"BKMGT";
    let mut v = b.wrapping_mul(10); // tenths of a unit
    let mut u = 0;
    while v >= 10240 && u < 4 {
        v /= 1024;
        u += 1;
    }
    // v < 10240 here unless u hit the top unit, so 32 bits are enough.
    let t: u32 = if v > 0xFFFF_FFFF { 0xFFFF_FFFF } else { v as u32 };
    if u == 0 {
        format!("{}B", t / 10)
    } else if t < 100 {
        format!("{}.{}{}", t / 10, t % 10, UNITS[u] as char)
    } else {
        format!("{}{}", t / 10, UNITS[u] as char)
    }
}

impl Data {
    pub fn new(proc_root: String) -> Data {
        let mut h_core = Vec::new();
        for _ in 0..MAXCPU {
            h_core.push(Hist::new());
        }
        Data {
            proc_root,
            uts: sys::uname(),
            ncpu: 1,
            cpu_pm: 0,
            usr_pm: 0,
            sys_pm: 0,
            irq_pm: 0,
            io_pm: 0,
            core_pm: [0; MAXCPU],
            ncore: 0,
            ctxt_rate: 0,
            intr_rate: 0,
            load: [String::new(), String::new(), String::new()],
            tasks_running: 0,
            tasks_total: 0,
            uptime_s: 0,
            mem_total: 0,
            mem_free: 0,
            mem_avail: 0,
            mem_buffers: 0,
            mem_cached: 0,
            mem_used: 0,
            mem_used_pm: 0,
            net_name: String::new(),
            rx_cur: 0,
            tx_cur: 0,
            rx_rate: 0,
            tx_rate: 0,
            disk_name: String::new(),
            rd_rate: 0,
            wr_rate: 0,
            disk_busy_pm: 0,
            fs_total: 0,
            fs_used: 0,
            h_cpu: Hist::new(),
            h_mem: Hist::new(),
            h_rx: Hist::new(),
            h_tx: Hist::new(),
            h_disk: Hist::new(),
            h_core,
            h_count: 0,
            procs: Vec::new(),
            page_kb: 4,
            sort_key: SortKey::Cpu,
            sort_rev: false,
            sel: 0,
            sel_pid: None,
            cpu_prev: [0; 8],
            cpu_cur: [0; 8],
            cpu_delta: 0,
            core_busy: [0; MAXCPU],
            core_tot: [0; MAXCPU],
            ctxt_prev: 0,
            ctxt_cur: 0,
            intr_prev: 0,
            intr_cur: 0,
            rx_prev: 0,
            tx_prev: 0,
            rd_prev: 0,
            wr_prev: 0,
            busy_prev: 0,
            rd_cur: 0,
            wr_cur: 0,
            busy_cur: 0,
            primed: false,
            last_sample_us: 0,
            sample_dt_us: 0,
        }
    }

    fn read(&self, name: &str, n: usize) -> Option<Vec<u8>> {
        sys::read_file(&format!("{}/{}", self.proc_root, name), n)
    }

    fn rate(&self, cur: u64, prev: u64) -> u64 {
        if self.sample_dt_us <= 0 || cur < prev {
            return 0;
        }
        (cur - prev) * 1000000 / self.sample_dt_us as u64
    }

    /// One "cpuN ..." line of /proc/stat (s starts just past "cpu").
    fn sample_core(&mut self, i: usize, s: &[u8]) {
        let mut v = [0u64; 8];
        let digits = s.iter().take_while(|c| c.is_ascii_digit()).count();
        scan_u64s(&s[digits..], &mut v);
        let tot: u64 = v.iter().sum();
        let busy = tot - v[3] - v[4];
        let dt = tot.wrapping_sub(self.core_tot[i]);
        let db = busy.wrapping_sub(self.core_busy[i]);
        self.core_pm[i] = if self.core_tot[i] != 0 && tot > self.core_tot[i] && busy >= self.core_busy[i] {
            (db * 1000 / dt) as i32
        } else {
            0
        };
        if self.core_pm[i] > 1000 {
            self.core_pm[i] = 1000;
        }
        self.core_tot[i] = tot;
        self.core_busy[i] = busy;
    }

    fn sample_cpu(&mut self) {
        self.cpu_prev = self.cpu_cur;
        self.ctxt_prev = self.ctxt_cur;
        self.intr_prev = self.intr_cur;
        let buf = self.read("stat", 8192).unwrap_or_default();

        let mut ncpu = 0;
        for line in lines(&buf) {
            if line.starts_with(b"cpu ") {
                scan_u64s(&line[4..], &mut self.cpu_cur);
            } else if line.starts_with(b"cpu") && line.len() > 3 && line[3].is_ascii_digit() {
                if ncpu < MAXCPU {
                    self.sample_core(ncpu, &line[3..]);
                }
                ncpu += 1;
            } else if line.starts_with(b"intr ") {
                // tinyrust gap G254: no std::slice::from_mut; a one-element array instead
                let mut v = [self.intr_cur];
                scan_u64s(&line[5..], &mut v);
                self.intr_cur = v[0];
            } else if line.starts_with(b"ctxt ") {
                let mut v = [self.ctxt_cur];
                scan_u64s(&line[5..], &mut v);
                self.ctxt_cur = v[0];
            }
        }
        if ncpu == 0 {
            ncpu = 1;
        }
        self.ncpu = ncpu as i32;
        self.ncore = if ncpu < MAXCPU { ncpu } else { MAXCPU };

        let mut d = [0u64; 8];
        let mut tot = 0;
        for i in 0..8 {
            d[i] = self.cpu_cur[i].wrapping_sub(self.cpu_prev[i]);
            tot += d[i];
        }
        self.cpu_delta = tot;
        if tot > 0 {
            self.cpu_pm = ((tot - d[3] - d[4]) * 1000 / tot) as i32;
            self.usr_pm = ((d[0] + d[1]) * 1000 / tot) as i32;
            self.sys_pm = (d[2] * 1000 / tot) as i32;
            self.irq_pm = ((d[5] + d[6]) * 1000 / tot) as i32;
            self.io_pm = (d[4] * 1000 / tot) as i32;
        }
        self.ctxt_rate = self.rate(self.ctxt_cur, self.ctxt_prev);
        self.intr_rate = self.rate(self.intr_cur, self.intr_prev);
    }

    fn sample_misc(&mut self) {
        if let Some(buf) = self.read("loadavg", 256).filter(|b| !b.is_empty()) {
            self.scan_loadavg(&buf);
        }
        if let Some(buf) = self.read("uptime", 256).filter(|b| !b.is_empty()) {
            self.uptime_s = scan_u64(&buf);
        }
    }

    /// sscanf("%7s %7s %7s %d/%d"): stops at the first field missing.
    fn scan_loadavg(&mut self, buf: &[u8]) {
        let mut f = buf.split(|c| c.is_ascii_whitespace()).filter(|f| !f.is_empty());
        for i in 0..3 {
            match f.next() {
                Some(w) => self.load[i] = clip(w, 7),
                None => return,
            }
        }
        if let Some(w) = f.next() {
            let mut ab = w.splitn(2, |c| *c == b'/');
            if let Some(v) = int_field(ab.next()) {
                self.tasks_running = v as i32;
                if let Some(v) = int_field(ab.next()) {
                    self.tasks_total = v as i32;
                }
            }
        }
    }

    fn sample_mem(&mut self) {
        let buf = self.read("meminfo", 2048).unwrap_or_default();
        for line in lines(&buf) {
            let v = match line.iter().position(|c| *c == b':') {
                Some(at) => scan_u64(&line[at + 1..]),
                None => scan_u64(line),
            };
            if line.starts_with(b"MemTotal:") {
                self.mem_total = v;
            } else if line.starts_with(b"MemFree:") {
                self.mem_free = v;
            } else if line.starts_with(b"MemAvailable:") {
                self.mem_avail = v;
            } else if line.starts_with(b"Buffers:") {
                self.mem_buffers = v;
            } else if line.starts_with(b"Cached:") {
                self.mem_cached = v;
            }
        }
        let other = self.mem_free + self.mem_buffers + self.mem_cached;
        self.mem_used = if self.mem_total > other { self.mem_total - other } else { 0 };
        self.mem_used_pm = if self.mem_total > 0 { (self.mem_used * 1000 / self.mem_total) as i32 } else { 0 };
    }

    fn sample_net(&mut self) {
        self.rx_prev = self.rx_cur;
        self.tx_prev = self.tx_cur;
        self.rx_cur = 0;
        self.tx_cur = 0;
        let buf = self.read("net/dev", 4096).unwrap_or_default();
        let mut n = 0;
        for (lineno, line) in lines(&buf).enumerate() {
            let colon = match line.iter().position(|c| *c == b':') {
                Some(c) if lineno >= 2 => c,
                _ => continue,
            };
            let name = &line[..colon];
            let name = &name[name.iter().take_while(|c| **c == b' ').count()..];
            // "%llu %*u %*u %*u %*u %*u %*u %*u %llu"
            let mut v = [0u64; 9];
            if name != b"lo" && scan_u64s(&line[colon + 1..], &mut v) == 9 {
                self.rx_cur += v[0];
                self.tx_cur += v[8];
                if n == 0 {
                    self.net_name = clip(name, 23);
                }
                n += 1;
            }
        }
        if n == 0 {
            self.net_name = String::from("none");
        } else if n > 1 && self.net_name.len() < 22 {
            self.net_name.push('+');
        }
        self.rx_rate = self.rate(self.rx_cur, self.rx_prev);
        self.tx_rate = self.rate(self.tx_cur, self.tx_prev);
    }

    fn sample_disk(&mut self) {
        self.rd_prev = self.rd_cur;
        self.wr_prev = self.wr_cur;
        self.busy_prev = self.busy_cur;
        let buf = self.read("diskstats", 4096).unwrap_or_default();
        self.disk_name.clear();
        for line in lines(&buf) {
            // "%*u %*u %31s %*u %*u %llu %*u %*u %*u %llu %*u %*u %llu"
            let f: Vec<&[u8]> = fields(line).take(13).collect();
            if f.len() < 13 {
                continue;
            }
            let numeric = |i: usize| f[i].iter().all(|c| c.is_ascii_digit());
            if !(numeric(0) && numeric(1)) || f[2].len() > 31 || !(3..13).all(|i| numeric(i)) {
                continue;
            }
            let name = f[2];
            if name.starts_with(b"loop") || name.starts_with(b"ram") {
                continue;
            }
            self.disk_name = clip(name, 31);
            self.rd_cur = scan_u64(f[5]) * 512;
            self.wr_cur = scan_u64(f[9]) * 512;
            self.busy_cur = scan_u64(f[12]);
            break;
        }
        self.rd_rate = self.rate(self.rd_cur, self.rd_prev);
        self.wr_rate = self.rate(self.wr_cur, self.wr_prev);
        self.disk_busy_pm = 0;
        if self.sample_dt_us > 0 && self.busy_cur >= self.busy_prev {
            let pm = (self.busy_cur - self.busy_prev) * 1000000 / self.sample_dt_us as u64;
            self.disk_busy_pm = if pm > 1000 { 1000 } else { pm as i32 };
        }
    }

    fn sample_fs(&mut self) {
        if let Some((total, used)) = sys::fs_usage("/") {
            self.fs_total = total;
            self.fs_used = used;
        }
    }

    pub fn sort_procs(&mut self) {
        let key = self.sort_key;
        let rev = self.sort_rev;
        self.procs.sort_by(|p, q| {
            let r = match key {
                SortKey::Cpu => q.cpu_pm.cmp(&p.cpu_pm).then(q.rss_kb.cmp(&p.rss_kb)),
                SortKey::Mem => q.rss_kb.cmp(&p.rss_kb),
                SortKey::Pid => Ordering::Equal,
                SortKey::Name => p.name.cmp(&q.name),
            };
            let r = r.then(p.pid.cmp(&q.pid));
            if rev {
                r.reverse()
            } else {
                r
            }
        });
        if let Some(pid) = self.sel_pid {
            if let Some(i) = self.procs.iter().position(|p| p.pid == pid) {
                self.sel = i;
                return;
            }
        }
        let n = self.procs.len();
        if self.sel >= n {
            self.sel = if n > 0 { n - 1 } else { 0 };
        }
        self.sel_pid = self.procs.get(self.sel).map(|p| p.pid);
    }

    /// Move the selection by d rows, within the list.
    pub fn move_sel(&mut self, d: i32) {
        let n = self.procs.len() as i32;
        let mut s = self.sel as i32 + d;
        if s >= n {
            s = n - 1;
        }
        if s < 0 {
            s = 0;
        }
        self.sel = s as usize;
        self.sel_pid = self.procs.get(self.sel).map(|p| p.pid);
    }

    /// One /proc/PID/stat, or None if it's gone or doesn't parse.
    fn read_proc(&self, pid: &str, prev: &HashMap<i32, u64>) -> Option<Proc> {
        let buf = self.read(&format!("{}/stat", pid), 512)?;
        if buf.is_empty() {
            return None;
        }
        let lp = buf.iter().position(|c| *c == b'(')?;
        let rp = buf.iter().rposition(|c| *c == b')')?;
        if rp < lp || rp + 2 >= buf.len() {
            return None;
        }
        // "%c %d %*d %*d %*d %*d %*u %*u %*u %*u %*u %lu %lu
        //  %*d %*d %*d %d %d %*d %lu %lu %ld"
        let state = buf[rp + 2];
        let mut f = buf[rp + 3..].split(|c| c.is_ascii_whitespace()).filter(|f| !f.is_empty());
        let mut v = [0i64; 21];
        for x in v.iter_mut() {
            *x = int_field(f.next())?;
        }
        let (ut, st, thr, rss) = (v[10] as u64, v[11] as u64, v[16], v[20]);

        let mut p = Proc {
            pid: sys::atoi(&buf) as i32,
            name: buf[lp + 1..if rp - lp - 1 > 23 { lp + 24 } else { rp }].to_vec(),
            state,
            threads: thr as i32,
            rss_kb: if rss > 0 { rss as u64 * self.page_kb } else { 0 },
            ticks: ut + st,
            cpu_pm: 0,
        };
        if let Some(&before) = prev.get(&p.pid) {
            if self.cpu_delta > 0 && p.ticks >= before {
                // cpu_delta spans every core; scale so 1000 = one core.
                let ncpu = self.ncpu as u64;
                let pm = (p.ticks - before) * 1000 * ncpu / self.cpu_delta;
                let cap = 1000 * ncpu;
                p.cpu_pm = (if pm > cap { cap } else { pm }) as i32;
            }
        }
        Some(p)
    }

    fn sample_procs(&mut self) {
        let dir = match std::fs::read_dir(&self.proc_root) {
            Ok(d) => d,
            Err(_) => return,
        };
        let prev: HashMap<i32, u64> = self.procs.iter().map(|p| (p.pid, p.ticks)).collect();
        let mut procs = Vec::new();
        for e in dir {
            if procs.len() >= MAXPROC {
                break;
            }
            let e = match e {
                Ok(e) => e,
                Err(_) => break,
            };
            let name = e.file_name();
            let name = match name.to_str() {
                Some(s) if s.as_bytes()[0].is_ascii_digit() => s,
                _ => continue,
            };
            if let Some(p) = self.read_proc(name, &prev) {
                procs.push(p);
            }
        }
        self.procs = procs;
        self.sort_procs();
    }

    pub fn sample(&mut self) {
        let now = sys::now_us();
        self.sample_dt_us = if self.last_sample_us != 0 { now - self.last_sample_us } else { 0 };
        self.last_sample_us = now;

        self.sample_cpu();
        self.sample_misc();
        self.sample_mem();
        self.sample_net();
        self.sample_disk();
        self.sample_fs();
        self.sample_procs();

        if self.primed {
            self.h_cpu.push(self.cpu_pm as u32);
            self.h_mem.push(self.mem_used_pm as u32);
            self.h_rx.push(self.rx_rate as u32);
            self.h_tx.push(self.tx_rate as u32);
            self.h_disk.push((self.rd_rate + self.wr_rate) as u32);
            for i in 0..self.ncore {
                self.h_core[i].push(self.core_pm[i] as u32);
            }
            if self.h_count < HIST {
                self.h_count += 1;
            }
        }
        self.primed = true;
    }
}
