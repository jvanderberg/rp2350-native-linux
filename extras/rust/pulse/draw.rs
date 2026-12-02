//! draw.rs - pulse's screen drawing: primitives and panels.
//! See main.rs for input and the main loop, data.rs for sampling.
//!
//! History graphs use braille characters (2x4 dots per cell); meters use
//! eighth-blocks for smooth fills.

use crate::data::{fmt_bytes, Data, HIST};
use crate::term::Term;

const RAMP_N: i32 = 10;
const MIN_COLS: i32 = 64;
const MIN_ROWS: i32 = 20;

// ---------- colours ----------

type Ramp = [u8; 10];

const RAMP_HEAT: Ramp = [41, 77, 113, 149, 185, 221, 215, 209, 203, 197];
const RAMP_CYAN: Ramp = [24, 25, 31, 32, 38, 39, 45, 51, 87, 123];
const RAMP_PINK: Ramp = [90, 126, 127, 163, 164, 170, 206, 212, 218, 225];
const RAMP_VIOLET: Ramp = [54, 55, 56, 92, 93, 99, 135, 141, 177, 183];
const RAMP_GOLD: Ramp = [94, 130, 136, 172, 178, 214, 220, 221, 222, 229];
const RAMP_GREEN: Ramp = [22, 28, 34, 35, 41, 42, 48, 84, 120, 157];

const C_BORDER: i32 = 239;
const C_TEXT: i32 = 252;
const C_DIM: i32 = 244;
const C_FAINT: i32 = 240;
const C_TRACK: i32 = 236;
const C_HEADER_BG: i32 = 235;
const C_SELECT_BG: i32 = 237;

const A_CPU: i32 = 41;
const A_MEM: i32 = 141;
const A_NET: i32 = 45;
const A_DISK: i32 = 214;
const A_PROC: i32 = 203;

pub const INTERVALS_MS: [i32; 5] = [250, 500, 1000, 2000, 5000];

const BOLD: &str = "\x1b[1m";
const UNBOLD: &str = "\x1b[22m";

// ---------- small helpers ----------

/// Display width of a UTF-8 string (every code point counts as 1).
fn dwidth(s: &[u8]) -> i32 {
    s.iter().filter(|&&c| c & 0xC0 != 0x80).count() as i32
}

fn ramp_at(ramp: &Ramp, pm: i32) -> i32 {
    let i = pm * RAMP_N / 1001;
    ramp[i.clamp(0, RAMP_N - 1) as usize] as i32
}

/// Process rows that fit in a panel h high (borders and the column
/// header take 3).
pub fn proc_visible(h: i32) -> i32 {
    let v = h - 3;
    if v < 1 {
        1
    } else {
        v
    }
}

/// The terminal, its size and the UI state the drawing needs.
pub struct Ui {
    pub t: Term,
    pub cols: i32,
    pub rows: i32,
    pub interval_idx: usize,
    scroll: i32,
}

impl Ui {
    pub fn new(t: Term, cols: i32, rows: i32) -> Ui {
        Ui { t, cols, rows, interval_idx: 2, scroll: 0 }
    }

    pub fn interval_ms(&self) -> i32 {
        INTERVALS_MS[self.interval_idx]
    }

    /// Emit at most maxw columns of s; returns the columns written.
    fn put_clip(&mut self, s: &[u8], maxw: i32) -> i32 {
        let mut w = 0;
        let mut i = 0;
        while i < s.len() && w < maxw {
            let mut q = i + 1;
            while q < s.len() && s[q] & 0xC0 == 0x80 {
                q += 1;
            }
            self.t.put(&s[i..q]);
            i = q;
            w += 1;
        }
        w
    }

    fn rep(&mut self, s: &str, n: i32) {
        for _ in 0..n {
            self.t.str(s);
        }
    }

    /// Text at (r, c), clipped to maxw columns, in colour fg (if >= 0).
    fn text(&mut self, r: i32, c: i32, maxw: i32, fg: i32, s: &str) {
        self.text_b(r, c, maxw, fg, s.as_bytes());
    }

