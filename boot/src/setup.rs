//! The setup screen: a full-screen menu on the USB console, before Linux,
//! where the board config (`config`) is set. It runs on core 0 before core
//! 1 starts, polling the USB console itself, and before the PSRAM is
//! brought up, so it works on a board whose PSRAM pin isn't known yet.
//!
//! It opens when there is no valid config, after `boot::FAILED_BOOTS_MAX`
//! boots in a row that didn't reach Linux's init, when Linux asked for it
//! (`reboot config`), when no PSRAM answers, or on a key during the boot's
//! countdown.
//!
//! Keys: up/down choose a line, left/right change its value, Enter opens a
//! line's list (board, CPU speed, PSRAM chip select, PSRAM past 8 MiB, flash
//! and PSRAM clock, SD card pins, display, USB port), edits its text (system
//! name, Wi-Fi pins and network, root password, HDMI pins, I2S pins, countdown) or
//! runs the action, Esc cancels, Ctrl-L draws the screen again.
//!
//! Setup doesn't boot Linux itself: Save writes the config and stays,
//! Revert goes back to what is saved, and Reboot (into the saved settings,
//! with no countdown) or Reboot to setup reset the whole chip, after a y if
//! the screen has changes that aren't saved.
//!
//! The screen takes the terminal's height (`terminal_lines`, asked when
//! setup opens, on Ctrl-L and when a terminal connects): one row a line, and
//! it scrolls only on a terminal too short for them all. A terminal that
//! doesn't answer is taken as 24 lines.
//!
//! The root password is typed twice (shown as stars) and kept as its hash
//! only (`rootpw`); Linux puts it in /etc/shadow at each boot. Its salt
//! comes from the times of the keys pressed in setup.
//!
//! The board line (`boards`) sets every pin to that board's in one go, and
//! its other defaults (the network and the system name are kept). A known board's pins are its
//! wiring: their lines are dimmed and don't change (`locked`); the generic
//! board's can. Left/right don't change the board: only its list does.
//!
//! The display's mode sets the CPU speed (`glass::mode`): choosing a mode
//! sets it, and the CPU speed line can't change while the display is on.
//!
//! The Home line shows what the /home flash region holds (`flash::home`):
//! jffs2, which Linux mounts, or nothing it mounts, so /home is in RAM. Its
//! action (Enter on the line, or Initialize /home) makes it an empty jffs2
//! (`flash::format_home`), after a y if there is anything to lose.

use core::fmt::Write as _;

use crate::board::{self, CPU_PRESETS, Mhz};
use crate::config::{
    self, CS_AUTO, Config, PSRAM_HIGH_POOL, QMI_REDUCED, SD_CLOCK_NAMES, SD_MISO, SD_SAFE,
    USB_CONSOLE, USB_KEYBOARD, WL_CLK, WL_DIO,
};
use crate::console::{self, Console};
use crate::{boards, boot, flash, i2s, io, pins, sd, wifi};
use glass::hstx::{ADAFRUIT_HSTX, DVI_SOCK, partner};
use glass::mode::MODES;
use rp235x_hal as hal;

/// Why setup opened (shown on its status line at first).
#[derive(Clone, Copy)]
pub enum Why {
    Empty,
    /// The sector as tools/wifi.sh left it: a network, no config.
    Legacy,
    Invalid,
    FailedBoots(u32),
    Requested,
    Key,
    NoPsram,
}

pub struct Hw<'a> {
    pub con: &'a mut Console,
    pub resets: &'a mut hal::pac::RESETS,
    pub sys_hz: u32,
    pub peri_hz: u32,
    /// The CPU preset the clocks run at now (a change needs a reboot).
    pub cpu: u8,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Row {
    Board,
    Name,
    Cpu,
    Psram,
    PsramHigh,
    Qmi,
    Sd,
    SdClock,
    Wifi(usize),
    WifiEnable,
    Ssid,
    Pass,
    RootPw,
    Display,
    HdmiPins,
    I2s,
    Usb,
    Countdown,
    Home,
    FindPsram,
    TestSd,
    TestRadio,
    TestI2s,
    InitHome,
    Save,
    Revert,
    Defaults,
    Reboot,
    RebootSetup,
}

const ROWS: [Row; 32] = [
    Row::Board,
    Row::Name,
    Row::Cpu,
    Row::Psram,
    Row::PsramHigh,
    Row::Qmi,
    Row::Sd,
    Row::SdClock,
    Row::Wifi(0),
    Row::Wifi(1),
    Row::Wifi(2),
    Row::Wifi(3),
    Row::WifiEnable,
    Row::Ssid,
    Row::Pass,
    Row::RootPw,
    Row::Display,
    Row::HdmiPins,
    Row::I2s,
    Row::Usb,
    Row::Countdown,
    Row::Home,
    Row::FindPsram,
    Row::TestSd,
    Row::TestRadio,
    Row::TestI2s,
    Row::InitHome,
    Row::Save,
    Row::Revert,
    Row::Defaults,
    Row::Reboot,
    Row::RebootSetup,
];
const WIFI_LABELS: [&str; 4] = ["Wi-Fi WL_ON", "Wi-Fi DIO", "Wi-Fi CS", "Wi-Fi CLK"];
/// The screen line of the first row shown, under the title; the actions
/// (marked `>`) follow the settings. The rows take the lines from there to
/// the status line, the one before the last (`State::lines`), scrolled to
/// keep the chosen one in view if they don't all fit.
const FIRST_LINE: usize = 2;
/// The terminal's height when it doesn't say (and the least taken).
const DEFAULT_LINES: usize = 24;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Esc,
    Back,
    Redraw,
    Char(u8),
}

/// A line of text on the stack.
struct Line {
    buf: [u8; 200],
    len: usize,
}
impl Line {
    fn new() -> Self {
        Line {
            buf: [0; 200],
            len: 0,
        }
    }
    fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }
}
impl core::fmt::Write for Line {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let n = s.len().min(self.buf.len() - self.len);
        self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        Ok(())
    }
}

/// Text being edited on a line.
struct Edit {
    row: Row,
    buf: [u8; 64],
    len: usize,
}

/// A line's list, open, with the choice under the cursor.
struct Pick {
    row: Row,
    at: usize,
}

struct State {
    cfg: Config,
    saved: Option<Config>,
    sel: usize,
    /// The first row shown.
    top: usize,
    /// The terminal's height (`terminal_lines`).
    lines: usize,
    edit: Option<Edit>,
    /// The root password typed the first time, until it is typed again.
    pw_first: Option<Edit>,
    /// The times of the keys pressed, mixed: the root password's salt.
    noise: u64,
    pick: Option<Pick>,
    status: Line,
    /// What the /home flash holds (read when setup opens and after an
    /// initialize).
    home: flash::Home,
    dtr: bool,
    /// The last byte was a CR (a terminal may send CR LF for Enter).
    cr: bool,
}

fn status(st: &mut State, args: core::fmt::Arguments) {
    st.status = Line::new();
    let _ = st.status.write_fmt(args);
}

/// Setup's SD card soak, at the clock the card runs at: 16 MiB read in
/// 1 KiB requests (multi-block), in 64 runs spread over the card, and a
/// request at each run's end rewritten with what it held and read back
/// (the first run's at sector 510, past the partition table, before the
/// first partition).
/// A card that fails overclocked drops to 50 MHz on the way (the caller
/// tells from its clock). What went wrong, if anything did.
/// Never inlined: its buffer is on core 0's stack only while it runs, not
/// in `run`'s frame under every screen drawn (8 KiB in all, memory.x).
#[inline(never)]
fn sd_soak(hw: &mut Hw, card: &mut sdcard::SdCard<sd::BoardSd>) -> Result<(), &'static str> {
    const RUNS: u64 = 64;
    const SECTORS: u64 = 2;
    const PER_RUN: u64 = 256; // requests: 256 KiB
    let mut buf = [0u8; 512 * SECTORS as usize];
    let span = card.sectors().saturating_sub(SECTORS * PER_RUN);
    for run in 0..RUNS {
        let at = span * run / RUNS;
        for i in 0..PER_RUN {
            poll(hw.con);
            if !card.read_segs(at + i * SECTORS, &mut [&mut buf[..]]) {
                return Err("a read failed every try");
            }
        }
    }
    for run in 0..RUNS {
        let at = span * run / RUNS + (PER_RUN - 1) * SECTORS;
        poll(hw.con);
        if !card.read_segs(at, &mut [&mut buf[..]]) {
            return Err("a read failed every try");
        }
        let sum = sdcard::crc16(&buf);
        if !card.write_segs(at, &[&buf[..]]) {
            return Err("a rewrite failed every try");
        }
        buf.fill(0);
        if !card.read_segs(at, &mut [&mut buf[..]]) {
            return Err("a read failed every try");
        }
        if sdcard::crc16(&buf) != sum {
            return Err("a rewritten block read back different");
        }
    }
    Ok(())
}

