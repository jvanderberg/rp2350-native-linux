// SPDX-License-Identifier: MIT
//! Paged classic-BIOS TUI (`no_std`, zero heap allocation).
//!
//! Works identically across pre-boot USB serial (`boot/`), RP2350 Linux
//! (SSH / console / HDMI VT), and host macOS/Linux terminals.

use core::fmt::{self, Write as _};

use glass::hstx::{ADAFRUIT_HSTX, DVI_SOCK};
use glass::mode::MODES;

use crate::boards;
use crate::config::{
    self, COUNTDOWN_MAX, CS_AUTO, Config, NAME_MAX, PSRAM_HIGH_OFF, PSRAM_HIGH_POOL, QMI_FULL,
    QMI_REDUCED, SD_CLOCK_NAMES, SD_SAFE, SD_SUPER, USB_CONSOLE, USB_KEYBOARD,
};
use crate::cpu::{CPU_PRESETS, Mhz, ORDER as CPU_ORDER, qmi_clkdiv};
use crate::pins::{self, CS1_PINS};
use crate::platform::{Action, ActionResult, EnvInfo, HomeStatus, Platform, Why};

/// Why `run()` returned to its caller.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExitReason {
    /// User chose Exit (Linux) or terminal reached EOF.
    Quit,
    /// Platform executed a reboot/exit action.
    Rebooted,
}

// ---- ANSI palette (classic blue/grey/yellow BIOS) ---------------------------

const RESET: &str = "\x1b[0m";
const CLEAR_HOME: &str = "\x1b[2J\x1b[H";
const HIDE_CURSOR: &str = "\x1b[?25l";
const SHOW_CURSOR: &str = "\x1b[?25h";
const CLR_EOL: &str = "\x1b[K";

// Colors: deep classic BIOS navy (256-color #000087 / #00005f; falls back cleanly to VGA blue on Linux VT)
const BG_BODY: &str = "\x1b[0;48;5;18;38;5;252m"; // soft light-grey on deep BIOS navy (#000087)
const BG_BORDER: &str = "\x1b[0;48;5;18;96m"; // cyan border on deep navy
const BG_TITLE: &str = "\x1b[0;48;5;24;97m"; // bright white on deep slate-cyan header
const BG_TITLE_DIRTY: &str = "\x1b[0;43;30m"; // black on yellow modified badge
const BG_TAB_BAR: &str = "\x1b[0;48;5;17;38;5;250m"; // light-grey inactive tab on midnight navy (#00005f)
const BG_TAB_ACTIVE: &str = "\x1b[0;48;5;18;93m"; // bright yellow active tab matching body navy
const BG_LABEL: &str = "\x1b[0;48;5;18;38;5;252m"; // normal item label on deep navy
const BG_VALUE: &str = "\x1b[0;48;5;18;97m"; // bright white value on deep navy
const BG_DIM: &str = "\x1b[0;48;5;18;38;5;245m"; // muted grey on deep navy (locked item)
const BG_SEL: &str = "\x1b[0;48;5;31;97m"; // selected row (bright white on BIOS teal-blue)
const BG_SEL_VAL: &str = "\x1b[0;48;5;31;93m"; // selected row value (bright yellow on BIOS teal-blue)
const BG_HELP_HDR: &str = "\x1b[0;48;5;18;93m"; // bright yellow section title on deep navy
const BG_HELP: &str = "\x1b[0;48;5;18;38;5;252m"; // help body on deep navy
const BG_WARN: &str = "\x1b[0;48;5;18;93m"; // bright yellow warning on deep navy
const BG_ERR_BAR: &str = "\x1b[0;41;97m"; // bright white on red status bar
const BG_OK_BAR: &str = "\x1b[0;42;30m"; // crisp black on green status bar
const BG_INFO_BAR: &str = "\x1b[0;48;5;17;93m"; // bright yellow on midnight navy status bar
const BG_KEYS: &str = "\x1b[0;48;5;24;38;5;254m"; // light text on deep slate-cyan footer
const BG_KEYS_HI: &str = "\x1b[0;48;5;24;93m"; // bright yellow key cap on deep slate-cyan
const BG_MODAL: &str = "\x1b[0;48;5;17;38;5;254m"; // modal popup body (midnight navy #00005f)
const BG_MODAL_HDR: &str = "\x1b[0;48;5;24;97m"; // modal popup title (bright white on slate-cyan)
const BG_MODAL_SEL: &str = "\x1b[0;48;5;31;93m"; // modal selected choice (yellow on teal-blue)
const BG_INPUT: &str = "\x1b[0;40;97m"; // text input box (bright white on black)

// ---- Pages & Items ----------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Main,
    Hardware,
    Network,
    Display,
    Tools,
    Exit,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Main => "Main",
            Page::Hardware => "Hardware",
            Page::Network => "Network",
            Page::Display => "Display",
            Page::Tools => "Tools",
            Page::Exit => "Exit",
        }
    }
}

const PAGES_PREBOOT: [Page; 6] = [
    Page::Main,
    Page::Hardware,
    Page::Network,
    Page::Display,
    Page::Tools,
    Page::Exit,
];
const PAGES_LINUX: [Page; 5] = [
    Page::Main,
    Page::Hardware,
    Page::Network,
    Page::Display,
    Page::Exit,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Item {
    // Main
    Board,
    Name,
    RootPw,
    Countdown,
    HomeInfo,
    // Hardware
    Cpu,
    Psram,
    PsramHigh,
    Qmi,
    SdPins,
    SdClock,
    // Network
    WifiEnable,
    Ssid,
    Pass,
    WifiPins,
    // Display & I/O
    DisplayMode,
    HdmiPins,
    I2sPins,
    UsbPort,
    // Tools (preboot only)
    FindPsram,
    TestSd,
    TestRadio,
    TestI2s,
    InitHome,
    // Exit
    Save,
    SaveReboot,
    Revert,
    Defaults,
    Reboot,
    RebootSetup,
    QuitLinux,
}

const MAIN_ITEMS: [Item; 5] = [
    Item::Board,
    Item::Name,
    Item::RootPw,
    Item::Countdown,
    Item::HomeInfo,
];
const HW_ITEMS: [Item; 6] = [
    Item::Cpu,
    Item::Psram,
    Item::PsramHigh,
    Item::Qmi,
    Item::SdPins,
    Item::SdClock,
];
const NET_ITEMS: [Item; 4] = [Item::WifiEnable, Item::Ssid, Item::Pass, Item::WifiPins];
const DISP_ITEMS: [Item; 4] = [
    Item::DisplayMode,
    Item::HdmiPins,
    Item::I2sPins,
    Item::UsbPort,
];
const TOOLS_ITEMS: [Item; 5] = [
    Item::FindPsram,
    Item::TestSd,
    Item::TestRadio,
    Item::TestI2s,
    Item::InitHome,
];
const EXIT_PREBOOT: [Item; 6] = [
    Item::Save,
    Item::SaveReboot,
    Item::Revert,
    Item::Defaults,
    Item::Reboot,
    Item::RebootSetup,
];
const EXIT_LINUX: [Item; 7] = [
    Item::Save,
    Item::SaveReboot,
    Item::Revert,
    Item::Defaults,
    Item::Reboot,
    Item::RebootSetup,
    Item::QuitLinux,
];

fn page_items(page: Page, preboot: bool) -> &'static [Item] {
    match page {
        Page::Main => &MAIN_ITEMS,
        Page::Hardware => &HW_ITEMS,
        Page::Network => &NET_ITEMS,
        Page::Display => &DISP_ITEMS,
        Page::Tools => &TOOLS_ITEMS,
        Page::Exit => {
            if preboot {
                &EXIT_PREBOOT
            } else {
                &EXIT_LINUX
            }
        }
    }
}

