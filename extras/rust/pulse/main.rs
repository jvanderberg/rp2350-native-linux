//! pulse-rs - a colourful live system monitor for ANSI 256-colour
//! terminals. A port of ../../pulse (C) to the Rust subset that tinyrust compiles
//! on the board.
//!
//! Keys:   up/down or k/j = select process   PgUp/PgDn = page
//!         s = sort (cpu, mem, pid, name)    r = reverse sort
//!         + / - = update interval           q = quit
//!
//! This file holds input and the main loop. Modules:
//!
//!   data.rs  sampling /proc, the history   draw.rs   drawing
//!   term.rs  the terminal (../../lib/ansi.h)  sys.rs    the C library
//!
//! $PULSE_PROC (default /proc) reads another proc tree: the tests point it
//! at a snapshot captured on the board.

mod data;
mod draw;
mod sys;
mod term;

#[cfg(target_os = "linux")]
mod os_linux;
#[cfg(target_os = "linux")]
use os_linux as os;
#[cfg(target_os = "macos")]
mod os_macos;
#[cfg(target_os = "macos")]
use os_macos as os;

use data::Data;
use draw::{proc_visible, Ui, INTERVALS_MS};
use term::Term;

/// Escape sequence decoding: after ESC, after ESC [ (or ESC O).
#[derive(Clone, Copy, PartialEq)]
enum Esc {
    None,
    Esc,
    Csi(i32),
}

/// Reads every pending key; true if the screen needs redrawing.
fn handle_input(d: &mut Data, ui: &mut Ui, esc: &mut Esc) -> bool {
    let mut changed = false;
    let page = proc_visible(ui.rows - 1 - Ui::cpu_height(ui.rows));

    while let Some(c) = term::read_byte() {
        match *esc {
            Esc::Esc => {
                *esc = if c == b'[' || c == b'O' { Esc::Csi(0) } else { Esc::None };
                continue;
            }
            Esc::Csi(n) => {
                if c.is_ascii_digit() {
                    *esc = Esc::Csi(n * 10 + (c - b'0') as i32);
                    continue;
                }
                *esc = Esc::None;
                match (c, n) {
                    (b'A', _) => d.move_sel(-1),
                    (b'B', _) => d.move_sel(1),
                    (b'~', 5) => d.move_sel(-page),
                    (b'~', 6) => d.move_sel(page),
                    _ => {}
                }
                changed = true;
                continue;
            }
            Esc::None => {}
        }
        match c {
            27 => *esc = Esc::Esc,
            b'k' => {
                d.move_sel(-1);
                changed = true;
            }
            b'j' => {
                d.move_sel(1);
                changed = true;
            }
            b's' => {
                d.sort_key = d.sort_key.next();
                d.sort_procs();
                changed = true;
            }
            b'r' => {
                d.sort_rev = !d.sort_rev;
                d.sort_procs();
                changed = true;
            }
            b'+' | b'=' => {
                if ui.interval_idx > 0 {
                    ui.interval_idx -= 1;
                }
                changed = true;
            }
            b'-' | b'_' => {
                if ui.interval_idx < INTERVALS_MS.len() - 1 {
                    ui.interval_idx += 1;
                }
                changed = true;
            }
            b'q' | b'Q' | 3 => term::request_quit(),
            _ => {}
        }
    }
    changed
}

fn main() {
    let root = std::env::var("PULSE_PROC").unwrap_or_else(|_| String::from("/proc"));
    let mut d = Data::new(root);
    d.page_kb = sys::page_kb();
    let (cols, rows) = term::size();
    let mut ui = Ui::new(Term::new(), cols, rows);
    let mut esc = Esc::None;

    d.sample();
    sys::sleep_ms(300); // a short first interval so rates show
    d.sample();

    ui.t.begin();
    term::watch_resize();

    ui.render(&d);
    let mut next = sys::now_us() + ui.interval_ms() as i64 * 1000;

    while !term::quit_requested() {
        let now = sys::now_us();
        let wait_ms = ((next - now + 999) / 1000) as i32;
        term::wait_input(if wait_ms < 0 { 0 } else { wait_ms });

        if term::take_resized() {
            let (cols, rows) = term::size();
            ui.cols = cols;
            ui.rows = rows;
            ui.t.reset();
            ui.t.str("\x1b[2J");
            ui.render(&d);
        }
        if handle_input(&mut d, &mut ui, &mut esc) && !term::quit_requested() {
            ui.render(&d);
        }

        let now = sys::now_us();
        if now >= next {
            d.sample();
            ui.render(&d);
            next = now + ui.interval_ms() as i64 * 1000;
        }
    }

    ui.t.end();
}