fn wait_us(hw: &mut Hw, us: u64) {
    let t0 = io::now_us();
    while io::now_us() - t0 < us {
        poll(hw.con);
    }
}

/// The console, and the watchdog the stub runs (boot.rs) while it waits.
fn poll(con: &mut Console) {
    con.poll();
    boot::watchdog_feed();
}

/// The boot's countdown: true if a key came. The console is polled all
/// along, so the USB port comes up and the terminal sees it count.
#[inline(never)]
pub fn countdown(con: &mut Console, secs: u8) -> bool {
    let t0 = io::now_us();
    let mut shown = u32::MAX;
    loop {
        poll(con);
        if console::ring_getc().is_some() {
            console::ring_drain_input();
            console::ring_print("\n");
            return true;
        }
        let gone = ((io::now_us() - t0) / 1_000_000) as u32;
        if gone >= u32::from(secs) {
            console::ring_print("\r                                                            \r");
            return false;
        }
        let left = u32::from(secs) - gone;
        if left != shown {
            shown = left;
            let mut l = Line::new();
            let _ = write!(l, "\rnativeboot: press any key for setup ({} s) ", left);
            console::ring_write(l.as_bytes());
        }
    }
}

fn read_key(hw: &mut Hw, st: &mut State) -> Key {
    loop {
        poll(hw.con);
        let dtr = console::terminal_open();
        if dtr != st.dtr {
            st.dtr = dtr;
            if dtr {
                return Key::Redraw;
            }
        }
        let Some(b) = console::ring_getc() else {
            continue;
        };
        st.noise = (st.noise ^ io::now_us())
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            .rotate_left(29);
        let after_cr = core::mem::replace(&mut st.cr, b == b'\r');
        return match b {
            0x1b => {
                // an escape sequence, or Esc on its own
                let t0 = io::now_us();
                let mut seq = [0u8; 4];
                let mut n = 0;
                while io::now_us() - t0 < 30_000 && n < seq.len() {
                    poll(hw.con);
                    if let Some(c) = console::ring_getc() {
                        seq[n] = c;
                        n += 1;
                        if n >= 2 && (c.is_ascii_alphabetic() || c == b'~') {
                            break;
                        }
                    }
                }
                match &seq[..n] {
                    [] => Key::Esc,
                    [b'[' | b'O', b'A'] => Key::Up,
                    [b'[' | b'O', b'B'] => Key::Down,
                    [b'[' | b'O', b'C'] => Key::Right,
                    [b'[' | b'O', b'D'] => Key::Left,
                    _ => continue,
                }
            }
            b'\n' if after_cr => continue,
            b'\r' | b'\n' => Key::Enter,
            0x7f | 0x08 => Key::Back,
            0x0c => Key::Redraw,
            0x20..=0x7e => Key::Char(b),
            _ => continue,
        };
    }
}

fn gp(l: &mut Line, p: u8) {
    let _ = write!(l, "GP{}", p);
}

fn value(st: &State, row: Row, l: &mut Line) {
    let c = &st.cfg;
    match row {
        Row::Cpu => {
            cpu_text(l, usize::from(c.cpu));
            if c.display != 0 {
                let _ = write!(l, ", set by the display");
            }
        }
        Row::Psram => {
            if c.psram_cs == CS_AUTO {
                let _ = write!(
                    l,
                    "find at boot (GP0, GP8, GP19{})",
                    if pins::count() > 47 { ", GP47" } else { "" }
                );
            } else {
                gp(l, c.psram_cs);
            }
        }
        Row::Sd => {
            let [miso, cs, sck, mosi] = c.sd;
            match sd_group(c) {
                Some(g) => {
                    sd_group_name(l, g);
                    let _ = write!(l, " (MISO {}, CS {}, SCK {}, MOSI {})", miso, cs, sck, mosi);
                }
                None => {
                    let _ = write!(
                        l,
                        "MISO GP{}, CS GP{}, SCK GP{}, MOSI GP{}",
                        miso, cs, sck, mosi
                    );
                    let _ = match config::sd_spi(c.sd) {
                        Some(b) => write!(l, " (SPI{})", b),
                        None => write!(l, " (PIO0)"),
                    };
                }
            }
        }
        Row::Wifi(i) => {
            gp(l, c.wifi[i]);
            if i == WL_DIO || i == WL_CLK {
                let _ = write!(l, "   (PIO0)");
            }
        }
        Row::RootPw => {
            let _ = l.write_str(if c.root_set() {
                "set: console, telnet and SSH logins ask for it"
            } else {
                "none: root logs in without one"
            });
        }
        Row::WifiEnable => wifi_enable_text(l, c, c.wifi_off),
        Row::Ssid => {
            if c.ssid_len == 0 {
                let _ = write!(l, "(none: USB Ethernet in console mode)");
            } else {
                let _ = l.write_str(core::str::from_utf8(c.ssid()).unwrap_or("?"));
            }
        }
        Row::Pass => {
            if c.pass_len == 0 {
                let _ = write!(l, "(none: an open network)");
            } else {
                for _ in 0..c.pass_len {
                    let _ = l.write_str("*");
                }
            }
        }
        Row::Display => display_text(l, usize::from(c.display)),
        Row::HdmiPins => {
            let [ck, d0, d1, d2] = c.hdmi_pins();
            let _ = write!(l, "CK+ GP{}, D0+ GP{}, D1+ GP{}, D2+ GP{}", ck, d0, d1, d2);
            if c.hdmi_pins() == DVI_SOCK {
                let _ = write!(l, " (DVI Sock)");
            } else if c.hdmi_pins() == ADAFRUIT_HSTX {
                let _ = write!(l, " (Adafruit HSTX FPC)");
            }
        }
        Row::I2s => match c.i2s_pins() {
            Some([lrc, bclk, din]) => {
                let _ = write!(l, "LRC GP{}, BCLK GP{}, DIN GP{}", lrc, bclk, din);
            }
            None => {
                let _ = l.write_str("off");
            }
        },
        Row::Usb => usb_text(l, c.usb),
        Row::Board => {
            let _ = l.write_str(c.board().name);
        }
        Row::Name => {
            let _ = l.write_str(core::str::from_utf8(c.name()).unwrap_or("?"));
            let _ = l.write_str(".local");
        }
        Row::PsramHigh => psram_high_text(l, c.psram_high),
        Row::Qmi => qmi_text(l, c.qmi),
        Row::SdClock => sd_clock_text(l, c, c.sd_clock),
        Row::Countdown => {
            let _ = write!(l, "{} s", c.countdown);
            if c.countdown == 0 {
                let _ = write!(l, " (no countdown: 'reboot config' opens setup)");
            }
        }
        Row::Home => {
            let _ = l.write_str(match st.home {
                flash::Home::Jffs2 => "jffs2: kept across reboots",
                flash::Home::Erased => "erased: in RAM until initialized",
                flash::Home::Other => "other data, not jffs2: in RAM until initialized",
            });
        }
        _ => {}
    }
}

fn cpu_text(l: &mut Line, i: usize) {
    let p = &CPU_PRESETS[i];
    let _ = write!(
        l,
        "{} MHz at {}.{:02} V",
        Mhz(p.khz),
        p.mv / 1000,
        p.mv % 1000 / 10
    );
    if i == 0 {
        let _ = write!(l, " (stock)");
    }
}

fn display_text(l: &mut Line, i: usize) {
    match i.checked_sub(1).and_then(|m| MODES.get(m)) {
        None => {
            let _ = write!(l, "off");
        }
        Some(m) => {
            let _ = write!(l, "HDMI {} (CPU {} MHz)", m.name, Mhz(m.cpu_khz));
        }
    }
}

fn psram_high_text(l: &mut Line, v: u8) {
    let _ = l.write_str(match v {
        PSRAM_HIGH_POOL => "Linux's programs (a 16 MiB chip's upper half)",
        _ => "unused (Linux's RAM is the first 8 MiB)",
    });
}

fn qmi_text(l: &mut Line, v: u8) {
    let _ = l.write_str(match v {
        QMI_REDUCED => "reduced, up to 88 MHz (less noise for Wi-Fi)",
        _ => "full, up to 116 MHz",
    });
}