impl Item {
    fn label(self) -> &'static str {
        match self {
            Item::Board => "Board preset",
            Item::Name => "System name",
            Item::RootPw => "Root password",
            Item::Countdown => "Boot countdown",
            Item::HomeInfo => "/home flash",
            Item::Cpu => "CPU speed",
            Item::Psram => "PSRAM CS pin",
            Item::PsramHigh => "PSRAM > 8 MiB",
            Item::Qmi => "Flash/PSRAM clk",
            Item::SdPins => "SD card pins",
            Item::SdClock => "SD card clock",
            Item::WifiEnable => "Wi-Fi radio",
            Item::Ssid => "Wi-Fi SSID",
            Item::Pass => "Wi-Fi password",
            Item::WifiPins => "Wi-Fi pins",
            Item::DisplayMode => "HDMI display",
            Item::HdmiPins => "HDMI pins",
            Item::I2sPins => "I2S audio pins",
            Item::UsbPort => "USB port mode",
            Item::FindPsram => "> Find & test PSRAM",
            Item::TestSd => "> Test SD card",
            Item::TestRadio => "> Test Wi-Fi radio",
            Item::TestI2s => "> Test I2S audio (1 kHz)",
            Item::InitHome => "> Initialize /home (erase)",
            Item::Save => "> Save changes",
            Item::SaveReboot => "> Save & Reboot",
            Item::Revert => "> Revert unsaved changes",
            Item::Defaults => "> Load board defaults",
            Item::Reboot => "> Reboot",
            Item::RebootSetup => "> Reboot to pre-boot config",
            Item::QuitLinux => "> Exit to shell",
        }
    }

    fn help(self) -> &'static str {
        match self {
            Item::Board => {
                "Select your board preset to set fixed wiring automatically. Generic lets you edit every pin."
            }
            Item::Name => {
                "Linux hostname (1-32 letters, digits, or hyphens). Leave blank for default 'rp2350'."
            }
            Item::RootPw => {
                "Root login password stored as a SHA-256-crypt hash. Leave blank for passwordless login."
            }
            Item::Countdown => {
                "Seconds to wait at boot before starting Linux (0-60). At 0, use 'reboot config' to enter setup."
            }
            Item::HomeInfo => {
                "Shows whether the 1 MiB /home flash region holds a JFFS2 filesystem. Format it in pre-boot Tools."
            }
            Item::Cpu => {
                "System clock and core voltage. Locked to 336 MHz while HDMI display is enabled."
            }
            Item::Psram => {
                "QMI CS1 chip-select pin (GP0, GP8, GP19, GP47) or Auto to probe at boot."
            }
            Item::PsramHigh => {
                "On 16 MiB PSRAM boards, hand the upper 8 MiB to Linux's ATRANS high process pool."
            }
            Item::Qmi => {
                "Full (up to 116 MHz) or Reduced (up to 88 MHz) if QMI lines interfere with 2.4 GHz Wi-Fi."
            }
            Item::SdPins => {
                "Four pins: MISO CS SCK MOSI. Matching an SPI block uses hardware SPI; any other pins use PIO0."
            }
            Item::SdClock => {
                "SD bus speed: Safe (12.5M), Slow (25M), Normal (50M), or Fast/Super overclock."
            }
            Item::WifiEnable => {
                "Enable Wi-Fi (CYW43) or disable it. When Wi-Fi is off/unset/absent in Console mode, USB Ethernet backs eth0."
            }
            Item::Ssid => "Wi-Fi network name (SSID), up to 32 ASCII characters.",
            Item::Pass => "WPA2 passphrase (8-63 characters), or empty for an open network.",
            Item::WifiPins => {
                "CYW43 radio pins: WL_ON DIO CS CLK. Locked when using a known board preset."
            }
            Item::DisplayMode => {
                "HDMI output mode (uses 172 KiB SRAM). Off reclaims that SRAM for BusyBox code and kernel stacks."
            }
            Item::HdmiPins => {
                "HSTX + pins for CK D0 D1 D2, a board's own at first (DVI Sock: 14 12 18 16; Adafruit: 14 18 16 12)."
            }
            Item::I2sPins => {
                "I2S amp (MAX98357A) pins: LRC BCLK DIN (all in GP0-31 or GP16-47), blank = off. Board audio: on/off."
            }
            Item::UsbPort => {
                "Console (USB serial + USB Ethernet when Wi-Fi off) or Keyboards/Mouse (requires HDMI display)."
            }
            Item::FindPsram => {
                "Probe GP0, GP8, GP19, GP47 to detect PSRAM chip select and verify memory."
            }
            Item::TestSd => {
                "Initialize the SD card and run a 16 MiB read + 64 KiB in-place rewrite soak test."
            }
            Item::TestRadio => "Wake the CYW43 Wi-Fi radio and check chip communication.",
            Item::TestI2s => "Play a short 1000 Hz test tone on the configured I2S audio pins.",
            Item::InitHome => {
                "Erase the 1 MiB /home flash region and write an empty JFFS2 filesystem."
            }
            Item::Save => "Validate and save the current configuration.",
            Item::SaveReboot => "Validate, save configuration, and reboot into the new settings.",
            Item::Revert => "Discard all unsaved edits and reload the last saved configuration.",
            Item::Defaults => {
                "Reset hardware settings to the selected board's defaults (keeps name, Wi-Fi, root pw)."
            }
            Item::Reboot => "Reboot the board immediately (prompts if there are unsaved changes).",
            Item::RebootSetup => "Reboot straight into the pre-boot config setup screen.",
            Item::QuitLinux => "Exit this tool back to the Linux shell.",
        }
    }

    fn is_action(self) -> bool {
        matches!(
            self,
            Item::FindPsram
                | Item::TestSd
                | Item::TestRadio
                | Item::TestI2s
                | Item::InitHome
                | Item::Save
                | Item::SaveReboot
                | Item::Revert
                | Item::Defaults
                | Item::Reboot
                | Item::RebootSetup
                | Item::QuitLinux
        )
    }
}

// ---- Fixed-size formatting buffer -------------------------------------------

struct Buf<const N: usize> {
    data: [u8; N],
    len: usize,
}

impl<const N: usize> Buf<N> {
    const fn new() -> Self {
        Self {
            data: [0; N],
            len: 0,
        }
    }
    fn clear(&mut self) {
        self.len = 0;
    }
    fn as_bytes(&self) -> &[u8] {
        &self.data[..self.len]
    }
    fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes()).unwrap_or("")
    }
    fn set_str(&mut self, s: &str) {
        self.len = 0;
        let _ = self.write_str(s);
    }
}

impl<const N: usize> fmt::Write for Buf<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let avail = N - self.len;
        let mut take = s.len().min(avail);
        // Never split a UTF-8 codepoint
        while take > 0 && !s.is_char_boundary(take) {
            take -= 1;
        }
        self.data[self.len..self.len + take].copy_from_slice(&s.as_bytes()[..take]);
        self.len += take;
        Ok(())
    }
}

// ---- Secret scrubbing -------------------------------------------------------

#[inline(never)]
fn volatile_zero(buf: &mut [u8]) {
    for b in buf {
        // SAFETY: `b` is a valid, aligned mutable reference inside `buf`.
        unsafe { core::ptr::write_volatile(b, 0) };
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

fn scrub_config(c: &mut Config) {
    volatile_zero(&mut c.pass);
    volatile_zero(&mut c.root);
}

fn reset_board_keep_own(cfg: &mut Config, board: u8) {
    let old_name = cfg.name;
    let old_name_len = cfg.name_len;
    let old_ssid = cfg.ssid;
    let old_ssid_len = cfg.ssid_len;
    let mut old_pass = cfg.pass;
    let old_pass_len = cfg.pass_len;
    let mut old_root = cfg.root;
    let old_wifi_off = cfg.wifi_off;
    *cfg = Config::for_board(board);
    cfg.name = old_name;
    cfg.name_len = old_name_len;
    cfg.ssid = old_ssid;
    cfg.ssid_len = old_ssid_len;
    cfg.pass = old_pass;
    cfg.pass_len = old_pass_len;
    cfg.root = old_root;
    cfg.wifi_off = old_wifi_off;
    volatile_zero(&mut old_pass);
    volatile_zero(&mut old_root);
}

// ---- Key decoding -----------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Key {
    Up,
    Down,
    Left,
    Right,
    Tab,
    BackTab,
    Enter,
    Esc,
    Backspace,
    F10,
    Redraw,
    CtrlS,
    Char(u8),
}

fn read_key(p: &mut dyn Platform) -> Option<Key> {
    let b = p.read_byte()?;
    match b {
        0x1b => {
            let Some(b1) = p.wait_byte(35) else {
                return Some(Key::Esc);
            };
            match b1 {
                b'[' => {
                    let Some(first) = p.wait_byte(35) else {
                        return Some(Key::Esc);
                    };
                    if (0x40..=0x7e).contains(&first) {
                        return Some(match first {
                            b'A' => Key::Up,
                            b'B' => Key::Down,
                            b'C' => Key::Right,
                            b'D' => Key::Left,
                            b'Z' => Key::BackTab,
                            _ => Key::Char(0),
                        });
                    }
                    // Parameter / intermediate CSI sequence: collect up to 8 param bytes
                    // until final byte in 0x40..=0x7e (ignores Delete, Home, End, PgUp/Dn, etc.).
                    let mut params = [0u8; 8];
                    let mut plen = 0usize;
                    if plen < params.len() {
                        params[plen] = first;
                        plen += 1;
                    }
                    let mut final_b = 0u8;
                    for _ in 0..32 {
                        let Some(c) = p.wait_byte(20) else {
                            break;
                        };
                        if (0x40..=0x7e).contains(&c) {
                            final_b = c;
                            break;
                        }
                        if plen < params.len() {
                            params[plen] = c;
                            plen += 1;
                        }
                    }
                    if final_b == b'~' && &params[..plen] == b"21" {
                        Some(Key::F10)
                    } else {
                        Some(Key::Char(0))
                    }
                }
                b'O' => {
                    let Some(b2) = p.wait_byte(35) else {
                        return Some(Key::Char(0));
                    };
                    Some(match b2 {
                        b'A' => Key::Up,
                        b'B' => Key::Down,
                        b'C' => Key::Right,
                        b'D' => Key::Left,
                        _ => Key::Char(0),
                    })
                }
                _ => Some(Key::Char(0)),
            }
        }
        b'\r' | b'\n' => Some(Key::Enter),
        b'\t' => Some(Key::Tab),
        0x08 | 0x7f => Some(Key::Backspace),
        0x0c => Some(Key::Redraw),
        0x13 => Some(Key::CtrlS),
        0x20..=0x7e => Some(Key::Char(b)),
        _ => Some(Key::Char(0)),
    }
}

// ---- UI State ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusKind {
    Info,
    Ok,
    Err,
}

struct State {
    cfg: Config,
    saved: Option<Config>,
    defaults_base: Config,
    env: EnvInfo,
    page_idx: usize,
    row_idx: [usize; 6],
    cols: usize,
    rows: usize,
    status: Buf<160>,
    status_kind: StatusKind,
}