    fn text_b(&mut self, r: i32, c: i32, maxw: i32, fg: i32, s: &[u8]) {
        if maxw <= 0 {
            return;
        }
        self.t.goto(r, c);
        if fg >= 0 {
            self.t.fg(fg);
        }
        self.put_clip(s, maxw);
    }

    // ---------- drawing primitives ----------

    /// A rounded box with a title on the left and info on the right.
    fn draw_box(&mut self, r: i32, c: i32, h: i32, w: i32, title: &str, accent: i32, info: &str) {
        let tw = dwidth(title.as_bytes()) + 2;
        let mut iw = dwidth(info.as_bytes()) + 3;
        let mut fill = w - 3 - tw - iw;

        if fill < 0 {
            iw = 0;
            fill = w - 3 - tw;
        }
        self.t.reset();
        self.t.goto(r, c);
        self.t.fg(C_BORDER);
        self.t.str("╭─");
        if fill >= 0 {
            self.t.str(BOLD);
            self.t.fg(accent);
            self.t.str(" ");
            self.t.str(title);
            self.t.str(" ");
            self.t.str(UNBOLD);
            self.t.fg(C_BORDER);
        } else {
            fill = w - 3;
        }
        self.rep("─", fill);
        if iw > 0 {
            self.t.fg(C_DIM);
            self.t.str(" ");
            self.t.str(info);
            self.t.str(" ");
            self.t.fg(C_BORDER);
            self.t.str("─");
        }
        self.t.str("╮");

        for i in 1..h - 1 {
            self.t.goto(r + i, c);
            self.t.str("│");
            self.rep(" ", w - 2);
            self.t.str("│");
        }
        self.t.goto(r + h - 1, c);
        self.t.str("╰");
        self.rep("─", w - 2);
        self.t.str("╯");
    }

    /// Text set into a box's bottom border.
    fn box_footer(&mut self, r: i32, c: i32, w: i32, text: &str) {
        if w < 8 {
            return;
        }
        self.t.goto(r, c + 2);
        self.t.fg(C_DIM);
        self.t.str(" ");
        self.put_clip(text.as_bytes(), w - 6);
        self.t.str(" ");
    }

    /// A horizontal meter with a colour gradient and eighth-block precision.
    fn meter(&mut self, r: i32, c: i32, w: i32, pm: i32, ramp: &Ramp) {
        const EIGHTHS: [&str; 8] = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];