/// SD card clock setting `v` (`config::SD_*`) and the clock it gives at the
/// CPU speed chosen, on the card's SPI block or PIO0 (a card without
/// high-speed mode runs at 25 MHz at most).
fn sd_clock_text(l: &mut Line, c: &Config, v: i8) {
    let hz = Config { sd_clock: v, ..*c }.sd_hz(CPU_PRESETS[usize::from(c.cpu)].khz * 1000);
    let _ = write!(l, "{} ({} MHz", sd_clock_name(v), Mhz(hz / 1000));
    if hz > sdcard::HIGH_HZ {
        let _ = l.write_str(", overclocked");
    }
    let _ = l.write_str(")");
}

fn sd_clock_name(v: i8) -> &'static str {
    SD_CLOCK_NAMES[(v - SD_SAFE) as usize]
}

fn wifi_enable_text(l: &mut Line, c: &Config, off: u8) {
    let console = c.usb == USB_CONSOLE;
    let _ = l.write_str(match (off != 0, c.ssid_len == 0, console) {
        (true, _, true) => "off (USB Ethernet in console mode)",
        (true, _, false) => "off (no network in keyboard mode)",
        (false, true, true) => "on (no network set: USB Ethernet)",
        (false, true, false) => "on (no network set)",
        (false, false, true) => "on (USB Ethernet disabled)",
        (false, false, false) => "on",
    });
}

fn usb_text(l: &mut Line, usb: u8) {
    let _ = l.write_str(match usb {
        USB_KEYBOARD => "keyboards under Linux (the console is the display)",
        _ => "the console (+ USB Ethernet when Wi-Fi is off)",
    });
}

// ---- the lists (CPU speed, PSRAM chip select, SD card pins, display, USB) --

/// How many choices a line's list has (0: the line has no list).
fn choices(row: Row) -> usize {
    match row {
        Row::Cpu => CPU_PRESETS.len(),
        Row::Display => 1 + MODES.len(),
        Row::Usb => 2,
        Row::WifiEnable => 2,
        Row::Board => boards::BOARDS.len(),
        Row::PsramHigh => 2,
        Row::Qmi => 2,
        Row::SdClock => SD_CLOCK_NAMES.len(),
        Row::Psram => 1 + pins::CS1_PINS.iter().filter(|&&p| pins::exists(p)).count(),
        _ => 0,
    }
}

fn psram_choice(i: usize) -> u8 {
    if i == 0 {
        return CS_AUTO;
    }
    pins::CS1_PINS
        .iter()
        .copied()
        .filter(|&p| pins::exists(p))
        .nth(i - 1)
        .unwrap_or(CS_AUTO)
}

/// The SD card's blocks of four pins in the SPI order (RX, CSn, SCK, TX),
/// which also pick the SPI: GP0-3 SPI0, GP4-7 SPI0, GP8-11 SPI1, ...
/// (Left and Right step through them; any other four pins are typed, and
/// run on PIO0.)
fn sd_groups() -> usize {
    usize::from(pins::count() / 4)
}

/// The SD card's block of four pins, if its pins are one.
fn sd_group(c: &Config) -> Option<usize> {
    let base = c.sd[SD_MISO];
    let g = usize::from(base / 4);
    (base.is_multiple_of(4) && c.sd == [base, base + 1, base + 2, base + 3] && g < sd_groups())
        .then_some(g)
}

fn sd_group_name(l: &mut Line, g: usize) {
    let base = g * 4;
    let _ = write!(
        l,
        "GP{}-{} on SPI{}",
        base,
        base + 3,
        pins::spi_block(base as u8)
    );
}

/// The choice a line's value is now.
fn chosen(c: &Config, row: Row) -> Option<usize> {
    match row {
        Row::Cpu => board::ORDER.iter().position(|&p| p == c.cpu),
        Row::Display => Some(usize::from(c.display)),
        Row::Usb => Some(usize::from(c.usb)),
        Row::WifiEnable => Some(usize::from(c.wifi_off)),
        Row::Board => Some(usize::from(c.board)),
        Row::PsramHigh => Some(usize::from(c.psram_high)),
        Row::Qmi => Some(usize::from(c.qmi)),
        Row::SdClock => Some((c.sd_clock - SD_SAFE) as usize),
        Row::Psram => (0..choices(row)).find(|&i| psram_choice(i) == c.psram_cs),
        _ => None,
    }
}

fn choose(c: &mut Config, row: Row, i: usize) {
    match row {
        Row::Cpu => c.cpu = board::ORDER[i],
        Row::Display => {
            c.display = i as u8;
            if let Some(p) = c.mode().and_then(|m| board::preset_for(m.cpu_khz)) {
                c.cpu = p;
            }
            if c.display == 0 {
                c.usb = USB_CONSOLE;
            }
        }
        Row::Usb => c.usb = i as u8,
        Row::WifiEnable => c.wifi_off = i as u8,
        Row::Board => *c = with_own(Config::for_board(i as u8), c),
        Row::PsramHigh => c.psram_high = i as u8,
        Row::Qmi => c.qmi = i as u8,
        Row::SdClock => c.sd_clock = SD_SAFE + i as i8,
        Row::Psram => c.psram_cs = psram_choice(i),
        _ => {}
    }
}

/// What else uses pin `p`: the PSRAM, the SD card, the radio, the display,
/// I2S audio or a board power switch (leaving out the line being chosen).
fn pin_user(c: &Config, p: u8, except: Row) -> Option<&'static str> {
    if except != Row::Display
        && c.display != 0
        && c.hdmi_pins().iter().any(|&q| q == p || partner(q) == p)
    {
        return Some("HDMI");
    }
    if except != Row::Psram && c.psram_cs == p {
        return Some("PSRAM CS");
    }
    if except != Row::Sd && c.sd.contains(&p) {
        return Some("SD card");
    }
    if except != Row::I2s && c.i2s_pins().is_some_and(|i2s| i2s.contains(&p)) {
        return Some("I2S");
    }
    if let Some(&(_, n)) = c.board().power.iter().find(|&&(q, _)| q == p) {
        return Some(n);
    }
    c.wifi.iter().position(|&q| q == p).map(|i| WIFI_LABELS[i])
}

fn choice_text(c: &Config, row: Row, i: usize, l: &mut Line) {
    match row {
        Row::Cpu => {
            let p = usize::from(board::ORDER[i]);
            cpu_text(l, p);
            if p >= board::TESTED {
                let _ = write!(l, ", for HDMI");
            }
        }
        Row::Display => {
            display_text(l, i);
            if i > 0
                && let Some((p, u)) = c
                    .hdmi_pins()
                    .iter()
                    .flat_map(|&q| [q, partner(q)])
                    .find_map(|p| pin_user(c, p, row).map(|u| (p, u)))
            {
                let _ = write!(l, " (GP{} in use: {})", p, u);
            }
        }
        Row::Usb => usb_text(l, i as u8),
        Row::WifiEnable => wifi_enable_text(l, c, i as u8),
        Row::Board => {
            let _ = l.write_str(boards::get(i as u8).name);
        }
        Row::PsramHigh => psram_high_text(l, i as u8),
        Row::Qmi => qmi_text(l, i as u8),
        Row::SdClock => sd_clock_text(l, c, SD_SAFE + i as i8),
        Row::Psram => match psram_choice(i) {
            CS_AUTO => {
                let _ = write!(l, "find at boot");
            }
            p => {
                gp(l, p);
                if let Some(u) = pin_user(c, p, row) {
                    let _ = write!(l, " (in use: {})", u);
                }
            }
        },
        _ => {}
    }
}

fn label(row: Row) -> &'static str {
    match row {
        Row::Board => "Board",
        Row::Name => "System name",
        Row::Cpu => "CPU speed",
        Row::Psram => "PSRAM chip select",
        Row::PsramHigh => "PSRAM past 8 MiB",
        Row::Qmi => "Flash/PSRAM clock",
        Row::Sd => "SD card pins",
        Row::SdClock => "SD card clock",
        Row::Wifi(i) => WIFI_LABELS[i],
        Row::WifiEnable => "Wi-Fi",
        Row::Ssid => "Wi-Fi network",
        Row::Pass => "Wi-Fi passphrase",
        Row::RootPw => "Root password",
        Row::Display => "Display",
        Row::HdmiPins => "HDMI pins",
        Row::I2s => "I2S audio",
        Row::Usb => "USB port (Linux)",
        Row::Countdown => "Setup countdown",
        Row::Home => "Home (/home)",
        Row::FindPsram => "Find and test the PSRAM",
        Row::TestSd => "Test the SD card",
        Row::TestRadio => "Test the Wi-Fi radio",
        Row::TestI2s => "Test I2S audio (1000 Hz tone)",
        Row::InitHome => "Initialize /home (erases it)",
        Row::Save => "Save",
        Row::Revert => "Revert to the saved settings",
        Row::Defaults => "Restore the defaults",
        Row::Reboot => "Reboot",
        Row::RebootSetup => "Reboot to setup",
    }
}