impl State {
    fn pages(&self) -> &'static [Page] {
        if self.env.preboot {
            &PAGES_PREBOOT
        } else {
            &PAGES_LINUX
        }
    }

    fn page(&self) -> Page {
        self.pages()[self.page_idx]
    }

    fn items(&self) -> &'static [Item] {
        page_items(self.page(), self.env.preboot)
    }

    fn cur_row(&self) -> usize {
        self.row_idx[self.page_idx].min(self.items().len().saturating_sub(1))
    }

    fn cur_item(&self) -> Item {
        self.items()[self.cur_row()]
    }

    fn dirty(&self) -> bool {
        self.saved != Some(self.cfg)
    }

    fn set_status(&mut self, kind: StatusKind, msg: &str) {
        self.status_kind = kind;
        self.status.set_str(msg);
    }

    fn is_locked(&self, item: Item) -> bool {
        match item {
            Item::HomeInfo => true,
            Item::Cpu => self.cfg.display != 0,
            Item::Psram => self.cfg.board_fixed(),
            Item::WifiPins => self.cfg.board_fixed() || !self.cfg.radio(),
            Item::WifiEnable | Item::Ssid | Item::Pass | Item::TestRadio => !self.cfg.radio(),
            Item::SdPins => self.cfg.board_fixed() && self.cfg.board().sd.is_some(),
            Item::UsbPort => self.cfg.display == 0 && self.cfg.usb == USB_CONSOLE,
            _ => false,
        }
    }

    fn format_value(&self, item: Item, out: &mut Buf<64>) {
        out.clear();
        let c = &self.cfg;
        match item {
            Item::Board => {
                let _ = write!(out, "{}", c.board().name);
            }
            Item::Name => {
                let name = core::str::from_utf8(c.name()).unwrap_or("rp2350");
                if c.name_len == 0 {
                    let _ = write!(out, "{} (default)", name);
                } else {
                    let _ = write!(out, "{}", name);
                }
            }
            Item::RootPw => {
                let _ = out.write_str(if c.root_set() {
                    "Set (SHA-256 hash)"
                } else {
                    "None (no login password)"
                });
            }
            Item::Countdown => {
                if c.countdown == 0 {
                    let _ = out.write_str("0 s (no wait)");
                } else {
                    let _ = write!(out, "{} s", c.countdown);
                }
            }
            Item::HomeInfo => {
                let _ = out.write_str(match self.env.home_status {
                    HomeStatus::Jffs2 => "JFFS2 (mounted)",
                    HomeStatus::Empty => "Empty (RAM /home)",
                    HomeStatus::Other => "Unformatted",
                    HomeStatus::Unknown => "Available in pre-boot",
                });
            }
            Item::Cpu => {
                let p = CPU_PRESETS
                    .get(usize::from(c.cpu))
                    .unwrap_or(&CPU_PRESETS[0]);
                let _ = write!(
                    out,
                    "{} MHz ({}.{:02}V)",
                    Mhz(p.khz),
                    p.mv / 1000,
                    (p.mv % 1000) / 10
                );
                if c.display != 0 {
                    let _ = out.write_str(" [HDMI]");
                }
            }
            Item::Psram => {
                if c.psram_cs == CS_AUTO {
                    let _ = out.write_str("Auto (probe)");
                } else {
                    let _ = write!(out, "GP{}", c.psram_cs);
                }
            }
            Item::PsramHigh => {
                let _ = out.write_str(if c.psram_high == PSRAM_HIGH_POOL {
                    "ATRANS high pool"
                } else {
                    "Unused (8 MiB only)"
                });
            }
            Item::Qmi => {
                let sys_hz = CPU_PRESETS
                    .get(usize::from(c.cpu))
                    .unwrap_or(&CPU_PRESETS[0])
                    .khz
                    * 1000;
                let div = qmi_clkdiv(sys_hz, c.qmi_max_hz());
                let khz = sys_hz / div / 1000;
                let tag = if c.qmi == QMI_REDUCED {
                    "Reduced"
                } else {
                    "Full"
                };
                let _ = write!(out, "{} ({} MHz)", tag, Mhz(khz));
            }
            Item::SdPins => {
                let [miso, cs, sck, mosi] = c.sd;
                let bus = match config::sd_spi(c.sd) {
                    Some(0) => "SPI0",
                    Some(_) => "SPI1",
                    None => "PIO0",
                };
                let _ = write!(out, "{},{},{},{} ({})", miso, cs, sck, mosi, bus);
            }
            Item::SdClock => {
                let sys_hz = CPU_PRESETS
                    .get(usize::from(c.cpu))
                    .unwrap_or(&CPU_PRESETS[0])
                    .khz
                    * 1000;
                let idx = c.sd_clock.saturating_sub(SD_SAFE).clamp(0, 4) as usize;
                let mhz = c.sd_hz(sys_hz) / 1000;
                let _ = write!(out, "{} ({} MHz)", SD_CLOCK_NAMES[idx], Mhz(mhz));
            }
            Item::WifiEnable => {
                if !c.radio() {
                    let _ = out.write_str("None (USB Ethernet)");
                } else if c.wifi_off != 0 {
                    let _ = out.write_str("Disabled (USB Ethernet)");
                } else if c.ssid_len == 0 {
                    let _ = out.write_str("Enabled (no SSID -> USB Eth)");
                } else {
                    let _ = out.write_str("Enabled");
                }
            }
            Item::Ssid => {
                if c.ssid_len == 0 {
                    let _ = out.write_str("(none)");
                } else {
                    let _ = out.write_str(core::str::from_utf8(c.ssid()).unwrap_or("(invalid)"));
                }
            }
            Item::Pass => {
                if c.pass_len == 0 {
                    let _ = out.write_str("(open / none)");
                } else {
                    let stars = usize::from(c.pass_len).min(16);
                    for _ in 0..stars {
                        let _ = out.write_char('*');
                    }
                    let _ = write!(out, " ({} chars)", c.pass_len);
                }
            }
            Item::WifiPins => {
                if c.radio() {
                    let [on, dio, cs, clk] = c.wifi;
                    let _ = write!(out, "{}, {}, {}, {}", on, dio, cs, clk);
                } else {
                    let _ = out.write_str("None");
                }
            }
            Item::DisplayMode => {
                if let Some(m) = c.mode() {
                    let _ = write!(out, "{} ({})", c.display, m.name);
                } else {
                    let _ = out.write_str("Off (reclaims 172K SRAM)");
                }
            }
            Item::HdmiPins => {
                let hp = c.hdmi_pins();
                if c.board_fixed() && c.board().hdmi == Some(hp) {
                    let _ = write!(out, "Board ({} {} {} {})", hp[0], hp[1], hp[2], hp[3]);
                } else if hp == DVI_SOCK {
                    let _ = out.write_str("DVI Sock (14 12 18 16)");
                } else if hp == ADAFRUIT_HSTX {
                    let _ = out.write_str("Adafruit (14 18 16 12)");
                } else {
                    let _ = write!(out, "{} {} {} {}", hp[0], hp[1], hp[2], hp[3]);
                }
            }
            Item::I2sPins => {
                if let Some([lrc, bclk, din]) = c.i2s_pins() {
                    let _ = write!(out, "GP{}, GP{}, GP{}", lrc, bclk, din);
                    if c.codec().is_some() {
                        let _ = out.write_str(" (TLV320)");
                    }
                } else {
                    let _ = out.write_str("Off");
                }
            }
            Item::UsbPort => {
                let _ = out.write_str(if c.usb == USB_KEYBOARD {
                    "Keyboards & Mice (Host)"
                } else if c.usb_net() {
                    "Console + USB Ethernet"
                } else {
                    "USB Serial Console"
                });
            }
            _ => {}
        }
    }
}

// ---- Drawing primitives -----------------------------------------------------

fn goto(p: &mut dyn Platform, row: usize, col: usize) {
    let mut b = Buf::<24>::new();
    let _ = write!(b, "\x1b[{};{}H", row, col);
    p.write(b.as_bytes());
}

fn write_rep(p: &mut dyn Platform, s: &str, count: usize) {
    for _ in 0..count {
        p.write(s.as_bytes());
    }
}

/// Write at most `width` visible ASCII/UTF-8 chars, right-padded with spaces.
fn write_fit(p: &mut dyn Platform, s: &str, width: usize) {
    let mut shown = 0;
    for ch in s.chars() {
        if shown >= width {
            break;
        }
        let mut tmp = [0u8; 4];
        p.write(ch.encode_utf8(&mut tmp).as_bytes());
        shown += 1;
    }
    if shown < width {
        write_rep(p, " ", width - shown);
    }
}