        if w <= 0 {
            return;
        }
        let pm = pm.clamp(0, 1000);
        let fill8 = pm * w * 8 / 1000;
        self.t.goto(r, c);
        self.t.bg(C_TRACK);
        for i in 0..w {
            let v = fill8 - i * 8;
            self.t.fg(ramp[(i * RAMP_N / w) as usize] as i32);
            if v >= 8 {
                self.t.str("█");
            } else if v > 0 {
                self.t.str(EIGHTHS[v as usize]);
            } else {
                self.t.str(" ");
            }
        }
        self.t.reset();
    }

    /// A braille history graph, newest sample at the right edge. Each cell
    /// holds two samples (left and right dot columns) and four dots of
    /// height. With down set, bars hang from the top instead of rising
    /// from the bottom.
    fn graph(&mut self, r: i32, c: i32, h: i32, w: i32, hist: &[u32], h_count: usize, maxv: u32, ramp: &Ramp, down: bool) {
        const UP_L: [u8; 5] = [0, 0x40, 0x44, 0x46, 0x47];
        const UP_R: [u8; 5] = [0, 0x80, 0xA0, 0xB0, 0xB8];
        const DN_L: [u8; 5] = [0, 0x01, 0x03, 0x07, 0x47];
        const DN_R: [u8; 5] = [0, 0x08, 0x18, 0x38, 0xB8];
        let dots = h * 4;
        let hist_n = HIST as i32;

        if h <= 0 || w <= 0 {
            return;
        }
        let w = if w > hist_n / 2 { hist_n / 2 } else { w };
        let maxv = if maxv == 0 { 1 } else { maxv };
        let oldest = hist_n - h_count as i32;

        for j in 0..h {
            let lvl = if down { j } else { h - 1 - j };

            self.t.goto(r + j, c);
            self.t.fg(ramp[(lvl * RAMP_N / h) as usize] as i32);
            for i in 0..w {
                let mut fill = [0usize; 2];
                for s in 0..2 {
                    let idx = hist_n - 2 * w + 2 * i + s;
                    let v = if idx >= oldest { hist[idx as usize] } else { 0 };
                    let mut d = (v as u64 * dots as u64 / maxv as u64) as i32;

                    if v > 0 && d == 0 {
                        d = 1;
                    }
                    d -= lvl * 4;
                    fill[s as usize] = d.clamp(0, 4) as usize;
                }
                let bits = if down { DN_L[fill[0]] | DN_R[fill[1]] } else { UP_L[fill[0]] | UP_R[fill[1]] };
                if bits == 0 {
                    self.t.str(" ");
                } else {
                    self.t.put(&[0xE2, 0xA0 | (bits >> 6), 0x80 | (bits & 0x3F)]);
                }
            }
        }
    }

    // ---------- panels ----------

    fn draw_header(&mut self, d: &Data) {
        let up = d.uptime_s;
        let (days, hh, mm, ss) = (up / 86400, up / 3600 % 24, up / 60 % 60, up % 60);
        let u = &d.uts;
        let lw = 9 + dwidth(u.nodename.as_bytes()) + 3 + dwidth(u.release.as_bytes()) + 1 + dwidth(u.machine.as_bytes());
        let [l1, l5, l15] = &d.load;
        let right = if days > 0 {
            format!("up {}d {:02}:{:02}:{:02} · load {} {} {} ", days, hh, mm, ss, l1, l5, l15)
        } else {
            format!("up {}:{:02}:{:02} · load {} {} {} ", hh, mm, ss, l1, l5, l15)
        };

        self.t.reset();
        self.t.goto(1, 1);
        self.t.bg(C_HEADER_BG);
        self.rep(" ", self.cols);
        self.t.goto(1, 1);
        self.t.str(BOLD);
        self.t.fg(A_PROC);
        self.t.str(" ◆ pulse ");
        self.t.str(UNBOLD);
        self.t.fg(C_TEXT);
        self.t.str(&u.nodename);
        self.t.fg(C_DIM);
        self.t.str(" · ");
        self.t.str(&u.release);
        self.t.str(" ");
        self.t.str(&u.machine);

        let rw = dwidth(right.as_bytes());
        if rw < self.cols - lw {
            self.t.goto(1, self.cols - rw + 1);
            self.t.fg(C_DIM);
            self.t.str(&right);
        }
        self.t.reset();
    }

    /// One history strip per core, stacked top to bottom, each with a small
    /// gutter on the left naming the core and showing its current load.
    fn draw_cores(&mut self, d: &Data, r: i32, c: i32, h: i32, w: i32) {
        let gut = 6;
        let mut row = r;
        let ncore = d.ncore as i32;

        for i in 0..ncore {
            let sh = h / ncore + if i < h % ncore { 1 } else { 0 };
            let pm = d.core_pm[i as usize];

            self.text(row, c, gut - 1, C_DIM, &format!("cpu{}", i));
            self.t.str(BOLD);
            self.text(row + 1, c, gut - 1, ramp_at(&RAMP_HEAT, pm), &format!("{:3}%", (pm + 5) / 10));
            self.t.str(UNBOLD);
            for j in 0..sh {
                self.t.goto(row + j, c + gut - 1);
                self.t.fg(C_TRACK);
                self.t.str("▕");
            }
            self.graph(row, c + gut, sh, w - gut, &d.h_core[i as usize].v, d.h_count, 1000, &RAMP_HEAT, false);
            row += sh;
        }
    }

    fn draw_cpu(&mut self, d: &Data, r: i32, c: i32, h: i32, w: i32) {
        let (ir, ic, ih, iw) = (r + 1, c + 1, h - 2, w - 2);
        let pw = if iw >= 70 { 28 } else { iw / 3 };
        let gw = iw - pw - 1;
        let pc = ic + gw + 1;
        let mw = pw - 10;
        let labels = ["usr", "sys", "irq", "iow"];
        let vals = [d.usr_pm, d.sys_pm, d.irq_pm, d.io_pm];
        let ramps = [&RAMP_GREEN, &RAMP_HEAT, &RAMP_GOLD, &RAMP_VIOLET];
        let ncore = d.ncore as i32;
        let mut row = 0;

        // Per-core strips need two rows each (label + percentage).
        let stacked = ncore > 1 && ih >= 2 * ncore && gw > 16;

        let info = format!("{} · {} core{}", d.uts.machine, d.ncpu, if d.ncpu == 1 { "" } else { "s" });
        self.draw_box(r, c, h, w, "cpu", A_CPU, &info);
        if stacked {
            self.draw_cores(d, ir, ic, ih, gw);
        } else {
            self.graph(ir, ic, ih, gw, &d.h_cpu.v, d.h_count, 1000, &RAMP_HEAT, false);
        }

        // Big total, then the per-category meters.
        self.text(ir + row, pc, pw, C_DIM, "total ");
        self.t.str(BOLD);
        self.t.fg(ramp_at(&RAMP_HEAT, d.cpu_pm));
        let pct = format!("{}.{}%", d.cpu_pm / 10, d.cpu_pm % 10);
        self.put_clip(pct.as_bytes(), pw - 6);
        self.t.str(UNBOLD);
        row += 1;

        // Without per-core graphs, list each core's load on one line.
        if !stacked && ncore > 1 && row < ih {
            let mut col = pc + 5;

            self.text(ir + row, pc, 5, C_DIM, "core");
            for &pm in d.core_pm[..d.ncore].iter() {
                if col + 4 > pc + pw {
                    break;
                }
                self.text(ir + row, col, 4, ramp_at(&RAMP_HEAT, pm), &format!("{:3}%", (pm + 5) / 10));
                col += 5;
            }
            row += 1;
        }

        for i in 0..4 {
            if row >= ih {
                break;
            }
            self.text(ir + row, pc, 4, C_DIM, labels[i]);
            self.meter(ir + row, pc + 4, mw, vals[i], ramps[i]);
            self.text(ir + row, pc + 4 + mw + 1, 5, C_TEXT, &format!("{:3}%", (vals[i] + 5) / 10));
            row += 1;
        }
        if row < ih {
            self.text(ir + row, pc, pw, C_DIM, "load ");
            self.t.fg(C_TEXT);
            self.t.str(&d.load[0]);
            self.t.fg(C_DIM);
            self.t.str(" ");
            self.t.str(&d.load[1]);
            self.t.str(" ");
            self.t.str(&d.load[2]);
            row += 1;
        }
        if row < ih {
            self.text(ir + row, pc, pw, C_DIM, &format!("ctx {}/s  int {}/s", d.ctxt_rate, d.intr_rate));
            row += 1;
        }
        if row < ih {
            self.text(ir + row, pc, pw, C_DIM, &format!("tasks {}  running {}", d.tasks_total, d.tasks_running));
        }
    }

    fn mem_row(&mut self, d: &Data, r: i32, c: i32, w: i32, label: &str, kb: u64, ramp: &Ramp) {
        let pm = if d.mem_total > 0 { (kb * 1000 / d.mem_total) as i32 } else { 0 };
        let mw = w - 6 - 12;

        self.text(r, c, 6, C_DIM, label);
        self.meter(r, c + 6, mw, pm, ramp);
        self.text(r, c + 6 + mw + 1, 11, C_TEXT, &format!("{:>5} {:3}%", fmt_bytes(kb * 1024), (pm + 5) / 10));
    }

    fn draw_mem(&mut self, d: &Data, r: i32, c: i32, h: i32, w: i32) {
        let (ir, ic, ih, iw) = (r + 1, c + 1, h - 2, w - 2);

        self.draw_box(r, c, h, w, "mem", A_MEM, &fmt_bytes(d.mem_total * 1024));
        let rows: [(&str, u64, &Ramp); 4] = [
            ("used", d.mem_used, &RAMP_VIOLET),
            ("cache", d.mem_cached + d.mem_buffers, &RAMP_CYAN),
            ("avail", d.mem_avail, &RAMP_GREEN),
            ("free", d.mem_free, &RAMP_GOLD),
        ];
        for (i, (label, kb, ramp)) in rows.iter().enumerate() {
            if ih > i as i32 {
                self.mem_row(d, ir + i as i32, ic, iw, label, *kb, ramp);
            }
        }
        if ih > 5 {
            self.graph(ir + 4, ic, ih - 4, iw, &d.h_mem.v, d.h_count, 1000, &RAMP_VIOLET, false);
        }
    }

    fn draw_net(&mut self, d: &Data, r: i32, c: i32, h: i32, w: i32) {
        let (ir, ic, ih, iw) = (r + 1, c + 1, h - 2, w - 2);
        let tw = 13;
        let gw = iw - tw - 1;
        let tc = ic + gw + 1;
        let rh = (ih + 1) / 2;
        let th = ih - rh;

        self.draw_box(r, c, h, w, "net", A_NET, &d.net_name);
        if ih <= 0 {
            return;
        }
        let maxv = hist_max(&d.h_rx.v, gw, d.h_count).max(hist_max(&d.h_tx.v, gw, d.h_count)).max(1024);
        self.graph(ir, ic, rh, gw, &d.h_rx.v, d.h_count, maxv, &RAMP_CYAN, false);
        self.graph(ir + rh, ic, th, gw, &d.h_tx.v, d.h_count, maxv, &RAMP_PINK, true);

        self.text(ir, tc, tw, A_NET, &format!("▼ {}/s", fmt_bytes(d.rx_rate)));
        if ih >= 4 {
            self.text(ir + 1, tc, tw, C_DIM, &format!("  {}", fmt_bytes(d.rx_cur)));
            self.text(ir + ih - 2, tc, tw, C_DIM, &format!("  {}", fmt_bytes(d.tx_cur)));
        }
        if ih == 3 || ih >= 6 {
            self.text(ir + ih / 2, tc, tw, C_FAINT, &format!("  max {}", fmt_bytes(maxv as u64)));
        }
        self.text(ir + ih - 1, tc, tw, 212, &format!("▲ {}/s", fmt_bytes(d.tx_rate)));
    }

    fn draw_disk(&mut self, d: &Data, r: i32, c: i32, h: i32, w: i32) {
        let (ir, ic, ih, iw) = (r + 1, c + 1, h - 2, w - 2);
        let pm = if d.fs_total > 0 { (d.fs_used * 1000 / d.fs_total) as i32 } else { 0 };
        let mw = iw - 3 - 12;

        let name = if d.disk_name.is_empty() { "none" } else { d.disk_name.as_str() };
        self.draw_box(r, c, h, w, "disk", A_DISK, name);
        if ih <= 0 {
            return;
        }
        let line = format!(
            "rd {}/s  wr {}/s  busy {}%",
            fmt_bytes(d.rd_rate),
            fmt_bytes(d.wr_rate),
            (d.disk_busy_pm + 5) / 10
        );
        self.text(ir, ic, iw, C_TEXT, &line);
        if ih > 1 {
            self.text(ir + 1, ic, 3, C_DIM, "/");
            self.meter(ir + 1, ic + 2, mw, pm, &RAMP_GOLD);
            self.text(ir + 1, ic + 2 + mw + 1, 12, C_TEXT, &format!("{:3}% of {}", (pm + 5) / 10, fmt_bytes(d.fs_total)));
        }
        if ih > 2 {
            let maxv = hist_max(&d.h_disk.v, iw, d.h_count);
            self.graph(ir + 2, ic, ih - 2, iw, &d.h_disk.v, d.h_count, maxv.max(4096), &RAMP_GOLD, false);
        }
    }

    fn draw_procs(&mut self, d: &Data, r: i32, c: i32, h: i32, w: i32) {
        let (ir, ic, ih, iw) = (r + 1, c + 1, h - 2, w - 2);
        let barw = if iw >= 60 { 10 } else { 0 };
        let namew = iw - 26 - if barw > 0 { barw + 1 } else { 0 };
        let vis = proc_visible(h);
        let nprocs = d.procs.len() as i32;
        let sel = d.sel as i32;

        self.draw_box(r, c, h, w, "proc", A_PROC, &nprocs.to_string());
        let footer = format!(
            "↑↓ · s sort:{}{} · r rev · +- {}ms · q quit",
            d.sort_key.name(),
            if d.sort_rev { "↑" } else { "" },
            self.interval_ms()
        );
        self.box_footer(r + h - 1, c, w, &footer);
        if ih <= 0 || namew < 4 {
            return;
        }

        self.t.str(BOLD);
        let head = format!("{:>5} {:<w$} {} {:>3} {:>6} {:>5}", "PID", "NAME", "S", "THR", "MEM", "CPU%", w = namew as usize);
        self.text(ir, ic, iw, C_DIM, &head);
        self.t.str(UNBOLD);

        if sel < self.scroll {
            self.scroll = sel;
        }
        if sel >= self.scroll + vis {
            self.scroll = sel - vis + 1;
        }
        if self.scroll > nprocs - vis {
            self.scroll = nprocs - vis;
        }
        if self.scroll < 0 {
            self.scroll = 0;
        }

        for i in 0..vis {
            let idx = self.scroll + i;
            let rr = ir + 1 + i;

            if i + 1 >= ih || idx >= nprocs {
                break;
            }
            let p = &d.procs[idx as usize];
            if idx == sel {
                self.t.goto(rr, ic);
                self.t.bg(C_SELECT_BG);
                self.rep(" ", iw);
            }
            let sc = match p.state {
                b'R' => 41,
                b'D' => 203,
                b'Z' => 170,
                _ => C_FAINT,
            };
            let has_mem = p.rss_kb > 0;
            let mem = if has_mem { fmt_bytes(p.rss_kb * 1024) } else { String::from("-") };
            let cpu_fg = if p.cpu_pm > 0 { ramp_at(&RAMP_HEAT, p.cpu_pm * 4) } else { C_FAINT };

            self.text(rr, ic, 5, C_DIM, &format!("{:5}", p.pid));
            self.text_b(rr, ic + 6, namew, if has_mem { C_TEXT } else { C_DIM }, &p.name);
            self.text_b(rr, ic + 7 + namew, 1, sc, &[p.state]);
            self.text(rr, ic + 9 + namew, 3, C_DIM, &format!("{:3}", p.threads));
            self.text(rr, ic + 13 + namew, 6, if has_mem { A_MEM } else { C_FAINT }, &format!("{:>6}", mem));
            self.text(rr, ic + 20 + namew, 5, cpu_fg, &format!("{:3}.{}", p.cpu_pm / 10, p.cpu_pm % 10));
            if barw > 0 {
                self.meter(rr, ic + 26 + namew, barw, p.cpu_pm, &RAMP_HEAT);
                if idx == sel {
                    self.t.bg(C_SELECT_BG);
                }
            }
            self.t.reset();
        }
    }

    /// The height of the cpu panel for this many rows.
    pub fn cpu_height(rows: i32) -> i32 {
        if rows >= 30 {
            rows * 36 / 100
        } else {
            8
        }
    }

    pub fn render(&mut self, d: &Data) {
        let (cols, rows) = (self.cols, self.rows);

        if cols < MIN_COLS || rows < MIN_ROWS {
            self.t.reset();
            self.t.str("\x1b[2J");
            let msg = format!("pulse needs {}x{} (this is {}x{})", MIN_COLS, MIN_ROWS, cols, rows);
            self.text(rows / 2, 1, cols, C_TEXT, &msg);
            self.t.flush();
            return;
        }

        let ch = Ui::cpu_height(rows);
        let top = 2 + ch;
        let bh = rows - 1 - ch;
        let lw = cols * 45 / 100;
        let mh = bh * 40 / 100;
        let nh = bh * 34 / 100;
        let dh = bh - mh - nh;

        self.draw_header(d);
        self.draw_cpu(d, 2, 1, ch, cols);
        self.draw_mem(d, top, 1, mh, lw);
        self.draw_net(d, top + mh, 1, nh, lw);
        self.draw_disk(d, top + mh + nh, 1, dh, lw);
        self.draw_procs(d, top, lw + 1, bh, cols - lw);
        self.t.reset();
        self.t.flush();
    }
}

/// The largest of the last 2w samples (only those taken).
fn hist_max(h: &[u32], w: i32, h_count: usize) -> u32 {
    let n = (2 * w).min(h_count as i32);
    if n <= 0 {
        return 0;
    }
    h[HIST - n as usize..].iter().copied().max().unwrap_or(0)
}