fn is_action(row: Row) -> bool {
    matches!(
        row,
        Row::FindPsram
            | Row::TestSd
            | Row::TestRadio
            | Row::TestI2s
            | Row::InitHome
            | Row::Save
            | Row::Revert
            | Row::Defaults
            | Row::Reboot
            | Row::RebootSetup
    )
}

// The terminal's own colours, so the screen reads well in any theme:
// default text, a reverse-video title bar and selection, bold values and
// messages, and black on yellow only for a field being typed into.
const BODY: &[u8] = b"\x1b[0m";
const HEAD: &[u8] = b"\x1b[0;1;7m";
const VALUE: &[u8] = b"\x1b[0;1m";
const SEL: &[u8] = b"\x1b[0;1;7m";
const EDIT: &[u8] = b"\x1b[0;30;43m";
const NOTE: &[u8] = b"\x1b[0;1m";
/// A line the board sets (`locked`).
const DIM: &[u8] = b"\x1b[0;2m";

/// Whether the board sets this line: a known board's pins (the SD card's
/// and the HDMI pins only if it has them).
fn locked(c: &Config, row: Row) -> bool {
    c.board_fixed()
        && match row {
            Row::Psram | Row::Wifi(_) => true,
            Row::Sd => c.board().sd.is_some(),
            Row::HdmiPins => c.board().hdmi.is_some(),
            _ => false,
        }
}

fn goto(line: usize) {
    goto_at(line, 1);
}

fn goto_at(line: usize, col: usize) {
    let mut l = Line::new();
    let _ = write!(l, "\x1b[{};{}H", line, col);
    console::ring_write(l.as_bytes());
}

/// The screen line of ROWS[i] (a row shown, `shown`).
fn line_of(st: &State, i: usize) -> usize {
    FIRST_LINE + i - st.top
}

/// How many rows the screen shows: the lines between the title and the
/// status line.
fn visible(st: &State) -> usize {
    st.lines - 1 - FIRST_LINE
}

/// The status line; the keys' line is under it, the last.
fn status_line(st: &State) -> usize {
    st.lines - 1
}

fn shown(st: &State, i: usize) -> bool {
    (st.top..st.top + visible(st)).contains(&i)
}

/// Scroll so the chosen row is shown, with no blank lines under the last
/// row; whether the screen moved.
fn scroll(st: &mut State) -> bool {
    let vis = visible(st);
    let top = st
        .top
        .min(ROWS.len().saturating_sub(vis))
        .min(st.sel)
        .max((st.sel + 1).saturating_sub(vis));
    let moved = top != st.top;
    st.top = top;
    moved
}

/// The open list, drawn as a box under its line (or above the status line
/// if it would reach it), lined up with the values.
fn draw_pick(st: &State, pk: &Pick) {
    const COL: usize = 22;
    const MAX_W: usize = 80 - COL - 3;
    let n = choices(pk.row);
    let mut w = 0;
    for i in 0..n {
        let mut t = Line::new();
        choice_text(&st.cfg, pk.row, i, &mut t);
        w = w.max(t.len);
    }
    let w = w.min(MAX_W);
    let top = (line_of(st, st.sel) + 1)
        .min(status_line(st).saturating_sub(n + 3))
        .max(FIRST_LINE);
    let edge = |line: usize, l: &str, r: &str| {
        goto_at(line, COL);
        console::ring_write(BODY);
        console::ring_write(l.as_bytes());
        for _ in 0..w + 2 {
            console::ring_write("─".as_bytes());
        }
        console::ring_write(r.as_bytes());
    };
    edge(top, "┌", "┐");
    for i in 0..n {
        let mut t = Line::new();
        let _ = t.write_str(" ");
        choice_text(&st.cfg, pk.row, i, &mut t);
        t.len = t.len.min(w + 1);
        while t.len < w + 2 {
            let _ = t.write_str(" ");
        }
        goto_at(top + 1 + i, COL);
        console::ring_write(BODY);
        console::ring_write("│".as_bytes());
        console::ring_write(if i == pk.at { SEL } else { VALUE });
        console::ring_write(t.as_bytes());
        console::ring_write(BODY);
        console::ring_write("│".as_bytes());
    }
    edge(top + 1 + n, "└", "┘");
}

fn draw_row(st: &State, i: usize) {
    if !shown(st, i) {
        return;
    }
    let row = ROWS[i];
    goto(line_of(st, i));
    console::ring_write(BODY);
    console::ring_write(b"\x1b[K");
    let editing = st.edit.as_ref().filter(|e| e.row == row);
    let sel = i == st.sel;
    let mut l = Line::new();
    if is_action(row) {
        let _ = write!(l, "  > {:<76}", label(row));
        console::ring_write(if sel { SEL } else { BODY });
        console::ring_write(l.as_bytes());
        console::ring_write(BODY);
        return;
    }
    // the label, then the value in its own colour
    let _ = write!(l, "  {:<20} ", label(row));
    let dim = locked(&st.cfg, row);
    console::ring_write(if sel {
        SEL
    } else if dim {
        DIM
    } else {
        BODY
    });
    console::ring_write(l.as_bytes());
    let width = 80 - l.len;
    let mut v = Line::new();
    match editing {
        Some(e) => {
            // the end of what is typed, if it is longer than the line
            let from = (e.len + 1).saturating_sub(width);
            if row == Row::RootPw {
                for _ in from..e.len {
                    let _ = v.write_str("*");
                }
            } else {
                let _ = v.write_str(core::str::from_utf8(&e.buf[from..e.len]).unwrap_or(""));
            }
            let _ = v.write_str("_");
        }
        None => {
            value(st, row, &mut v);
            // the dimming says it too: the note only where it fits
            const NOTE_BOARD: &str = "  (the board's)";
            if dim && v.len + NOTE_BOARD.len() <= width {
                let _ = v.write_str(NOTE_BOARD);
            }
        }
    }
    // never past the line's end (a long network name or passphrase)
    v.len = v.len.min(width);
    while v.len < width {
        let _ = v.write_str(" ");
    }
    console::ring_write(if editing.is_some() {
        EDIT
    } else if sel {
        SEL
    } else if dim {
        DIM
    } else {
        VALUE
    });
    console::ring_write(v.as_bytes());
    console::ring_write(BODY);
}

fn draw_status(st: &State) {
    goto(status_line(st));
    console::ring_write(BODY);
    console::ring_write(b"\x1b[K  ");
    console::ring_write(NOTE);
    console::ring_write(&st.status.as_bytes()[..st.status.len.min(78)]);
    console::ring_write(BODY);
}

/// The whole screen. Each line is sent as it is drawn, with the console
/// polled in between, so the 4 KB out ring never overflows.
fn draw(hw: &mut Hw, st: &State) {
    console::ring_write(b"\x1b[?25l");
    console::ring_write(BODY);
    console::ring_write(b"\x1b[2J\x1b[H");
    console::ring_write(HEAD);
    let mut l = Line::new();
    let _ = write!(
        l,
        " RP2350 Setup{:>67}",
        {
            let mut r = Line::new();
            let _ = write!(
                r,
                "{}, {} GPIOs, running at {} MHz ",
                pins::chip_name(),
                pins::count(),
                hw.sys_hz / 1_000_000
            );
            r
        }
        .as_str()
    );
    console::ring_write(l.as_bytes());
    for i in st.top..ROWS.len().min(st.top + visible(st)) {
        draw_row(st, i);
        flush(hw);
    }
    draw_status(st);
    goto(st.lines);
    console::ring_write(
        "\x1b[K  ↑↓ choose   ←→ change   Enter pick, edit or run   Esc cancel   Ctrl-L redraw"
            .as_bytes(),
    );
    if let Some(pk) = &st.pick {
        draw_pick(st, pk);
    }
    flush(hw);
}