/// Word-wrap `text` into lines of at most `width` columns inside a rectangle.
fn draw_wrapped(
    p: &mut dyn Platform,
    start_row: usize,
    col: usize,
    width: usize,
    max_rows: usize,
    style: &str,
    text: &str,
) -> usize {
    if width == 0 || max_rows == 0 {
        return 0;
    }
    let mut r = 0;
    let bytes = text.as_bytes();
    let mut pos = 0;
    while pos < bytes.len() && r < max_rows {
        while pos < bytes.len() && bytes[pos] == b' ' {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let rem = bytes.len() - pos;
        let mut end = if rem <= width {
            bytes.len()
        } else {
            let mut split = pos + width;
            while split > pos && bytes[split] != b' ' {
                split -= 1;
            }
            if split == pos { pos + width } else { split }
        };
        while end > pos && !text.is_char_boundary(end) {
            end -= 1;
        }
        goto(p, start_row + r, col);
        p.write(style.as_bytes());
        write_fit(p, &text[pos..end], width);
        pos = end;
        r += 1;
    }
    r
}

// ---- Main Screen Rendering --------------------------------------------------

#[inline(never)]
fn draw_screen(p: &mut dyn Platform, st: &State) {
    let w = st.cols.max(60);
    let h = st.rows.max(20);
    let split = w >= 74;
    let help_w = if split {
        (w * 35 / 100).clamp(24, 34)
    } else {
        0
    };
    let left_w = if split { w - help_w - 3 } else { w - 2 };

    p.write(HIDE_CURSOR.as_bytes());
    p.write(BG_BODY.as_bytes());
    p.write(CLEAR_HOME.as_bytes());

    // Row 1: Title bar
    goto(p, 1, 1);
    p.write(BG_TITLE.as_bytes());
    let mut left_title = Buf::<64>::new();
    let _ = write!(left_title, " RP2350 Native Linux Config");
    let mut right_title = Buf::<48>::new();
    let _ = write!(right_title, "[{} | {}] ", st.env.chip_name, st.env.mode_tag);
    let dirty_badge = if st.dirty() { " *MODIFIED " } else { "" };
    let right_len = right_title.len + dirty_badge.len();
    let left_pad = w.saturating_sub(right_len);
    write_fit(p, left_title.as_str(), left_pad);
    if st.dirty() {
        p.write(BG_TITLE_DIRTY.as_bytes());
        p.write(dirty_badge.as_bytes());
        p.write(BG_TITLE.as_bytes());
    }
    p.write(right_title.as_bytes());

    // Row 2: Tab bar
    goto(p, 2, 1);
    p.write(BG_TAB_BAR.as_bytes());
    p.write(b" ");
    let mut used_cols = 1usize;
    for (idx, &pg) in st.pages().iter().enumerate() {
        let active = idx == st.page_idx;
        let mut tab = Buf::<24>::new();
        let _ = write!(tab, " {} ", pg.title());
        if active {
            p.write(BG_TAB_ACTIVE.as_bytes());
        } else {
            p.write(BG_TAB_BAR.as_bytes());
        }
        p.write(tab.as_bytes());
        p.write(BG_TAB_BAR.as_bytes());
        p.write(b" ");
        used_cols += tab.len + 1;
    }
    if used_cols < w {
        write_rep(p, " ", w - used_cols);
    }

    // Row 3: Top box border
    goto(p, 3, 1);
    p.write(BG_BORDER.as_bytes());
    p.write("┌".as_bytes());
    write_rep(p, "─", left_w);
    if split {
        p.write("┬".as_bytes());
        write_rep(p, "─", help_w);
    }
    p.write("┐".as_bytes());

    // Body rows: 4 ..= h - 3
    let body_top = 4usize;
    let body_bot = h - 3;
    let body_h = body_bot.saturating_sub(body_top) + 1;

    // Clear body frame walls
    for r in body_top..=body_bot {
        goto(p, r, 1);
        p.write(BG_BORDER.as_bytes());
        p.write("│".as_bytes());
        p.write(BG_BODY.as_bytes());
        write_rep(p, " ", left_w);
        if split {
            p.write(BG_BORDER.as_bytes());
            p.write("│".as_bytes());
            p.write(BG_BODY.as_bytes());
            write_rep(p, " ", help_w);
        }
        p.write(BG_BORDER.as_bytes());
        p.write("│".as_bytes());
    }

    // Left pane: Page subtitle + items
    let items = st.items();
    let sel = st.cur_row();

    // Subtitle on body_top
    goto(p, body_top, 3);
    p.write(BG_HELP_HDR.as_bytes());
    let mut hdr = Buf::<48>::new();
    let _ = write!(hdr, "{} Settings", st.page().title());
    if st.page() == Page::Tools {
        hdr.set_str("Hardware Diagnostics (Pre-Boot)");
    } else if st.page() == Page::Exit {
        hdr.set_str("Save, Reset & Exit");
    }
    write_fit(p, hdr.as_str(), left_w.saturating_sub(2));

    let list_top = body_top + 2;
    let label_w = 18usize.min(left_w / 2);
    let val_w = left_w.saturating_sub(label_w + 4);
    let mut val_buf = Buf::<64>::new();

    for (i, &item) in items.iter().enumerate() {
        let r = list_top + i;
        if r > body_bot {
            break;
        }
        let is_sel = i == sel;
        let locked = st.is_locked(item);
        goto(p, r, 2);
        if item.is_action() {
            if is_sel {
                p.write(BG_SEL.as_bytes());
            } else {
                p.write(BG_VALUE.as_bytes());
            }
            p.write(b" ");
            write_fit(p, item.label(), left_w.saturating_sub(2));
            p.write(b" ");
        } else {
            st.format_value(item, &mut val_buf);
            if is_sel {
                p.write(BG_SEL.as_bytes());
                p.write(b" ");
                write_fit(p, item.label(), label_w);
                p.write(b" ");
                p.write(BG_SEL_VAL.as_bytes());
                write_fit(p, val_buf.as_str(), val_w + 1);
                p.write(b" ");
            } else {
                p.write(if locked { BG_DIM } else { BG_LABEL }.as_bytes());
                p.write(b" ");
                write_fit(p, item.label(), label_w);
                p.write(b" ");
                p.write(if locked { BG_DIM } else { BG_VALUE }.as_bytes());
                write_fit(p, val_buf.as_str(), val_w + 1);
                p.write(b" ");
            }
        }
    }

    // Extra note below items on Exit page if dirty
    if st.page() == Page::Exit && list_top + items.len() < body_bot {
        let r = list_top + items.len() + 1;
        goto(p, r, 3);
        if st.dirty() {
            p.write(BG_WARN.as_bytes());
            write_fit(p, "You have unsaved changes.", left_w.saturating_sub(2));
        } else {
            p.write(BG_DIM.as_bytes());
            write_fit(
                p,
                "Configuration matches saved state.",
                left_w.saturating_sub(2),
            );
        }
    }

    // Right pane: Contextual Help + Live Summary
    if split && body_h >= 8 {
        let hcol = left_w + 4;
        let hw = help_w.saturating_sub(2);
        let cur = st.cur_item();

        goto(p, body_top, hcol);
        p.write(BG_HELP_HDR.as_bytes());
        write_fit(p, "Item Help", hw);

        let help_rows = body_h.saturating_sub(8).max(3);
        let used = draw_wrapped(p, body_top + 1, hcol, hw, help_rows, BG_HELP, cur.help());

        // Lock hint if locked
        if st.is_locked(cur) && used + 1 < help_rows {
            let reason = match cur {
                Item::Cpu => "Locked by HDMI mode (336 MHz).",
                Item::UsbPort => "Enable HDMI for keyboard mode.",
                Item::HomeInfo => "Read-only status.",
                _ => "Locked by board preset.",
            };
            let _ = draw_wrapped(p, body_top + 1 + used + 1, hcol, hw, 2, BG_WARN, reason);
        }

        // Divider + Live System Summary in bottom half of right pane
        let sum_top = body_bot.saturating_sub(5);
        if sum_top > body_top + 2 {
            goto(p, sum_top, left_w + 2);
            p.write(BG_BORDER.as_bytes());
            p.write("├".as_bytes());
            write_rep(p, "─", help_w);
            p.write("┤".as_bytes());

            goto(p, sum_top + 1, hcol);
            p.write(BG_HELP_HDR.as_bytes());
            write_fit(p, "Summary", hw);

            let mut line = Buf::<64>::new();
            let cpu = CPU_PRESETS
                .get(usize::from(st.cfg.cpu))
                .unwrap_or(&CPU_PRESETS[0]);
            let qmi_khz = (cpu.khz * 1000) / qmi_clkdiv(cpu.khz * 1000, st.cfg.qmi_max_hz()) / 1000;
            let _ = write!(line, "CPU {}M  QMI {}M", Mhz(cpu.khz), Mhz(qmi_khz));
            goto(p, sum_top + 2, hcol);
            p.write(BG_HELP.as_bytes());
            write_fit(p, line.as_str(), hw);

            line.clear();
            let net = if st.cfg.wifi_active() {
                "Wi-Fi"
            } else if st.cfg.usb_net() {
                "USB Eth"
            } else {
                "None"
            };
            let disp = if st.cfg.display != 0 { "HDMI" } else { "Off" };
            let _ = write!(line, "Net: {}  Disp: {}", net, disp);
            goto(p, sum_top + 3, hcol);
            p.write(BG_HELP.as_bytes());
            write_fit(p, line.as_str(), hw);

            // Live validation check
            goto(p, sum_top + 4, hcol);
            line.clear();
            match st.cfg.check(st.env.gpio_count) {
                Ok(()) => {
                    p.write(BG_HELP.as_bytes());
                    let _ = write!(line, "Check: OK ({} pins)", st.cfg.used_pins().len());
                    write_fit(p, line.as_str(), hw);
                }
                Err(e) => {
                    p.write(BG_ERR_BAR.as_bytes());
                    if let Some((pin, a, b)) = st.cfg.first_pin_conflict() {
                        let _ = write!(line, "GP{}: {} vs {}", pin, a, b);
                        write_fit(p, line.as_str(), hw);
                    } else {
                        write_fit(p, e, hw);
                    }
                }
            }
        }
    }

    // Row h-2: Bottom box border
    goto(p, h - 2, 1);
    p.write(BG_BORDER.as_bytes());
    p.write("└".as_bytes());
    write_rep(p, "─", left_w);
    if split {
        p.write("┴".as_bytes());
        write_rep(p, "─", help_w);
    }
    p.write("┘".as_bytes());

    // Row h-1: Status bar
    goto(p, h - 1, 1);
    let st_style = match st.status_kind {
        StatusKind::Info => BG_INFO_BAR,
        StatusKind::Ok => BG_OK_BAR,
        StatusKind::Err => BG_ERR_BAR,
    };
    p.write(st_style.as_bytes());
    p.write(b" ");
    write_fit(p, st.status.as_str(), w.saturating_sub(1));

    // Row h: Footer key legend
    goto(p, h, 1);
    p.write(BG_KEYS.as_bytes());
    let hints: [(&str, &str); 6] = [
        (" ←/→ Tab", ":Page "),
        ("↑/↓", ":Select "),
        ("Enter", ":Edit "),
        ("+/-", ":Cycle "),
        ("F10", ":Save "),
        ("Esc", ":Exit"),
    ];
    let mut used = 0usize;
    for (k, d) in hints {
        let need = k.chars().count() + d.chars().count();
        if used + need > w {
            break;
        }
        p.write(BG_KEYS_HI.as_bytes());
        p.write(k.as_bytes());
        p.write(BG_KEYS.as_bytes());
        p.write(d.as_bytes());
        used += need;
    }
    if used < w {
        write_rep(p, " ", w - used);
    }
    p.write(RESET.as_bytes());
    p.flush();
}

// ---- Modal Helpers ----------------------------------------------------------

fn draw_modal_box(p: &mut dyn Platform, top: usize, left: usize, w: usize, h: usize, title: &str) {
    let inner = w.saturating_sub(2);
    goto(p, top, left);
    p.write(BG_MODAL_HDR.as_bytes());
    p.write("┌ ".as_bytes());
    write_fit(p, title, inner.saturating_sub(2));
    p.write(" ┐".as_bytes());
    for r in 1..h.saturating_sub(1) {
        goto(p, top + r, left);
        p.write(BG_MODAL.as_bytes());
        p.write("│".as_bytes());
        write_rep(p, " ", inner);
        p.write("│".as_bytes());
    }
    goto(p, top + h - 1, left);
    p.write(BG_MODAL.as_bytes());
    p.write("└".as_bytes());
    write_rep(p, "─", inner);
    p.write("┘".as_bytes());
}

fn modal_confirm(p: &mut dyn Platform, st: &State, title: &str, prompt: &str) -> bool {
    let w = (prompt.len() + 8).clamp(38, st.cols.saturating_sub(4));
    let h = 7usize;
    let top = (st.rows.saturating_sub(h)) / 2 + 1;
    let left = (st.cols.saturating_sub(w)) / 2 + 1;
    let mut yes = true;

    loop {
        draw_modal_box(p, top, left, w, h, title);
        let _ = draw_wrapped(p, top + 2, left + 2, w - 4, 2, BG_MODAL, prompt);
        goto(p, top + h - 2, left + (w.saturating_sub(18)) / 2);
        p.write(if yes { BG_MODAL_SEL } else { BG_MODAL }.as_bytes());
        p.write(b" [ Yes ] ");
        p.write(BG_MODAL.as_bytes());
        p.write(b"  ");
        p.write(if !yes { BG_MODAL_SEL } else { BG_MODAL }.as_bytes());
        p.write(b" [ No ] ");
        p.write(RESET.as_bytes());
        p.flush();

        match read_key(p) {
            Some(Key::Left | Key::Right | Key::Tab | Key::BackTab) => yes = !yes,
            Some(Key::Char(b'y' | b'Y')) => return true,
            Some(Key::Char(b'n' | b'N') | Key::Esc) | None => return false,
            Some(Key::Enter) => return yes,
            _ => {}
        }
    }
}

fn modal_list(
    p: &mut dyn Platform,
    st: &State,
    title: &str,
    options: &[&str],
    initial: usize,
) -> Option<usize> {
    if options.is_empty() {
        return None;
    }
    let max_opt = options.iter().map(|s| s.len()).max().unwrap_or(16);
    let max_w = st.cols.saturating_sub(4).max(20);
    let min_w = (title.len() + 6).max(40).min(max_w);
    let w = (max_opt + 8).clamp(min_w, max_w);
    let vis = options.len().min(st.rows.saturating_sub(8)).max(1);
    let h = vis + 5;
    let top = (st.rows.saturating_sub(h)) / 2 + 1;
    let left = (st.cols.saturating_sub(w)) / 2 + 1;
    let mut sel = initial.min(options.len() - 1);
    let mut scroll = 0usize;

    loop {
        if sel < scroll {
            scroll = sel;
        } else if sel >= scroll + vis {
            scroll = sel + 1 - vis;
        }
        draw_modal_box(p, top, left, w, h, title);
        for i in 0..vis {
            let idx = scroll + i;
            if idx >= options.len() {
                break;
            }
            goto(p, top + 2 + i, left + 2);
            p.write(if idx == sel { BG_MODAL_SEL } else { BG_MODAL }.as_bytes());
            p.write(if idx == initial { b"* " } else { b"  " });
            write_fit(p, options[idx], w.saturating_sub(6));
        }
        goto(p, top + h - 2, left + 2);
        p.write(BG_MODAL.as_bytes());
        write_fit(
            p,
            "Up/Down:Choose  Enter:OK  Esc:Cancel",
            w.saturating_sub(4),
        );
        p.write(RESET.as_bytes());
        p.flush();

        match read_key(p) {
            Some(Key::Up) => sel = if sel == 0 { options.len() - 1 } else { sel - 1 },
            Some(Key::Down) => sel = (sel + 1) % options.len(),
            Some(Key::Enter) => return Some(sel),
            Some(Key::Esc) | None => return None,
            _ => {}
        }
    }
}

fn modal_text<const N: usize>(
    p: &mut dyn Platform,
    st: &State,
    title: &str,
    hint: &str,
    initial: &[u8],
    max_len: usize,
    secret: bool,
) -> Option<Buf<N>> {
    let mut buf = Buf::<N>::new();
    let cap = max_len.min(N);
    let copy_n = initial.len().min(cap);
    buf.data[..copy_n].copy_from_slice(&initial[..copy_n]);
    buf.len = copy_n;

    let max_w = st.cols.saturating_sub(4).max(20);
    let min_w = 44usize.min(max_w);
    let w = (hint.len() + 6).clamp(min_w, max_w);
    let h = 8usize;
    let top = (st.rows.saturating_sub(h)) / 2 + 1;
    let left = (st.cols.saturating_sub(w)) / 2 + 1;
    let field_w = w.saturating_sub(6);

    loop {
        draw_modal_box(p, top, left, w, h, title);
        let _ = draw_wrapped(p, top + 2, left + 2, w - 4, 2, BG_MODAL, hint);

        goto(p, top + 4, left + 3);
        p.write(BG_INPUT.as_bytes());
        let start = buf.len.saturating_sub(field_w.saturating_sub(1));
        let slice = &buf.data[start..buf.len];
        let mut shown = 0;
        for &ch in slice {
            if shown >= field_w {
                break;
            }
            let c = if secret {
                b'*'
            } else if (0x20..=0x7e).contains(&ch) {
                ch
            } else {
                b'?'
            };
            p.write(&[c]);
            shown += 1;
        }
        if shown < field_w {
            write_rep(p, " ", field_w - shown);
        }

        goto(p, top + h - 2, left + 2);
        p.write(BG_MODAL.as_bytes());
        write_fit(
            p,
            "Enter:Apply  Esc:Cancel  Backspace:Del",
            w.saturating_sub(4),
        );

        // Put visible cursor at end of text
        goto(p, top + 4, left + 3 + shown.min(field_w.saturating_sub(1)));
        p.write(SHOW_CURSOR.as_bytes());
        p.flush();

        let key = read_key(p);
        p.write(HIDE_CURSOR.as_bytes());

        match key {
            Some(Key::Enter) => return Some(buf),
            Some(Key::Esc) | None => {
                if secret {
                    volatile_zero(&mut buf.data);
                }
                return None;
            }
            Some(Key::Backspace) => {
                if buf.len > 0 {
                    buf.len -= 1;
                    if secret {
                        volatile_zero(&mut buf.data[buf.len..buf.len + 1]);
                    }
                }
            }
            Some(Key::Char(c)) if (0x20..=0x7e).contains(&c) && buf.len < cap => {
                buf.data[buf.len] = c;
                buf.len += 1;
            }
            _ => {}
        }
    }
}

// ---- Pin parsing helpers ----------------------------------------------------

fn parse_u8_list<const K: usize>(text: &str) -> Option<[u8; K]> {
    let mut out = [0u8; K];
    let mut idx = 0usize;
    for tok in text.split([' ', ',', '\t']) {
        if tok.is_empty() {
            continue;
        }
        if idx >= K {
            return None;
        }
        let s = tok
            .strip_prefix("GP")
            .or_else(|| tok.strip_prefix("gp"))
            .unwrap_or(tok);
        let v: u8 = s.parse().ok()?;
        out[idx] = v;
        idx += 1;
    }
    (idx == K).then_some(out)
}

// ---- Inline cycling (+ / -) and Enter editing -------------------------------

fn cycle_item(st: &mut State, dir: i8) {
    let item = st.cur_item();
    if st.is_locked(item) {
        st.set_status(
            StatusKind::Info,
            "This field is locked by current board/display settings.",
        );
        return;
    }
    match item {
        Item::Countdown => {
            let v = (i16::from(st.cfg.countdown) + i16::from(dir))
                .clamp(0, i16::from(COUNTDOWN_MAX)) as u8;
            st.cfg.countdown = v;
        }
        Item::Cpu => {
            let pos = CPU_ORDER.iter().position(|&x| x == st.cfg.cpu).unwrap_or(0) as i16;
            let next = (pos + i16::from(dir)).rem_euclid(CPU_ORDER.len() as i16) as usize;
            st.cfg.cpu = CPU_ORDER[next];
        }
        Item::Psram => {
            let mut choices = [CS_AUTO; 5];
            let mut n = 1usize;
            for &pin in &CS1_PINS {
                if pins::exists(pin, st.env.gpio_count) {
                    choices[n] = pin;
                    n += 1;
                }
            }
            let pos = choices[..n]
                .iter()
                .position(|&x| x == st.cfg.psram_cs)
                .unwrap_or(0) as i16;
            let next = (pos + i16::from(dir)).rem_euclid(n as i16) as usize;
            st.cfg.psram_cs = choices[next];
        }
        Item::PsramHigh => {
            st.cfg.psram_high = if st.cfg.psram_high == PSRAM_HIGH_OFF {
                PSRAM_HIGH_POOL
            } else {
                PSRAM_HIGH_OFF
            };
        }
        Item::Qmi => {
            st.cfg.qmi = if st.cfg.qmi == QMI_FULL {
                QMI_REDUCED
            } else {
                QMI_FULL
            };
        }
        Item::SdClock => {
            st.cfg.sd_clock = (st.cfg.sd_clock + dir).clamp(SD_SAFE, SD_SUPER);
        }
        Item::WifiEnable => {
            st.cfg.wifi_off = if st.cfg.wifi_off == 0 { 1 } else { 0 };
        }
        Item::DisplayMode => {
            let total = (MODES.len() + 1) as i16;
            let next = (i16::from(st.cfg.display) + i16::from(dir)).rem_euclid(total) as u8;
            st.cfg.set_display(next);
        }
        Item::UsbPort => {
            if st.cfg.display == 0 {
                st.set_status(StatusKind::Err, "USB keyboard mode requires HDMI display.");
            } else {
                st.cfg.usb = if st.cfg.usb == USB_CONSOLE {
                    USB_KEYBOARD
                } else {
                    USB_CONSOLE
                };
            }
        }
        _ => {}
    }
}

#[inline(never)]
fn edit_item(p: &mut dyn Platform, st: &mut State) -> Option<ExitReason> {
    let item = st.cur_item();
    if st.is_locked(item) {
        st.set_status(
            StatusKind::Info,
            "This field is locked by current board/display settings.",
        );
        return None;
    }

    match item {
        Item::Board => {
            let opts: [&str; boards::BOARDS.len()] =
                core::array::from_fn(|i| boards::BOARDS[i].name);
            if let Some(idx) = modal_list(p, st, "Board Preset", &opts, usize::from(st.cfg.board))
                && idx as u8 != st.cfg.board
            {
                reset_board_keep_own(&mut st.cfg, idx as u8);
                st.set_status(
                    StatusKind::Ok,
                    "Applied board preset (kept name, Wi-Fi, root pw).",
                );
            }
        }
        Item::Name => {
            let mut init_buf = [0u8; NAME_MAX];
            let init_len = usize::from(st.cfg.name_len).min(NAME_MAX);
            init_buf[..init_len].copy_from_slice(&st.cfg.name[..init_len]);
            if let Some(b) = modal_text::<NAME_MAX>(
                p,
                st,
                "System Name (Hostname)",
                "1-32 letters, digits, hyphens (blank = 'rp2350'):",
                &init_buf[..init_len],
                NAME_MAX,
                false,
            ) {
                if b.len == 0 {
                    st.cfg.name = [0; NAME_MAX];
                    st.cfg.name_len = 0;
                    st.set_status(StatusKind::Ok, "System name reset to default ('rp2350').");
                } else if config::name_ok(b.as_bytes()) {
                    st.cfg.name = [0; NAME_MAX];
                    st.cfg.name[..b.len].copy_from_slice(b.as_bytes());
                    st.cfg.name_len = b.len as u8;
                    st.set_status(StatusKind::Ok, "System name updated.");
                } else {
                    st.set_status(
                        StatusKind::Err,
                        "Invalid name: use letters, digits, hyphens (no leading/trailing -).",
                    );
                }
            }
        }
        Item::RootPw => {
            if let Some(mut p1) = modal_text::<64>(
                p,
                st,
                "Root Password (1/2)",
                "Enter new root password (leave blank to clear):",
                b"",
                64,
                true,
            ) {
                if p1.len == 0 {
                    volatile_zero(&mut st.cfg.root);
                    st.set_status(StatusKind::Ok, "Root password cleared.");
                } else if let Some(mut p2) = modal_text::<64>(
                    p,
                    st,
                    "Root Password (2/2)",
                    "Re-enter root password to confirm:",
                    b"",
                    64,
                    true,
                ) {
                    if p1.as_bytes() == p2.as_bytes() {
                        let mut salt = [0u8; rootpw::SALT_BYTES];
                        p.fill_random(&mut salt);
                        st.cfg.root = rootpw::hash(p1.as_bytes(), &salt);
                        volatile_zero(&mut salt);
                        st.set_status(StatusKind::Ok, "Root password hash updated.");
                    } else {
                        st.set_status(StatusKind::Err, "Passwords did not match.");
                    }
                    volatile_zero(&mut p2.data);
                }
                volatile_zero(&mut p1.data);
            }
        }
        Item::Countdown => {
            let mut init = Buf::<8>::new();
            let _ = write!(init, "{}", st.cfg.countdown);
            if let Some(b) = modal_text::<4>(
                p,
                st,
                "Boot Countdown",
                "Seconds before booting Linux (0-60):",
                init.as_bytes(),
                2,
                false,
            ) {
                match b.as_str().trim().parse::<u8>() {
                    Ok(n) if n <= COUNTDOWN_MAX => {
                        st.cfg.countdown = n;
                        st.set_status(StatusKind::Ok, "Boot countdown updated.");
                    }
                    _ => st.set_status(StatusKind::Err, "Enter a number between 0 and 60."),
                }
            }
        }
        Item::Cpu => {
            let opts = [
                "150 MHz (1.10V, stock)",
                "200 MHz (1.10V)",
                "250 MHz (1.15V)",
                "300 MHz (1.15V)",
                "336 MHz (1.20V, HDMI)",
                "348 MHz (1.30V, max)",
            ];
            let cur = CPU_ORDER.iter().position(|&x| x == st.cfg.cpu).unwrap_or(0);
            if let Some(idx) = modal_list(p, st, "CPU Speed", &opts, cur) {
                st.cfg.cpu = CPU_ORDER[idx];
                st.set_status(StatusKind::Ok, "CPU speed updated.");
            }
        }
        Item::Psram => {
            let opts_arr: [&str; 5] = ["Auto (probe at boot)", "GP0", "GP8", "GP19", "GP47"];
            let vals: [u8; 5] = [CS_AUTO, 0, 8, 19, 47];
            let count = if st.env.gpio_count >= 48 { 5 } else { 4 };
            let cur = vals[..count]
                .iter()
                .position(|&x| x == st.cfg.psram_cs)
                .unwrap_or(0);
            if let Some(idx) = modal_list(p, st, "PSRAM Chip Select", &opts_arr[..count], cur) {
                st.cfg.psram_cs = vals[idx];
                st.set_status(StatusKind::Ok, "PSRAM CS pin updated.");
            }
        }
        Item::PsramHigh => cycle_item(st, 1),
        Item::Qmi => cycle_item(st, 1),
        Item::SdPins => {
            let [miso, cs, sck, mosi] = st.cfg.sd;
            let mut init = Buf::<24>::new();
            let _ = write!(init, "{} {} {} {}", miso, cs, sck, mosi);
            if let Some(b) = modal_text::<24>(
                p,
                st,
                "SD Card Pins",
                "Enter 4 GPIO pins: MISO CS SCK MOSI",
                init.as_bytes(),
                20,
                false,
            ) {
                if let Some(pins4) = parse_u8_list::<4>(b.as_str()) {
                    let mut tmp = st.cfg;
                    tmp.sd = pins4;
                    match tmp
                        .check_sd(st.env.gpio_count)
                        .and_then(|_| tmp.check_pio0())
                    {
                        Ok(()) => {
                            st.cfg.sd = pins4;
                            st.set_status(StatusKind::Ok, "SD card pins updated.");
                        }
                        Err(e) => st.set_status(StatusKind::Err, e),
                    }
                } else {
                    st.set_status(
                        StatusKind::Err,
                        "Expected 4 pin numbers (MISO CS SCK MOSI).",
                    );
                }
            }
        }
        Item::SdClock => {
            let cur = st.cfg.sd_clock.saturating_sub(SD_SAFE).clamp(0, 4) as usize;
            if let Some(idx) = modal_list(p, st, "SD Card Clock", &SD_CLOCK_NAMES, cur) {
                st.cfg.sd_clock = SD_SAFE + idx as i8;
                st.set_status(StatusKind::Ok, "SD card clock updated.");
            }
        }
        Item::WifiEnable => cycle_item(st, 1),
        Item::Ssid => {
            let ssid_copy = st.cfg.ssid;
            let ssid_len = usize::from(st.cfg.ssid_len).min(32);
            if let Some(b) = modal_text::<32>(
                p,
                st,
                "Wi-Fi Network (SSID)",
                "Enter SSID (up to 32 chars; blank clears):",
                &ssid_copy[..ssid_len],
                32,
                false,
            ) {
                st.cfg.ssid = [0; 32];
                st.cfg.ssid[..b.len].copy_from_slice(b.as_bytes());
                st.cfg.ssid_len = b.len as u8;
                st.set_status(StatusKind::Ok, "Wi-Fi SSID updated.");
            }
        }
        Item::Pass => {
            let mut pass_copy = st.cfg.pass;
            let pass_len = usize::from(st.cfg.pass_len).min(64);
            let res = modal_text::<64>(
                p,
                st,
                "Wi-Fi Passphrase",
                "WPA2 passphrase (8-63 chars, or blank for open):",
                &pass_copy[..pass_len],
                63,
                true,
            );
            volatile_zero(&mut pass_copy);
            if let Some(mut b) = res {
                if b.len == 0 || (8..=63).contains(&b.len) {
                    volatile_zero(&mut st.cfg.pass);
                    st.cfg.pass[..b.len].copy_from_slice(b.as_bytes());
                    st.cfg.pass_len = b.len as u8;
                    st.set_status(StatusKind::Ok, "Wi-Fi passphrase updated.");
                } else {
                    st.set_status(
                        StatusKind::Err,
                        "WPA passphrase must be 8 to 63 characters (or empty).",
                    );
                }
                volatile_zero(&mut b.data);
            }
        }
        Item::WifiPins => {
            let [on, dio, cs, clk] = st.cfg.wifi;
            let mut init = Buf::<24>::new();
            let _ = write!(init, "{} {} {} {}", on, dio, cs, clk);
            if let Some(b) = modal_text::<24>(
                p,
                st,
                "Wi-Fi Radio Pins",
                "Enter 4 GPIO pins: WL_ON DIO CS CLK",
                init.as_bytes(),
                20,
                false,
            ) {
                if let Some(pins4) = parse_u8_list::<4>(b.as_str()) {
                    let unique = (0..4).all(|i| (i + 1..4).all(|j| pins4[i] != pins4[j]));
                    let mut tmp = st.cfg;
                    tmp.wifi = pins4;
                    if !unique {
                        st.set_status(StatusKind::Err, "Wi-Fi pins must all be distinct.");
                    } else if pins4.iter().all(|&gp| pins::exists(gp, st.env.gpio_count)) {
                        match tmp.check_pio0() {
                            Ok(()) => {
                                st.cfg.wifi = pins4;
                                st.set_status(StatusKind::Ok, "Wi-Fi pins updated.");
                            }
                            Err(e) => st.set_status(StatusKind::Err, e),
                        }
                    } else {
                        st.set_status(
                            StatusKind::Err,
                            "A pin number is out of range for this chip.",
                        );
                    }
                } else {
                    st.set_status(
                        StatusKind::Err,
                        "Expected 4 pin numbers (WL_ON DIO CS CLK).",
                    );
                }
            }
        }
        Item::DisplayMode => {
            let opts = [
                "Off (reclaims 172 KiB SRAM)",
                "1: 640x480 at 60 Hz (80x30)",
                "2: 848x480 at 60 Hz (106x30)",
                "3: 1024x768 at 60 Hz (128x48)",
                "4: 1280x720 at 60 Hz (160x45)",
                "5: 1280x720 at 30 Hz (160x45)",
            ];
            if let Some(idx) = modal_list(
                p,
                st,
                "HDMI Display Mode",
                &opts,
                usize::from(st.cfg.display),
            ) {
                st.cfg.set_display(idx as u8);
                st.set_status(StatusKind::Ok, "Display mode updated.");
            }
        }
        Item::HdmiPins => {
            // a known board's own first, if it has them
            let board = st.cfg.board().hdmi.filter(|_| st.cfg.board_fixed());
            let mut own = Buf::<32>::new();
            if let Some(b) = board {
                let _ = write!(own, "Board ({} {} {} {})", b[0], b[1], b[2], b[3]);
            }
            let all = [
                own.as_str(),
                "DVI Sock (14 12 18 16)",
                "Adafruit HSTX (14 18 16 12)",
                "Custom pins...",
            ];
            let skip = usize::from(board.is_none());
            let hp = st.cfg.hdmi_pins();
            let cur = if Some(hp) == board {
                0
            } else if hp == DVI_SOCK {
                1
            } else if hp == ADAFRUIT_HSTX {
                2
            } else {
                3
            };
            if let Some(idx) = modal_list(
                p,
                st,
                "HDMI Pinout (+ pins: CK D0 D1 D2)",
                &all[skip..],
                cur - skip,
            ) {
                match idx + skip {
                    0 => {
                        st.cfg.hdmi = [0; 4];
                        st.set_status(StatusKind::Ok, "HDMI pins set to the board's.");
                    }
                    1 => {
                        st.cfg.hdmi = DVI_SOCK;
                        st.set_status(StatusKind::Ok, "HDMI pins set to DVI Sock.");
                    }
                    2 => {
                        st.cfg.hdmi = ADAFRUIT_HSTX;
                        st.set_status(StatusKind::Ok, "HDMI pins set to Adafruit HSTX.");
                    }
                    _ => {
                        let mut init = Buf::<24>::new();
                        let _ = write!(init, "{} {} {} {}", hp[0], hp[1], hp[2], hp[3]);
                        if let Some(b) = modal_text::<24>(
                            p,
                            st,
                            "Custom HDMI Pins",
                            "Enter + pins (GP12-19) for CK D0 D1 D2:",
                            init.as_bytes(),
                            20,
                            false,
                        ) {
                            if let Some(pins4) = parse_u8_list::<4>(b.as_str()) {
                                match glass::hstx::check_pins(pins4) {
                                    Ok(()) => {
                                        st.cfg.hdmi = pins4;
                                        st.set_status(StatusKind::Ok, "Custom HDMI pins updated.");
                                    }
                                    Err(e) => st.set_status(StatusKind::Err, e),
                                }
                            } else {
                                st.set_status(
                                    StatusKind::Err,
                                    "Expected 4 pin numbers (CK D0 D1 D2).",
                                );
                            }
                        }
                    }
                }
            }
        }
        // a board's own audio: on or off, on its pins
        Item::I2sPins if st.cfg.board_fixed() && st.cfg.board().audio.is_some() => {
            if st.cfg.i2s_pins().is_some() {
                st.cfg.i2s = [0; 3];
                st.set_status(StatusKind::Ok, "Board audio off.");
            } else if let Some(a) = st.cfg.board().audio {
                st.cfg.i2s = a.i2s;
                st.set_status(StatusKind::Ok, "Board audio on.");
            }
        }
        Item::I2sPins => {
            let mut init = Buf::<24>::new();
            if let Some([lrc, bclk, din]) = st.cfg.i2s_pins() {
                let _ = write!(init, "{} {} {}", lrc, bclk, din);
            }
            if let Some(b) = modal_text::<24>(
                p,
                st,
                "I2S Audio Pins",
                "Enter 3 GPIO pins: LRC BCLK DIN (blank = Off):",
                init.as_bytes(),
                18,
                false,
            ) {
                if b.as_str().trim().is_empty() {
                    st.cfg.i2s = [0; 3];
                    st.set_status(StatusKind::Ok, "I2S audio disabled.");
                } else if let Some(pins3) = parse_u8_list::<3>(b.as_str()) {
                    let mut tmp = st.cfg;
                    tmp.i2s = pins3;
                    match tmp.check_i2s(st.env.gpio_count) {
                        Ok(()) => {
                            st.cfg.i2s = pins3;
                            st.set_status(StatusKind::Ok, "I2S audio pins updated.");
                        }
                        Err(e) => st.set_status(StatusKind::Err, e),
                    }
                } else {
                    st.set_status(
                        StatusKind::Err,
                        "Expected 3 pin numbers (LRC BCLK DIN) or blank.",
                    );
                }
            }
        }
        Item::UsbPort => {
            let opts = [
                "USB Console (+ USB Ethernet when Wi-Fi off)",
                "USB Keyboards & Mice (Host)",
            ];
            if let Some(idx) = modal_list(p, st, "USB Port Mode", &opts, usize::from(st.cfg.usb)) {
                if idx as u8 == USB_KEYBOARD && st.cfg.display == 0 {
                    st.set_status(StatusKind::Err, "USB keyboard mode requires HDMI display.");
                } else {
                    st.cfg.usb = idx as u8;
                    st.set_status(StatusKind::Ok, "USB port mode updated.");
                }
            }
        }
        Item::FindPsram => run_platform_action(p, st, Action::FindPsram),
        Item::TestSd => {
            if modal_confirm(
                p,
                st,
                "SD Card Soak Test",
                "Run 16 MiB read + 64 KiB in-place rewrite test on the SD card?",
            ) {
                run_platform_action(p, st, Action::TestSd);
            }
        }
        Item::TestRadio => run_platform_action(p, st, Action::TestRadio),
        Item::TestI2s => run_platform_action(p, st, Action::TestI2s),
        Item::InitHome => {
            if modal_confirm(
                p,
                st,
                "Initialize /home",
                "Erase the 1 MiB /home flash partition and create a fresh JFFS2?",
            ) {
                run_platform_action(p, st, Action::InitHome);
            }
        }
        Item::Save => {
            let _ = do_save(p, st);
        }
        Item::SaveReboot => {
            if do_save(p, st)
                && let Some(r) = run_exit_action(p, st, Action::Reboot)
            {
                return Some(r);
            }
        }
        Item::Revert => {
            if !st.dirty() {
                st.set_status(StatusKind::Info, "No unsaved changes to revert.");
            } else if modal_confirm(p, st, "Revert Changes", "Discard all unsaved edits?") {
                st.cfg = st.saved.unwrap_or(st.defaults_base);
                st.set_status(StatusKind::Ok, "Reverted to last saved configuration.");
            }
        }
        Item::Defaults => {
            if modal_confirm(
                p,
                st,
                "Load Board Defaults",
                "Reset hardware settings to board defaults (keeps name, Wi-Fi, root pw)?",
            ) {
                let board = st.cfg.board;
                reset_board_keep_own(&mut st.cfg, board);
                st.set_status(
                    StatusKind::Ok,
                    "Loaded board defaults (kept name, Wi-Fi, root pw).",
                );
            }
        }
        Item::Reboot => {
            let proceed = !st.dirty()
                || modal_confirm(
                    p,
                    st,
                    "Unsaved Changes",
                    "Reboot WITHOUT saving your changes?",
                );
            if proceed && let Some(r) = run_exit_action(p, st, Action::Reboot) {
                return Some(r);
            }
        }
        Item::RebootSetup => {
            let proceed = !st.dirty()
                || modal_confirm(
                    p,
                    st,
                    "Unsaved Changes",
                    "Reboot into pre-boot config setup WITHOUT saving?",
                );
            if proceed && let Some(r) = run_exit_action(p, st, Action::RebootSetup) {
                return Some(r);
            }
        }
        Item::QuitLinux => {
            let proceed = !st.dirty()
                || modal_confirm(
                    p,
                    st,
                    "Unsaved Changes",
                    "Exit to shell WITHOUT saving your changes?",
                );
            if proceed {
                return Some(ExitReason::Quit);
            }
        }
        Item::HomeInfo => {}
    }
    None
}

#[inline(never)]
fn do_save(p: &mut dyn Platform, st: &mut State) -> bool {
    if let Err(e) = st.cfg.check(st.env.gpio_count) {
        st.set_status(StatusKind::Err, e);
        return false;
    }
    let mut img = [0u8; config::LEN];
    st.cfg.encode(&mut img);
    let res = p.save_config(&img);
    volatile_zero(&mut img);
    match res {
        Ok(msg) => {
            st.saved = Some(st.cfg);
            st.set_status(StatusKind::Ok, msg);
            true
        }
        Err(e) => {
            st.set_status(StatusKind::Err, e);
            false
        }
    }
}

fn run_platform_action(p: &mut dyn Platform, st: &mut State, act: Action) {
    let mut msg = [0u8; 160];
    let mut msg_len = 0usize;
    let res = p.run_action(act, &st.cfg, &mut msg, &mut msg_len);
    let len = msg_len.min(msg.len());
    match res {
        ActionResult::Message(s) => st.set_status(StatusKind::Ok, s),
        ActionResult::Ok => {
            let s = core::str::from_utf8(&msg[..len]).unwrap_or("Done.");
            st.set_status(StatusKind::Ok, s);
        }
        ActionResult::Err(s) => st.set_status(StatusKind::Err, s),
        ActionResult::ErrMsg => {
            let s = core::str::from_utf8(&msg[..len]).unwrap_or("Operation failed.");
            st.set_status(StatusKind::Err, s);
        }
        ActionResult::FoundPsram { cs, mb } => {
            if !st.cfg.board_fixed() {
                st.cfg.psram_cs = cs;
            }
            if len > 0
                && let Ok(s) = core::str::from_utf8(&msg[..len])
            {
                st.set_status(StatusKind::Ok, s);
            } else {
                let mut b = Buf::<160>::new();
                let _ = write!(b, "Found {} MiB PSRAM on GP{}.", mb, cs);
                st.set_status(StatusKind::Ok, b.as_str());
            }
        }
        ActionResult::HomeFormatted(hs) => {
            st.env.home_status = hs;
            st.set_status(StatusKind::Ok, "/home initialized (empty JFFS2).");
        }
        ActionResult::HomeFailed(hs, s) => {
            st.env.home_status = hs;
            st.set_status(StatusKind::Err, s);
        }
        ActionResult::Exit => {}
    }
}

fn run_exit_action(p: &mut dyn Platform, st: &mut State, act: Action) -> Option<ExitReason> {
    let mut msg = [0u8; 160];
    let mut msg_len = 0usize;
    let res = p.run_action(act, &st.cfg, &mut msg, &mut msg_len);
    let len = msg_len.min(msg.len());
    match res {
        ActionResult::Exit => Some(ExitReason::Rebooted),
        ActionResult::Message(s) => {
            st.set_status(StatusKind::Info, s);
            None
        }
        ActionResult::Ok => {
            let s = core::str::from_utf8(&msg[..len]).unwrap_or("Done.");
            st.set_status(StatusKind::Info, s);
            None
        }
        ActionResult::Err(s) => {
            st.set_status(StatusKind::Err, s);
            None
        }
        ActionResult::ErrMsg => {
            let s = core::str::from_utf8(&msg[..len]).unwrap_or("Operation failed.");
            st.set_status(StatusKind::Err, s);
            None
        }
        _ => None,
    }
}

// ---- Main Entry Point -------------------------------------------------------

/// Run the interactive paged BIOS UI until the user exits or reboots.
pub fn run(
    p: &mut dyn Platform,
    initial: Config,
    saved: Option<Config>,
    env: EnvInfo,
    why: Why,
) -> ExitReason {
    let (cols, rows) = p.term_size();
    let mut st = State {
        cfg: initial,
        saved,
        defaults_base: initial,
        env,
        page_idx: 0,
        row_idx: [0; 6],
        cols: usize::from(cols.max(60)),
        rows: usize::from(rows.max(20)),
        status: Buf::new(),
        status_kind: StatusKind::Info,
    };

    match why {
        Why::Linux => st.set_status(
            StatusKind::Info,
            "Linux Config Utility - edits take effect after Save & Reboot.",
        ),
        Why::Empty => st.set_status(
            StatusKind::Info,
            "No board config in flash yet. Review each page, then Save & Reboot.",
        ),
        Why::Legacy => st.set_status(
            StatusKind::Info,
            "Imported legacy Wi-Fi settings. Review settings, then Save & Reboot.",
        ),
        Why::Invalid => st.set_status(
            StatusKind::Err,
            "Stored config was invalid; loaded defaults. Check settings and Save.",
        ),
        Why::FailedBoots(n) => {
            let mut b = Buf::<128>::new();
            let _ = write!(
                b,
                "Opened after {} failed boots (running at safe 150 MHz). Check clocks/pins.",
                n
            );
            st.set_status(StatusKind::Err, b.as_str());
        }
        Why::Requested => st.set_status(StatusKind::Info, "Opened via 'reboot config'."),
        Why::Key => st.set_status(StatusKind::Info, "Opened from boot countdown."),
        Why::NoPsram => st.set_status(
            StatusKind::Err,
            "No PSRAM answered at boot. Check PSRAM CS pin or run Tools -> Find PSRAM.",
        ),
    }

    let reason = loop {
        draw_screen(p, &st);
        let Some(key) = read_key(p) else {
            break ExitReason::Quit;
        };
        let npages = st.pages().len();

        match key {
            Key::Left | Key::BackTab => {
                st.page_idx = if st.page_idx == 0 {
                    npages - 1
                } else {
                    st.page_idx - 1
                };
            }
            Key::Right | Key::Tab => {
                st.page_idx = (st.page_idx + 1) % npages;
            }
            Key::Up => {
                let n = st.items().len();
                let r = st.cur_row();
                st.row_idx[st.page_idx] = if r == 0 { n - 1 } else { r - 1 };
            }
            Key::Down => {
                let n = st.items().len();
                let r = st.cur_row();
                st.row_idx[st.page_idx] = (r + 1) % n;
            }
            Key::Char(b'+' | b'=') => cycle_item(&mut st, 1),
            Key::Char(b'-') => cycle_item(&mut st, -1),
            Key::Char(b' ') | Key::Enter => {
                if let Some(r) = edit_item(p, &mut st) {
                    break r;
                }
            }
            Key::F10 | Key::CtrlS => {
                if modal_confirm(
                    p,
                    &st,
                    "Save Configuration",
                    "Validate and save changes now?",
                ) {
                    let _ = do_save(p, &mut st);
                }
            }
            Key::Esc | Key::Char(b'q') => {
                let exit_page = npages - 1;
                if st.page_idx != exit_page {
                    st.page_idx = exit_page;
                } else if !st.env.preboot {
                    let ok = !st.dirty()
                        || modal_confirm(
                            p,
                            &st,
                            "Exit to Shell",
                            "Discard unsaved changes and exit?",
                        );
                    if ok {
                        break ExitReason::Quit;
                    }
                }
            }
            Key::Redraw => {
                let (c, r) = p.term_size();
                st.cols = usize::from(c.max(60));
                st.rows = usize::from(r.max(20));
            }
            Key::Char(d @ b'1'..=b'6') => {
                let idx = usize::from(d - b'1');
                if idx < npages {
                    st.page_idx = idx;
                }
            }
            _ => {}
        }
    };

    // Scrub secrets from stack state before returning
    scrub_config(&mut st.cfg);
    if let Some(ref mut s) = st.saved {
        scrub_config(s);
    }
    scrub_config(&mut st.defaults_base);

    // Clean terminal restore
    p.write(RESET.as_bytes());
    p.write(SHOW_CURSOR.as_bytes());
    p.write(CLEAR_HOME.as_bytes());
    p.write(CLR_EOL.as_bytes());
    p.flush();
    reason
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockPlat<'a> {
        input: &'a [u8],
        pos: usize,
    }

    impl Platform for MockPlat<'_> {
        fn write(&mut self, _bytes: &[u8]) {}
        fn read_byte(&mut self) -> Option<u8> {
            let b = *self.input.get(self.pos)?;
            self.pos += 1;
            Some(b)
        }
        fn wait_byte(&mut self, _timeout_ms: u32) -> Option<u8> {
            self.read_byte()
        }
        fn term_size(&mut self) -> (u16, u16) {
            (80, 24)
        }
        fn fill_random(&mut self, dst: &mut [u8]) {
            for (i, b) in dst.iter_mut().enumerate() {
                *b = (i as u8).wrapping_mul(37).wrapping_add(11);
            }
        }
        fn save_config(&mut self, _img: &[u8; config::LEN]) -> Result<&'static str, &'static str> {
            Ok("ok")
        }
        fn run_action(
            &mut self,
            _act: Action,
            _cfg: &Config,
            _msg: &mut [u8],
            _msg_len: &mut usize,
        ) -> ActionResult {
            ActionResult::Ok
        }
    }

    #[test]
    fn read_key_handles_csi_ss3_and_ignores_unknown() {
        let mut p = MockPlat {
            input: b"\x1b[A\x1b[B\x1b[C\x1b[D\x1b[Z\x1b[21~\x1b[3~\x1b[5~\x1bOA\x1bOB\x1bOC\x1bOD\x1bOP\x1b",
            pos: 0,
        };
        assert_eq!(read_key(&mut p), Some(Key::Up));
        assert_eq!(read_key(&mut p), Some(Key::Down));
        assert_eq!(read_key(&mut p), Some(Key::Right));
        assert_eq!(read_key(&mut p), Some(Key::Left));
        assert_eq!(read_key(&mut p), Some(Key::BackTab));
        assert_eq!(read_key(&mut p), Some(Key::F10));
        // Delete and PageUp must be ignored, not treated as Esc
        assert_eq!(read_key(&mut p), Some(Key::Char(0)));
        assert_eq!(read_key(&mut p), Some(Key::Char(0)));
        // SS3 arrows
        assert_eq!(read_key(&mut p), Some(Key::Up));
        assert_eq!(read_key(&mut p), Some(Key::Down));
        assert_eq!(read_key(&mut p), Some(Key::Right));
        assert_eq!(read_key(&mut p), Some(Key::Left));
        // SS3 F1 ignored
        assert_eq!(read_key(&mut p), Some(Key::Char(0)));
        // Bare Esc at end of stream
        assert_eq!(read_key(&mut p), Some(Key::Esc));
        assert_eq!(read_key(&mut p), None);
    }

    #[test]
    fn config_encode_decode_roundtrip() {
        let mut cfg = Config::DEFAULT;
        cfg.countdown = 7;
        cfg.wifi_off = 1;
        cfg.name[..4].copy_from_slice(b"test");
        cfg.name_len = 4;
        let mut img = [0u8; config::LEN];
        cfg.encode(&mut img);
        let decoded = Config::decode(&img, 48).expect("decode failed");
        assert!(decoded == cfg);
    }
}