impl Line {
    fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes()).unwrap_or("")
    }
}
impl core::fmt::Display for Line {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The terminal's height: the cursor sent to the bottom right corner, then
/// its position asked for (DSR 6, answered `ESC [ line ; column R`), and
/// put back. `DEFAULT_LINES` if no answer comes in 300 ms, at least that,
/// and at most 200. Keys pressed meanwhile are dropped.
#[inline(never)]
fn terminal_lines(hw: &mut Hw) -> usize {
    console::ring_write(b"\x1b7\x1b[999;999H\x1b[6n\x1b8");
    flush(hw);
    let t0 = io::now_us();
    // 0: wait for ESC; 1: '['; 2: the line's digits; 3: the column's
    let (mut state, mut n) = (0, 0usize);
    while io::now_us() - t0 < 300_000 {
        poll(hw.con);
        let Some(b) = console::ring_getc() else {
            continue;
        };
        state = match (state, b) {
            (_, 0x1b) => 1,
            (1, b'[') => {
                n = 0;
                2
            }
            (2, b'0'..=b'9') => {
                n = (n * 10 + usize::from(b - b'0')).min(1000);
                2
            }
            (2, b';') => 3,
            (3, b'0'..=b'9') => 3,
            (3, b'R') => return n.clamp(DEFAULT_LINES, 200),
            _ => 0,
        };
    }
    DEFAULT_LINES
}

/// The terminal's height asked again (it may have been resized), then the
/// whole screen.
fn redraw(hw: &mut Hw, st: &mut State) {
    st.lines = terminal_lines(hw);
    scroll(st);
    draw(hw, st);
}

/// Let the console send what is queued (while a terminal takes it).
fn flush(hw: &mut Hw) {
    let t0 = io::now_us();
    while !console::out_empty() && console::terminal_open() && io::now_us() - t0 < 200_000 {
        poll(hw.con);
    }
}

/// Change the line's value by one step.
fn step(st: &mut State, row: Row, dir: i8) {
    if row == Row::Board {
        // a board sets every pin: only from its list, on purpose
        status(
            st,
            format_args!("Enter opens the list of boards; one sets all of this board's pins."),
        );
        return;
    }
    let c = &mut st.cfg;
    let n = choices(row);
    if n > 0 {
        let at = chosen(c, row).map_or(0, |a| {
            (a as isize + dir as isize).rem_euclid(n as isize) as usize
        });
        choose(c, row, at);
        return;
    }
    match row {
        Row::Wifi(i) => c.wifi[i] = pins::next_pin(c.wifi[i], dir),
        Row::Sd => {
            let n = sd_groups() as isize;
            // from typed pins: the block MISO is in, then on from there
            let g = sd_group(c).map_or(isize::from(c.sd[SD_MISO] / 4), |g| {
                g as isize + dir as isize
            });
            let g = g.rem_euclid(n) as u8;
            c.sd = [4 * g, 4 * g + 1, 4 * g + 2, 4 * g + 3];
            let used =
                c.sd.iter()
                    .find_map(|&p| pin_user(c, p, row).map(|u| (p, u)));
            if let Some((p, u)) = used {
                status(st, format_args!("GP{} is in use: {}.", p, u));
            }
        }
        Row::Countdown => {
            let v = i16::from(c.countdown) + i16::from(dir);
            c.countdown = v.clamp(0, i16::from(config::COUNTDOWN_MAX)) as u8;
        }
        _ => {}
    }
}

#[inline(never)]
fn start_edit(st: &mut State, row: Row) {
    let mut e = Edit {
        row,
        buf: [0; 64],
        len: 0,
    };
    let mut put = |s: &[u8]| {
        let n = s.len().min(64);
        e.buf[..n].copy_from_slice(&s[..n]);
        e.len = n;
    };
    let mut l = Line::new();
    match row {
        Row::Name => put(st.cfg.name()),
        Row::Ssid => put(st.cfg.ssid()),
        Row::Pass => put(st.cfg.pass()),
        // typed new each time: only its hash is kept
        Row::RootPw => {}
        Row::Wifi(i) => {
            let _ = write!(l, "{}", st.cfg.wifi[i]);
            put(l.as_bytes())
        }
        Row::Countdown => {
            let _ = write!(l, "{}", st.cfg.countdown);
            put(l.as_bytes())
        }
        Row::HdmiPins => {
            let [a, b, c, d] = st.cfg.hdmi_pins();
            let _ = write!(l, "{} {} {} {}", a, b, c, d);
            put(l.as_bytes())
        }
        Row::I2s => {
            if let Some([lrc, bclk, din]) = st.cfg.i2s_pins() {
                let _ = write!(l, "{} {} {}", lrc, bclk, din);
                put(l.as_bytes());
            }
        }
        Row::Sd => {
            let [a, b, c, d] = st.cfg.sd;
            let _ = write!(l, "{} {} {} {}", a, b, c, d);
            put(l.as_bytes())
        }
        _ => return,
    }
    st.edit = Some(e);
    if row == Row::Sd {
        status(
            st,
            format_args!(
                "MISO CS SCK MOSI, any four pins (off the SPI order: on PIO0), then Enter."
            ),
        );
    } else if row == Row::HdmiPins {
        status(
            st,
            format_args!("The + pins of CK, D0, D1, D2 (GP12-19, one per pair), then Enter."),
        );
    } else if row == Row::I2s {
        status(
            st,
            format_args!("LRC BCLK DIN, three pins (empty: off), then Enter."),
        );
    } else if row == Row::RootPw {
        status(
            st,
            format_args!("The new password, then Enter (empty: none); Esc keeps it as it is."),
        );
    } else if row == Row::Name {
        status(
            st,
            format_args!(
                "Letters, digits and hyphens (Linux's hostname), then Enter; empty: rp2350."
            ),
        );
    } else {
        status(st, format_args!("Type, then Enter; Esc cancels."));
    }
}

/// `N` pin numbers, as "4 5 6 7", "GP4, GP5, GP6, GP7" or the like.
fn parse_pins<const N: usize>(text: &[u8]) -> Option<[u8; N]> {
    let mut pins = [0u8; N];
    let mut n = 0;
    let words = core::str::from_utf8(text)
        .ok()?
        .split([' ', ','])
        .filter(|w| !w.is_empty());
    for w in words {
        let w = w
            .strip_prefix("GP")
            .or_else(|| w.strip_prefix("gp"))
            .unwrap_or(w);
        *pins.get_mut(n)? = w.parse::<u8>().ok()?;
        n += 1;
    }
    (n == N).then_some(pins)
}

#[inline(never)]
fn finish_edit(st: &mut State) {
    if st.edit.as_ref().is_some_and(|e| e.row == Row::RootPw) {
        root_password(st);
        return;
    }
    if st.edit.as_ref().is_some_and(|e| e.row == Row::Pass) {
        if let Some(e) = st.edit.as_ref() {
            if e.len != 0 && !(8..=63).contains(&e.len) {
                clear_edit(&mut st.edit);
                status(
                    st,
                    format_args!("A WPA passphrase is 8 to 63 characters (or none)."),
                );
                return;
            }
            st.cfg.pass = [0; 64];
            st.cfg.pass[..e.len].copy_from_slice(&e.buf[..e.len]);
            st.cfg.pass_len = e.len as u8;
        }
        clear_edit(&mut st.edit);
        status(st, format_args!(""));
        return;
    }
    let Some(e) = st.edit.take() else { return };
    let text = &e.buf[..e.len];
    let num = || -> Option<u8> {
        let s = core::str::from_utf8(text).ok()?.trim();
        let s = s
            .strip_prefix("GP")
            .or_else(|| s.strip_prefix("gp"))
            .unwrap_or(s);
        s.parse::<u8>().ok()
    };
    let c = &mut st.cfg;
    match e.row {
        Row::Name => {
            // empty: the default name
            if e.len != 0 && !config::name_ok(text) {
                status(
                    st,
                    format_args!(
                        "1 to 32 letters, digits and hyphens, not starting or ending with one."
                    ),
                );
                return;
            }
            c.name = [0; config::NAME_MAX];
            c.name[..e.len].copy_from_slice(text);
            c.name_len = e.len as u8;
        }
        Row::Ssid => {
            if e.len > 32 {
                status(st, format_args!("A network name is at most 32 bytes."));
                return;
            }
            c.ssid = [0; 32];
            c.ssid[..e.len].copy_from_slice(text);
            c.ssid_len = e.len as u8;
        }
        Row::Pass => unreachable!(),
        Row::Wifi(i) => {
            let Some(p) = num().filter(|&p| pins::exists(p)) else {
                status(
                    st,
                    format_args!("Not a pin of this chip (GP0-GP{}).", pins::count() - 1),
                );
                return;
            };
            c.wifi[i] = p;
        }
        Row::Sd => {
            let Some(sd) = parse_pins::<4>(text) else {
                status(
                    st,
                    format_args!("Four pins: MISO CS SCK MOSI, e.g. 6 9 7 8."),
                );
                return;
            };
            let was = c.sd;
            c.sd = sd;
            if let Err(e) = c.check_sd().and_then(|_| c.check_pio0()) {
                c.sd = was;
                status(st, format_args!("{}.", e));
                return;
            }
        }
        Row::HdmiPins => {
            let Some(pins) = parse_pins::<4>(text) else {
                status(
                    st,
                    format_args!("Four pins: CK+ D0+ D1+ D2+, e.g. 14 12 18 16."),
                );
                return;
            };
            if let Err(e) = glass::hstx::check_pins(pins) {
                status(st, format_args!("{}.", e));
                return;
            }
            c.hdmi = if pins == DVI_SOCK { [0; 4] } else { pins };
        }
        Row::I2s => {
            if text.iter().all(|b| b.is_ascii_whitespace()) {
                c.i2s = [0; 3];
            } else {
                let Some(pins) = parse_pins::<3>(text) else {
                    status(
                        st,
                        format_args!("Three pins: LRC BCLK DIN, e.g. 20 21 22 (empty: off)."),
                    );
                    return;
                };
                let was = c.i2s;
                c.i2s = pins;
                if let Err(e) = c.check_i2s() {
                    c.i2s = was;
                    status(st, format_args!("{}.", e));
                    return;
                }
                if let Some(active) = c.i2s_pins()
                    && let Some((p, u)) = active
                        .iter()
                        .find_map(|&p| pin_user(c, p, Row::I2s).map(|u| (p, u)))
                {
                    status(st, format_args!("GP{} is in use: {}.", p, u));
                    return;
                }
            }
        }
        Row::Countdown => match num().filter(|&n| n <= config::COUNTDOWN_MAX) {
            Some(n) => c.countdown = n,
            None => {
                status(st, format_args!("0 to 60 seconds."));
                return;
            }
        },
        _ => {}
    }
    status(st, format_args!(""));
}

/// Wipe an `Edit` buffer in place before clearing its `Option` so no copy of
/// secret bytes remains behind in `State` or on the stack.
fn clear_edit(slot: &mut Option<Edit>) {
    if let Some(e) = slot.as_mut() {
        wipe(&mut e.buf);
        e.len = 0;
    }
    *slot = None;
}

/// The root password typed: the first time, ask for it again; the second,
/// if the two match, keep its hash. Empty the first time: no password.
#[inline(never)]
fn root_password(st: &mut State) {
    let e_len = match st.edit.as_ref() {
        Some(e) => e.len,
        None => return,
    };
    if st.pw_first.is_none() {
        if e_len == 0 {
            clear_edit(&mut st.edit);
            st.cfg.root = [0; rootpw::HASH_LEN];
            status(
                st,
                format_args!("No root password: root logs in without one. Not saved yet."),
            );
            return;
        }
        st.pw_first = Some(Edit {
            row: Row::RootPw,
            buf: [0; 64],
            len: e_len,
        });
        if let (Some(f), Some(e)) = (st.pw_first.as_mut(), st.edit.as_mut()) {
            f.buf[..e_len].copy_from_slice(&e.buf[..e_len]);
            wipe(&mut e.buf);
            e.len = 0;
        }
        status(st, format_args!("Once more, to check it, then Enter."));
        return;
    }
    let matched = match (st.pw_first.as_ref(), st.edit.as_ref()) {
        (Some(f), Some(e)) => f.buf[..f.len] == e.buf[..e.len],
        _ => false,
    };
    if matched {
        let s = salt(st.noise);
        if let Some(e) = st.edit.as_ref() {
            st.cfg.root = rootpw::hash(&e.buf[..e.len], &s);
        }
        status(st, format_args!("Root password set; not saved yet."));
    } else {
        status(
            st,
            format_args!("The two didn't match: the root password is as it was."),
        );
    }
    clear_edit(&mut st.pw_first);
    clear_edit(&mut st.edit);
}

/// Zero a secret buffer with volatile writes so LLVM cannot elide the scrub.
#[inline(never)]
fn wipe(buf: &mut [u8]) {
    for b in buf {
        // SAFETY: `b` is a valid, aligned mutable reference inside `buf`.
        unsafe { core::ptr::write_volatile(b, 0) };
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

/// Read up to 192 bits from the RP2350 hardware TRNG (0x400f0000), returning
/// 0s on timeout so setup never hangs if the block fails its self-tests.
#[inline(never)]
fn trng_words() -> [u32; 6] {
    const RESETS_CLR: usize = 0x4002_3000;
    const RESETS_DONE: usize = 0x4002_0008;
    const RST_TRNG: u32 = 1 << 25;
    const TRNG: usize = 0x400f_0000;
    const RNG_IMR: usize = TRNG + 0x100;
    const RNG_ISR: usize = TRNG + 0x104;
    const RNG_ICR: usize = TRNG + 0x108;
    const TRNG_CONFIG: usize = TRNG + 0x10c;
    const EHR_DATA0: usize = TRNG + 0x114;
    const RND_SOURCE_ENABLE: usize = TRNG + 0x12c;
    const SAMPLE_CNT1: usize = TRNG + 0x130;
    const TRNG_DEBUG_CONTROL: usize = TRNG + 0x138;
    const TRNG_SW_RESET: usize = TRNG + 0x140;
    const RST_BITS_COUNTER: usize = TRNG + 0x1bc;
    const SAMPLE_CNT: u32 = 1000;

    let start = || {
        io::wr(RND_SOURCE_ENABLE, 0);
        io::wr(TRNG_SW_RESET, 1);
        for _ in 0..1000 {
            io::wr(SAMPLE_CNT1, SAMPLE_CNT);
            if io::rd(SAMPLE_CNT1) == SAMPLE_CNT {
                break;
            }
            let w0 = io::now_us();
            while io::now_us().wrapping_sub(w0) < 1 {}
        }
        io::wr(RNG_IMR, 0xf);
        io::wr(TRNG_CONFIG, 0);
        io::wr(TRNG_DEBUG_CONTROL, 0);
        io::wr(RNG_ICR, 0xf);
        io::wr(RST_BITS_COUNTER, 1);
        io::wr(RND_SOURCE_ENABLE, 1);
    };

    io::wr(RESETS_CLR, RST_TRNG);
    let t0 = io::now_us();
    while io::rd(RESETS_DONE) & RST_TRNG == 0 {
        if io::now_us().wrapping_sub(t0) > 10_000 {
            return [0; 6];
        }
    }
    start();

    let mut out = [0u32; 6];
    let t1 = io::now_us();
    while io::now_us().wrapping_sub(t1) < 100_000 {
        let isr = io::rd(RNG_ISR);
        if isr & (1 << 1) != 0 {
            // AUTOCORR_ERR is sticky and halts the TRNG until SW reset.
            start();
        } else if isr & 0xc != 0 {
            io::wr(RNG_ICR, isr & 0xc);
        } else if isr & 1 != 0 {
            for (i, w) in out.iter_mut().enumerate() {
                *w = io::rd(EHR_DATA0 + 4 * i);
            }
            io::wr(RNG_ICR, 0xf);
            break;
        }
    }
    io::wr(RND_SOURCE_ENABLE, 0);
    out
}

/// A salt for the root password: RP2350 hardware TRNG output mixed with key
/// timestamps (`State::noise`) and the current timer.
fn salt(noise: u64) -> [u8; rootpw::SALT_BYTES] {
    let hw = trng_words();
    let mut x = noise ^ io::now_us() ^ (u64::from(hw[4]) | (u64::from(hw[5]) << 32));
    let mut s = [0u8; rootpw::SALT_BYTES];
    for (idx, chunk) in s.chunks_mut(8).enumerate() {
        let h =
            u64::from(hw[(idx * 2) % hw.len()]) | (u64::from(hw[(idx * 2 + 1) % hw.len()]) << 32);
        x = x.wrapping_add(0x9e37_79b9_7f4a_7c15) ^ h;
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        chunk.copy_from_slice(&z.to_le_bytes()[..chunk.len()]);
    }
    s
}

/// Whether the SD card's pins can be tried: valid on their own, and none
/// the radio or the PSRAM has.
fn sd_pins_ok(st: &mut State) -> bool {
    if let Err(e) = st.cfg.check_sd().and_then(|_| st.cfg.check_pio0()) {
        status(st, format_args!("{}.", e));
        return false;
    }
    if let Some((p, u)) = st
        .cfg
        .sd
        .iter()
        .find_map(|&p| pin_user(&st.cfg, p, Row::Sd).map(|u| (p, u)))
    {
        status(st, format_args!("GP{} is in use: {}.", p, u));
        return false;
    }
    true
}

/// Whether the I2S audio pins can be tried: configured, valid on their own,
/// and none another peripheral has.
fn i2s_pins_ok(st: &mut State) -> Option<[u8; 3]> {
    let Some(i2s) = st.cfg.i2s_pins() else {
        status(
            st,
            format_args!("I2S audio is off: set LRC, BCLK and DIN on the I2S audio line first."),
        );
        return None;
    };
    if let Err(e) = st.cfg.check_i2s() {
        status(st, format_args!("{}.", e));
        return None;
    }
    if let Some((p, u)) = i2s
        .iter()
        .find_map(|&p| pin_user(&st.cfg, p, Row::I2s).map(|u| (p, u)))
    {
        status(st, format_args!("GP{} is in use: {}.", p, u));
        return None;
    }
    Some(i2s)
}

#[inline(never)]
fn action(hw: &mut Hw, st: &mut State, row: Row) {
    match row {
        Row::FindPsram => {
            // the chip select (the one set first, then the free CS1 pins),
            // its size, then every byte written and read back
            status(st, format_args!("Looking for the PSRAM..."));
            draw_status(st);
            flush(hw);
            let used = st.cfg.used_pins();
            let mut cands = [0u8; 4];
            let mut n = 0;
            if st.cfg.psram_cs != CS_AUTO {
                cands[0] = st.cfg.psram_cs;
                n = 1;
            }
            for &p in &pins::CS1_PINS {
                if pins::exists(p) && used.name(p).is_none() && n < cands.len() {
                    cands[n] = p;
                    n += 1;
                }
            }
            board::flash_clock(hw.sys_hz, st.cfg.qmi_max_hz());
            let Ok(ps) = board::psram_init(None, &cands[..n], hw.sys_hz, st.cfg.qmi_max_hz())
            else {
                status(
                    st,
                    format_args!(
                        "No PSRAM answered on GP0, GP8, GP19 or GP47 (pins in use skipped)."
                    ),
                );
                return;
            };
            st.cfg.psram_cs = ps.cs;
            let mut shown = u64::MAX;
            let r = board::psram_test(ps.size, |done| {
                let pct = u64::from(done) * 100 / (2 * u64::from(ps.size));
                if pct != shown {
                    shown = pct;
                    status(
                        st,
                        format_args!(
                            "PSRAM found on GP{}, {} KiB: testing, {}%",
                            ps.cs,
                            ps.size >> 10,
                            pct
                        ),
                    );
                    draw_status(st);
                }
                poll(hw.con);
            });
            pins::release(ps.cs);
            match r {
                Ok(()) => status(
                    st,
                    format_args!(
                        "PSRAM on GP{}: {} KiB at {} MHz, test passed.{}",
                        ps.cs,
                        ps.size >> 10,
                        ps.sck_hz / 1_000_000,
                        if ps.size > 8 << 20 {
                            ""
                        } else {
                            " Nothing past 8 MiB."
                        }
                    ),
                ),
                Err((at, want, got)) => status(
                    st,
                    format_args!(
                        "PSRAM on GP{}, {} KiB: FAILED at {:#x}, wrote {:08x}, read {:08x}.",
                        ps.cs,
                        ps.size >> 10,
                        at,
                        want,
                        got
                    ),
                ),
            }
        }
        Row::TestSd => {
            if !sd_pins_ok(st) {
                return;
            }
            st.cfg.board().power_up();
            status(st, format_args!("Talking to the SD card..."));
            draw_status(st);
            flush(hw);
            let p = sd::SdPins(st.cfg.sd);
            let bus = sd::BoardSd::new(p, hw.resets, hw.peri_hz, hw.sys_hz, st.cfg.pio0_base());
            let mut card = sdcard::SdCard::new(bus, st.cfg.sd_hz(hw.sys_hz));
            card.start();
            let n = card.sectors();
            if n == 0 {
                sd::BoardSd::release(p);
                status(st, format_args!("No SD card answered on these pins."));
                return;
            }
            // decimal GB, as cards are sold
            let gb10 = n * 512 / 100_000_000;
            let hz = card.bus.clock();
            status(
                st,
                format_args!(
                    "SD card: {}.{} GB. Reading 16 MiB at {} MHz...",
                    gb10 / 10,
                    gb10 % 10,
                    Mhz(hz / 1000)
                ),
            );
            draw_status(st);
            flush(hw);
            let r = sd_soak(hw, &mut card);
            let now = card.bus.clock();
            sd::BoardSd::release(p);
            match r {
                Err(what) => status(
                    st,
                    format_args!(
                        "{}.{} GB, {} MHz: {}.",
                        gb10 / 10,
                        gb10 % 10,
                        Mhz(hz / 1000),
                        what
                    ),
                ),
                Ok(()) if now != hz => status(
                    st,
                    format_args!(
                        "{}.{} GB: errors at {} MHz ({} tries failed); fell back to {} MHz.",
                        gb10 / 10,
                        gb10 % 10,
                        Mhz(hz / 1000),
                        card.stats.errors,
                        Mhz(now / 1000)
                    ),
                ),
                Ok(()) => status(
                    st,
                    format_args!(
                        "{}.{} GB at {} MHz: 16 MiB read, 64 KiB rewritten; {} tries failed.",
                        gb10 / 10,
                        gb10 % 10,
                        Mhz(hz / 1000),
                        card.stats.errors
                    ),
                ),
            }
        }
        Row::TestRadio => {
            if let Err(e) = st.cfg.check_pio0() {
                status(st, format_args!("{}.", e));
                return;
            }
            status(st, format_args!("Powering the radio up..."));
            draw_status(st);
            flush(hw);
            let v = wifi::probe(
                hw.resets,
                hw.sys_hz,
                wifi::RadioPins(st.cfg.wifi, st.cfg.pio0_base()),
            );
            if v == 0xfeed_bead {
                status(st, format_args!("The Wi-Fi radio answers."));
            } else {
                status(
                    st,
                    format_args!(
                        "No Wi-Fi radio answered (read {:#010x}, want 0xfeedbead).",
                        v
                    ),
                );
            }
        }
        Row::TestI2s => {
            let Some(i2s) = i2s_pins_ok(st) else {
                return;
            };
            st.cfg.board().power_up();
            let [lrc, bclk, din] = i2s;
            status(
                st,
                format_args!(
                    "Playing 1000 Hz tone (LRC GP{}, BCLK GP{}, DIN GP{}) - any key stops.",
                    lrc, bclk, din
                ),
            );
            draw_status(st);
            flush(hw);
            console::ring_drain_input();
            i2s::test_tone(hw.resets, hw.sys_hz, i2s, || {
                poll(hw.con);
                console::ring_getc().is_none()
            });
            wait_us(hw, 30_000);
            console::ring_drain_input();
            status(st, format_args!("1000 Hz test tone stopped."));
        }
        Row::InitHome => init_home(hw, st),
        Row::Save => save(st),
        Row::Revert => match st.saved {
            Some(c) => {
                st.cfg = c;
                status(st, format_args!("Back to the saved settings."));
            }
            None => {
                st.cfg = Config::defaults_from_flash();
                status(
                    st,
                    format_args!("Nothing is saved yet: back to the defaults."),
                );
            }
        },
        Row::Defaults => {
            st.cfg = with_own(Config::for_board(st.cfg.board), &st.cfg);
            status(
                st,
                format_args!(
                    "The board's defaults restored (network and name kept); not saved yet."
                ),
            );
        }
        Row::Reboot => reboot(hw, st, boot::REQ_NO_COUNTDOWN),
        Row::RebootSetup => reboot(hw, st, boot::REQ_SETUP),
        _ => {}
    }
}

/// A whole-chip reset into the saved settings (`REQ_NO_COUNTDOWN`: Linux,
/// no countdown) or into setup again (`REQ_SETUP`), after a y if what is
/// on the screen isn't saved.
fn reboot(hw: &mut Hw, st: &mut State, req: u32) {
    if Some(st.cfg) != st.saved {
        status(
            st,
            format_args!("The changes aren't saved: y reboots without them, other keys cancel."),
        );
        draw_status(st);
        if !matches!(read_key(hw, st), Key::Char(b'y' | b'Y')) {
            status(st, format_args!("Not rebooted."));
            return;
        }
    }
    console::ring_write(b"\x1b[0m\x1b[2J\x1b[H\x1b[?25h");
    console::ring_print("nativeboot: rebooting\n");
    flush(hw);
    console::ring_drain_input();
    wait_us(hw, 100_000);
    // the boot after counts from the start: this one was setup's
    boot::set_failed_boots(0);
    boot::request_next(req);
    boot::reboot();
}

/// Save: the config checked, written, read back. Its own frame, not
/// `action`'s: the sector image (1 KiB) would otherwise stay on core 0's
/// small stack (8 KiB, main.rs) through the tests too.
#[inline(never)]
fn save(st: &mut State) {
    if let Err(e) = st.cfg.check() {
        status(st, format_args!("Not saved: {}.", e));
        return;
    }
    let mut img = [0u8; config::LEN];
    st.cfg.encode(&mut img);
    if let Err(e) = flash::write_config(&img) {
        status(
            st,
            format_args!("Not saved: the flash write failed ({}).", e),
        );
        return;
    }
    if Config::load().ok() != Some(st.cfg) {
        status(
            st,
            format_args!("Not saved: the flash reads back differently."),
        );
        return;
    }
    st.saved = Some(st.cfg);
    status(st, format_args!("Saved: Reboot to boot with it."));
}

/// Make /home an empty jffs2, asking first unless it is erased already.
#[inline(never)]
fn init_home(hw: &mut Hw, st: &mut State) {
    let ask = match st.home {
        flash::Home::Erased => None,
        flash::Home::Jffs2 => Some("files, /root, SSH host keys"),
        flash::Home::Other => Some("data that isn't jffs2"),
    };
    if let Some(what) = ask {
        status(
            st,
            format_args!("Erase /home ({})? y erases it, other keys cancel.", what),
        );
        draw_status(st);
        if !matches!(read_key(hw, st), Key::Char(b'y' | b'Y')) {
            status(st, format_args!("/home left as it was."));
            return;
        }
    }
    let mut shown = u32::MAX;
    let r = flash::format_home(|done, of| {
        let pct = done * 100 / of;
        if pct != shown {
            shown = pct;
            status(st, format_args!("Initializing /home: {}%", pct));
            draw_status(st);
        }
        poll(hw.con);
    });
    st.home = flash::home();
    match r {
        Ok(()) => status(
            st,
            format_args!("/home is an empty jffs2: Linux mounts it from the next boot on."),
        ),
        Err(e) => status(
            st,
            format_args!("Not initialized: the flash write failed ({}).", e),
        ),
    }
}

/// `c` with the network, the system name and the root password of `from`.
fn with_own(mut c: Config, from: &Config) -> Config {
    c.root = from.root;
    c.name = from.name;
    c.name_len = from.name_len;
    c.ssid = from.ssid;
    c.ssid_len = from.ssid_len;
    c.pass = from.pass;
    c.pass_len = from.pass_len;
    c.wifi_off = from.wifi_off;
    c
}

/// Run the screen until the user reboots (`reboot`): into the saved
/// settings, or into setup again. Setup never goes on to boot Linux
/// itself, so the boot always starts from a reset, at the saved CPU speed.
#[inline(never)]
pub fn run(hw: &mut Hw, cfg: Config, saved: Option<Config>, why: Why) -> ! {
    // someone is here: the boots before are forgiven, this one counts
    boot::set_failed_boots(1);
    let mut st = State {
        cfg,
        saved,
        sel: 0,
        top: 0,
        lines: DEFAULT_LINES,
        edit: None,
        pw_first: None,
        noise: io::now_us(),
        pick: None,
        status: Line::new(),
        home: flash::home(),
        dtr: console::terminal_open(),
        cr: false,
    };
    match why {
        Why::Empty => status(
            &mut st,
            format_args!("No board config yet: check each line, Save, then Reboot."),
        ),
        Why::Legacy => status(
            &mut st,
            format_args!(
                "No board config yet; the network is the one wifi.sh stored. Check, then save."
            ),
        ),
        Why::Invalid => status(
            &mut st,
            format_args!("The board config in flash isn't valid: check it, then save."),
        ),
        Why::FailedBoots(n) if hw.cpu != st.cfg.cpu => status(
            &mut st,
            format_args!(
                "{} failed boots in a row: running at {} MHz. Check the settings.",
                n,
                Mhz(CPU_PRESETS[0].khz)
            ),
        ),
        Why::FailedBoots(n) => status(
            &mut st,
            format_args!(
                "{} boots in a row didn't reach Linux's init: check the settings.",
                n
            ),
        ),
        Why::Requested => status(&mut st, format_args!("Opened by a reboot to setup.")),
        Why::Key => {}
        Why::NoPsram => status(
            &mut st,
            format_args!("No PSRAM answered: Linux needs it. Check its chip select."),
        ),
    }
    redraw(hw, &mut st);
    loop {
        let k = read_key(hw, &mut st);
        let row = ROWS[st.sel];
        if let Some(e) = st.edit.as_mut() {
            match k {
                Key::Char(c) if e.len < e.buf.len() => {
                    e.buf[e.len] = c;
                    e.len += 1;
                }
                Key::Back => {
                    if e.len > 0 {
                        e.len -= 1;
                        // SAFETY: `e.len < e.buf.len()`.
                        unsafe { core::ptr::write_volatile(&mut e.buf[e.len], 0) };
                    }
                }
                Key::Enter => {
                    finish_edit(&mut st);
                    if row == Row::Ssid {
                        draw(hw, &st);
                        continue;
                    }
                }
                Key::Esc => {
                    // nothing typed for the root password stays behind
                    clear_edit(&mut st.edit);
                    clear_edit(&mut st.pw_first);
                    status(&mut st, format_args!(""));
                }
                Key::Redraw => redraw(hw, &mut st),
                _ => {}
            }
            draw_row(&st, st.sel);
            draw_status(&st);
            continue;
        }
        if let Some(pk) = st.pick.as_mut() {
            let n = choices(pk.row);
            match k {
                Key::Up => pk.at = (pk.at + n - 1) % n,
                Key::Down => pk.at = (pk.at + 1) % n,
                Key::Enter => {
                    let (r, at) = (pk.row, pk.at);
                    choose(&mut st.cfg, r, at);
                    st.pick = None;
                    if r == Row::Board {
                        let name = st.cfg.board().name;
                        status(
                            &mut st,
                            format_args!("{} set (network and name kept); not saved yet.", name),
                        );
                    } else {
                        status(&mut st, format_args!(""));
                    }
                    draw(hw, &st);
                    continue;
                }
                Key::Esc => {
                    st.pick = None;
                    status(&mut st, format_args!(""));
                    draw(hw, &st);
                    continue;
                }
                Key::Redraw => {
                    redraw(hw, &mut st);
                    continue;
                }
                _ => continue,
            }
            if let Some(pk) = &st.pick {
                draw_pick(&st, pk);
            }
            continue;
        }
        let before = st.sel;
        if row == Row::Cpu
            && st.cfg.display != 0
            && matches!(k, Key::Left | Key::Right | Key::Enter | Key::Char(b' '))
        {
            status(
                &mut st,
                format_args!("The display's mode sets the CPU speed: change the Display line."),
            );
            draw_status(&st);
            continue;
        }
        if locked(&st.cfg, row)
            && matches!(k, Key::Left | Key::Right | Key::Enter | Key::Char(b' '))
        {
            status(
                &mut st,
                format_args!(
                    "The board's wiring sets this: the generic board (Board line) frees the pins."
                ),
            );
            draw_status(&st);
            continue;
        }
        match k {
            Key::Up => st.sel = (st.sel + ROWS.len() - 1) % ROWS.len(),
            Key::Down => st.sel = (st.sel + 1) % ROWS.len(),
            Key::Left => step(&mut st, row, -1),
            Key::Right | Key::Char(b' ') => step(&mut st, row, 1),
            Key::Enter if row == Row::Home => {
                init_home(hw, &mut st);
                draw(hw, &st);
                continue;
            }
            Key::Enter if is_action(row) => {
                action(hw, &mut st, row);
                draw(hw, &st);
                continue;
            }
            Key::Enter if choices(row) > 0 => {
                st.pick = Some(Pick {
                    row,
                    at: chosen(&st.cfg, row).unwrap_or(0),
                });
                status(
                    &mut st,
                    format_args!(
                        "Up and down to choose, Enter to take it, Esc to leave it as it was."
                    ),
                );
                draw_status(&st);
                if let Some(pk) = &st.pick {
                    draw_pick(&st, pk);
                }
                continue;
            }
            Key::Enter => start_edit(&mut st, row),
            Key::Redraw => {
                redraw(hw, &mut st);
                continue;
            }
            _ => continue,
        }
        if matches!(row, Row::Display | Row::Usb) {
            draw(hw, &st);
            continue;
        }
        if scroll(&mut st) {
            draw(hw, &st);
            continue;
        }
        draw_row(&st, before);
        draw_row(&st, st.sel);
        draw_status(&st);
    }
}
