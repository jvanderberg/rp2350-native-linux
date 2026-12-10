//! The board config: what this board has where (the PSRAM's chip select,
//! the SD card's and the Wi-Fi radio's pins), the CPU speed, the Wi-Fi
//! network, how long the boot waits for a key, the HDMI display and what
//! the USB port is while Linux runs, the system name (Linux's hostname)
//! and root's password (its hash only, `rootpw`). It is set in the setup
//! screen (`setup`), the only place that writes it, and kept in the 4 KB
//! flash sector at `ADDR`. Linux never writes it (flash.rs refuses the
//! sector to Linux); the stub tells Linux what it needs through the device
//! tree it hands over (`fdt`).
//!
//! Layout, little-endian:
//!
//! | Offset | What |
//! |---|---|
//! | 0 | magic "RPCF" |
//! | 4 | version (u16), bytes covered `LEN` (u16) |
//! | 8 | CRC-32 (IEEE) of bytes 12..LEN |
//! | 12 | CPU speed (index into `board::CPU_PRESETS`), countdown (s), PSRAM CS pin (0xff: find it), board (index into `boards::BOARDS`; 0: generic) |
//! | 16 | SD card: MISO, CS, SCK, MOSI |
//! | 20 | Wi-Fi: WL_ON, DIO, CS, CLK |
//! | 24 | SSID length, passphrase length, 0, 0 |
//! | 28 | SSID (32 bytes) |
//! | 60 | passphrase (64 bytes) |
//! | 124 | display (0: off; else `glass::mode::MODES` index + 1), USB port (`USB_*`), Wi-Fi off (0: on, 1: off), 0 |
//! | 128 | HDMI: the + pins of CK, D0, D1, D2 (all 0: the DVI Sock's) |
//! | 132 | PSRAM past 8 MiB (0: unused; 1: Linux's ATRANS high pool), flash and PSRAM clock (`QMI_*`), SD card clock (`SD_*`, a signed byte), 0 |
//! | 136 | system name length (0: `NAME_DEFAULT`), 0, 0, 0 |
//! | 140 | system name (32 bytes): Linux's hostname |
//! | 172 | root's password: its SHA-256-crypt hash, `rootpw::HASH_LEN` (63) bytes; all zero: none |
//! | 236 | I2S audio: LRC, BCLK, DIN (all 0: off) |
//! | 239 | reserved for options to come, zero (covered by the CRC) |
//! | 1024 | not used |
//!
//! The sector as tools/wifi.sh left it (magic "WIFI", the network only) is
//! not a config, but setup starts from its network.

use crate::board::CPU_PRESETS;
use crate::boards;
use crate::pins::{self, SpiRole};
use core::ptr::read_volatile;

pub const ADDR: u32 = 0x103F_F000;
const MAGIC: u32 = u32::from_le_bytes(*b"RPCF");
const VERSION: u16 = 1;
/// The bytes the CRC covers: the header, the fields and the reserved space.
/// The rest of the sector stays erased.
pub const LEN: usize = 1024;
const LEGACY_WIFI_MAGIC: u32 = u32::from_le_bytes(*b"WIFI");

/// PSRAM chip select: look for it at boot (`pins::CS1_PINS`).
pub const CS_AUTO: u8 = 0xff;
pub const COUNTDOWN_MAX: u8 = 60;

/// The USB port while Linux runs: the console (CDC serial), or a host for
/// keyboards (the console is then the HDMI display). The stub itself (its
/// countdown and setup) always has the console there.
pub const USB_CONSOLE: u8 = 0;
pub const USB_KEYBOARD: u8 = 1;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Config {
    pub cpu: u8,
    /// Which board (`boards::BOARDS`): its power switches, Linux's pins.
    pub board: u8,
    pub countdown: u8,
    pub psram_cs: u8,
    /// MISO, CS, SCK, MOSI
    pub sd: [u8; 4],
    /// WL_ON, DIO, CS, CLK
    pub wifi: [u8; 4],
    pub ssid: [u8; 32],
    pub ssid_len: u8,
    pub pass: [u8; 64],
    pub pass_len: u8,
    /// 0: no display; else the mode, `glass::mode::MODES` index + 1.
    pub display: u8,
    /// `USB_CONSOLE` or `USB_KEYBOARD`.
    pub usb: u8,
    /// 0: Wi-Fi enabled when an SSID is configured; 1: Wi-Fi disabled (USB
    /// Ethernet backs `eth0` in console mode while keeping SSID/pass saved).
    pub wifi_off: u8,
    /// The + pins of the HDMI CK, D0, D1 and D2 pairs; all 0: the DVI Sock's.
    pub hdmi: [u8; 4],
    /// `PSRAM_HIGH_*`: what PSRAM past the kernel's 8 MiB is for.
    pub psram_high: u8,
    /// `QMI_*`: how fast the flash and the PSRAM run.
    pub qmi: u8,
    /// `SD_*`: how fast the SD card runs.
    pub sd_clock: i8,
    /// The system name, Linux's hostname (`name`); length 0: `NAME_DEFAULT`.
    pub name: [u8; NAME_MAX],
    pub name_len: u8,
    /// Root's password, as /etc/shadow has it (`rootpw::hash`); all zero:
    /// none, so logins ask for none.
    pub root: [u8; rootpw::HASH_LEN],
    /// I2S audio (MAX98357A): LRC, BCLK, DIN; all zero: off.
    pub i2s: [u8; 3],
}

/// The system name when none is set.
pub const NAME_DEFAULT: &[u8] = b"rp2350";
pub const NAME_MAX: usize = 32;
/// Where root's password hash is in the sector.
const ROOT: usize = 172;
/// Where the I2S audio pins (LRC, BCLK, DIN) are in the sector.
const I2S: usize = 236;

/// Whether `n` can be a system name: a hostname label (RFC 1123), 1 to
/// `NAME_MAX` letters, digits and hyphens, no hyphen first or last.
pub fn name_ok(n: &[u8]) -> bool {
    (1..=NAME_MAX).contains(&n.len())
        && n.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'-')
        && n[0] != b'-'
        && n[n.len() - 1] != b'-'
}

/// The flash and PSRAM clock (QMI SCK, clk_sys over a whole divider): full
/// runs them at up to 116 MHz (112 at 336 MHz); reduced at up to 88 MHz
/// (84 at 336 MHz), for a board whose QMI lines run close enough to the
/// radio to drown its 2.4 GHz reception (one PCB received at a quarter of
/// the speed at 112 MHz).
pub const QMI_FULL: u8 = 0;
pub const QMI_REDUCED: u8 = 1;

/// The SD card's clock, in steps from Normal (`sd::level_hz` has the
/// rates): Safe and Slow (about 12.5 and 25 MHz, the card's default-speed
/// mode), Normal (about 50 MHz, its high-speed mode; 0, which older configs
/// hold), Fast and Super (overclocked, for a card and wiring that take it;
/// one that fails drops to Normal until the next boot, sdcard's
/// `OVER_LIMIT`).
pub const SD_SAFE: i8 = -2;
pub const SD_SLOW: i8 = -1;
pub const SD_NORMAL: i8 = 0;
pub const SD_FAST: i8 = 1;
pub const SD_SUPER: i8 = 2;
/// Their names, slowest first (`SD_SAFE` + the index).
#[allow(dead_code)]
pub const SD_CLOCK_NAMES: [&str; 5] = ["Safe", "Slow", "Normal", "Fast", "Super"];

/// PSRAM past the kernel's 8 MiB (a 16 MiB chip): unused, or the ATRANS
/// high pool (Linux's processes' memory, `/chosen/rp2350,psram-high`).
pub const PSRAM_HIGH_OFF: u8 = 0;
pub const PSRAM_HIGH_POOL: u8 = 1;

#[allow(dead_code)]
pub const SD_MISO: usize = 0;
pub const WL_DIO: usize = 1;
pub const WL_CLK: usize = 3;

/// The SPI block (0 or 1) the SD card runs on, when its MISO, SCK and MOSI
/// are an SPI block's RX, SCK and TX pins (the CS is a GPIO, any pin);
/// `None`: on PIO0, which takes any pins (sd.rs).
pub fn sd_spi(sd: [u8; 4]) -> Option<u8> {
    let [miso, _, sck, mosi] = sd;
    (pins::spi_role(miso) == SpiRole::Rx
        && pins::spi_role(sck) == SpiRole::Sck
        && pins::spi_role(mosi) == SpiRole::Tx
        && pins::spi_block(miso) == pins::spi_block(sck)
        && pins::spi_block(mosi) == pins::spi_block(sck))
    .then(|| pins::spi_block(sck))
}

/// The 32-GPIO PIO window (GPIOBASE) for I2S pins: GP0-31 (0), or GP16-47
/// (16) when one of the pins is past GP31.
pub fn i2s_pio_base(i2s: [u8; 3]) -> u8 {
    if i2s.iter().any(|&p| p >= 32) { 16 } else { 0 }
}

/// Why there is no config in flash.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// Erased (or never written).
    Empty,
    /// The sector as tools/wifi.sh left it (a network only).
    Legacy,
    /// Something else, or a CRC that doesn't match.
    Invalid,
}

impl Config {
    /// Pico 2 W wiring for the radio, the SD card on SPI1 at GP8-11 and the
    /// PSRAM found at boot; stock clocks.
    pub const DEFAULT: Config = Config {
        cpu: 0,
        board: boards::GENERIC,
        countdown: 10,
        psram_cs: CS_AUTO,
        sd: [8, 9, 10, 11],
        wifi: [23, 24, 25, 29],
        ssid: [0; 32],
        ssid_len: 0,
        pass: [0; 64],
        pass_len: 0,
        display: 0,
        usb: USB_CONSOLE,
        wifi_off: 0,
        hdmi: [0; 4],
        psram_high: PSRAM_HIGH_OFF,
        qmi: QMI_FULL,
        sd_clock: SD_NORMAL,
        name: [0; NAME_MAX],
        name_len: 0,
        root: [0; rootpw::HASH_LEN],
        i2s: [0; 3],
    };

    /// The most the flash and PSRAM clock may be (`board::qmi_clkdiv`).
    pub fn qmi_max_hz(&self) -> u32 {
        if self.qmi == QMI_REDUCED {
            88_000_000
        } else {
            116_000_000
        }
    }

    /// The SD card's clock at clk_sys `sys_hz` (`SdCard::new`).
    pub fn sd_hz(&self, sys_hz: u32) -> u32 {
        crate::sd::level_hz(self.sd_clock, sd_spi(self.sd).is_some(), sys_hz)
    }

    /// Board `b`'s defaults: its pins, stock clocks, no display, no network.
    #[allow(dead_code)]
    pub fn for_board(b: u8) -> Config {
        let d = boards::get(b);
        Config {
            board: b,
            psram_cs: d.psram_cs,
            sd: d.sd.unwrap_or(Config::DEFAULT.sd),
            wifi: d.wifi,
            hdmi: d.hdmi.unwrap_or(Config::DEFAULT.hdmi),
            ..Config::DEFAULT
        }
    }

    pub fn board(&self) -> &'static boards::Board {
        boards::get(self.board)
    }

    /// Whether the board sets the pins (any board but the generic one).
    pub fn board_fixed(&self) -> bool {
        self.board != boards::GENERIC
    }

    /// A board that sets the pins: its own, whatever the sector held (the
    /// SD card's and the HDMI pins only if the board has them).
    fn board_pins(&mut self) {
        if self.board_fixed() {
            let d = self.board();
            self.psram_cs = d.psram_cs;
            self.wifi = d.wifi;
            if let Some(sd) = d.sd {
                self.sd = sd;
            }
            if let Some(hdmi) = d.hdmi {
                self.hdmi = hdmi;
            }
        }
    }

    /// The display's mode, if it is on.
    pub fn mode(&self) -> Option<&'static glass::mode::Mode> {
        glass::mode::by_config(self.display)
    }

    /// The HDMI pairs' + pins (CK, D0, D1, D2).
    pub fn hdmi_pins(&self) -> [u8; 4] {
        if self.hdmi == [0; 4] {
            glass::hstx::DVI_SOCK
        } else {
            self.hdmi
        }
    }

    /// The I2S audio pins (`[LRC, BCLK, DIN]`), if I2S is enabled.
    pub fn i2s_pins(&self) -> Option<[u8; 3]> {
        (self.i2s != [0; 3]).then_some(self.i2s)
    }

    /// The system name (Linux's hostname).
    pub fn name(&self) -> &[u8] {
        match usize::from(self.name_len).min(NAME_MAX) {
            0 => NAME_DEFAULT,
            n => &self.name[..n],
        }
    }

    /// Whether root has a password.
    pub fn root_set(&self) -> bool {
        self.root != [0; rootpw::HASH_LEN]
    }

    pub fn ssid(&self) -> &[u8] {
        &self.ssid[..usize::from(self.ssid_len).min(32)]
    }
    pub fn pass(&self) -> &[u8] {
        &self.pass[..usize::from(self.pass_len).min(64)]
    }
    /// Whether the Wi-Fi radio should join its configured network.
    pub fn wifi_active(&self) -> bool {
        self.wifi_off == 0 && self.ssid_len > 0
    }
    /// Whether composite USB CDC-ECM Ethernet backs Linux's `eth0`: active in
    /// console mode whenever Wi-Fi is off or unconfigured.
    pub fn usb_net(&self) -> bool {
        self.usb == USB_CONSOLE && !self.wifi_active()
    }

    /// The config in flash, or why there is none.
    pub fn load() -> Result<Config, Missing> {
        let b = |i: usize| -> u8 {
            // SAFETY: flash is mapped (XIP) and not written while this runs.
            unsafe { read_volatile((ADDR as usize + i) as *const u8) }
        };
        let w = |i: usize| u32::from_le_bytes([b(i), b(i + 1), b(i + 2), b(i + 3)]);
        if (0..LEN).step_by(4).all(|i| w(i) == u32::MAX) {
            return Err(Missing::Empty);
        }
        let version = u16::from_le_bytes([b(4), b(5)]);
        let len = usize::from(u16::from_le_bytes([b(6), b(7)]));
        if w(0) == LEGACY_WIFI_MAGIC {
            return Err(Missing::Legacy);
        }
        if w(0) != MAGIC || version != VERSION || len != LEN || crc32((12..LEN).map(b)) != w(8) {
            return Err(Missing::Invalid);
        }
        let mut c = Config {
            cpu: b(12),
            board: b(15),
            countdown: b(13),
            psram_cs: b(14),
            sd: [b(16), b(17), b(18), b(19)],
            wifi: [b(20), b(21), b(22), b(23)],
            ssid: [0; 32],
            ssid_len: b(24),
            pass: [0; 64],
            pass_len: b(25),
            display: b(124),
            usb: b(125),
            wifi_off: b(126),
            hdmi: [b(128), b(129), b(130), b(131)],
            psram_high: b(132),
            qmi: b(133),
            sd_clock: b(134) as i8,
            name: [0; NAME_MAX],
            name_len: b(136),
            root: [0; rootpw::HASH_LEN],
            i2s: [b(I2S), b(I2S + 1), b(I2S + 2)],
        };
        for i in 0..rootpw::HASH_LEN {
            c.root[i] = b(ROOT + i);
        }
        for i in 0..NAME_MAX {
            c.name[i] = b(140 + i);
        }
        for i in 0..32 {
            c.ssid[i] = b(28 + i);
        }
        for i in 0..64 {
            c.pass[i] = b(60 + i);
        }
        c.board_pins();
        if c.check().is_err() {
            return Err(Missing::Invalid);
        }
        Ok(c)
    }

    /// The defaults, with the network tools/wifi.sh stored, if it did.
    pub fn defaults_from_flash() -> Config {
        let mut c = Config::DEFAULT;
        let w = |i: usize| {
            // SAFETY: as in `load`.
            unsafe { read_volatile((ADDR as usize + 4 * i) as *const u32) }
        };
        let (slen, plen) = (w(1) as usize, w(2) as usize);
        if w(0) == LEGACY_WIFI_MAGIC && (1..=32).contains(&slen) && plen <= 64 {
            for i in 0..slen {
                // SAFETY: as in `load`.
                c.ssid[i] = unsafe { read_volatile((ADDR as usize + 12 + i) as *const u8) };
            }
            for i in 0..plen {
                // SAFETY: as in `load`.
                c.pass[i] = unsafe { read_volatile((ADDR as usize + 44 + i) as *const u8) };
            }
            c.ssid_len = slen as u8;
            c.pass_len = plen as u8;
        }
        c
    }

    /// The first `LEN` bytes of the sector for this config (the rest stays
    /// erased).
    #[allow(dead_code)]
    pub fn encode(&self, out: &mut [u8; LEN]) {
        out.fill(0);
        out[0..4].copy_from_slice(&MAGIC.to_le_bytes());
        out[4..6].copy_from_slice(&VERSION.to_le_bytes());
        out[6..8].copy_from_slice(&(LEN as u16).to_le_bytes());
        out[12] = self.cpu;
        out[13] = self.countdown;
        out[14] = self.psram_cs;
        out[15] = self.board;
        out[16..20].copy_from_slice(&self.sd);
        out[20..24].copy_from_slice(&self.wifi);
        out[24] = self.ssid_len;
        out[25] = self.pass_len;
        out[28..60].copy_from_slice(&self.ssid);
        out[60..124].copy_from_slice(&self.pass);
        out[124] = self.display;
        out[125] = self.usb;
        out[126] = self.wifi_off;
        out[128..132].copy_from_slice(&self.hdmi);
        out[132] = self.psram_high;
        out[133] = self.qmi;
        out[134] = self.sd_clock as u8;
        out[136] = self.name_len;
        out[140..140 + NAME_MAX].copy_from_slice(&self.name);
        out[ROOT..ROOT + rootpw::HASH_LEN].copy_from_slice(&self.root);
        out[I2S..I2S + 3].copy_from_slice(&self.i2s);
        let crc = crc32(out[12..LEN].iter().copied());
        out[8..12].copy_from_slice(&crc.to_le_bytes());
    }

    /// Whether this board could run with it; the reason if not.
    pub fn check(&self) -> Result<(), &'static str> {
        if usize::from(self.cpu) >= CPU_PRESETS.len() {
            return Err("unknown CPU speed");
        }
        if usize::from(self.board) >= boards::BOARDS.len() {
            return Err("unknown board");
        }
        if self.countdown > COUNTDOWN_MAX {
            return Err("countdown is more than 60 s");
        }
        if self.psram_cs != CS_AUTO
            && !(pins::CS1_PINS.contains(&self.psram_cs) && pins::exists(self.psram_cs))
        {
            return Err("PSRAM CS must be GP0, GP8, GP19 or GP47");
        }
        let used = self.used_pins();
        for (i, &(p, _)) in used.iter().enumerate() {
            if !pins::exists(p) {
                return Err("a pin this chip doesn't have");
            }
            if used[..i].iter().any(|&(q, _)| q == p) {
                return Err("a pin is used twice");
            }
        }
        self.check_sd()?;
        self.check_pio0()?;
        self.check_i2s()?;
        if usize::from(self.name_len) > NAME_MAX || !name_ok(self.name()) {
            return Err("a system name is 1 to 32 letters, digits and hyphens");
        }
        if self.root_set() && !rootpw::valid(&self.root) {
            return Err("root's password isn't a SHA-256-crypt hash: set it again");
        }
        if self.ssid_len > 32 || self.pass_len > 64 {
            return Err("network name or passphrase too long");
        }
        if self.pass_len != 0 && !(8..=63).contains(&self.pass_len) {
            return Err("a WPA passphrase is 8 to 63 characters");
        }
        if usize::from(self.display) > glass::mode::MODES.len() {
            return Err("unknown display mode");
        }
        if let Some(m) = self.mode()
            && crate::board::preset_for(m.cpu_khz) != Some(self.cpu)
        {
            return Err("the display mode sets the CPU speed: choose the mode again");
        }
        if self.hdmi != [0; 4] {
            glass::hstx::check_pins(self.hdmi)?;
        }
        match self.usb {
            USB_CONSOLE => {}
            USB_KEYBOARD if self.display == 0 => {
                return Err("a USB keyboard needs the HDMI display (it is the console then)");
            }
            USB_KEYBOARD => {}
            _ => return Err("unknown USB port setting"),
        }
        if self.wifi_off > 1 {
            return Err("unknown Wi-Fi on/off setting");
        }
        if self.psram_high > PSRAM_HIGH_POOL {
            return Err("unknown setting for PSRAM past 8 MiB");
        }
        if self.qmi > QMI_REDUCED {
            return Err("unknown flash and PSRAM clock");
        }
        if !(SD_SAFE..=SD_SUPER).contains(&self.sd_clock) {
            return Err("unknown SD card clock");
        }
        Ok(())
    }

    /// The I2S audio pins on their own: off (all zero), or three distinct pins
    /// the chip has within one 32-GPIO PIO window (GP0-31 or GP16-47).
    pub fn check_i2s(&self) -> Result<(), &'static str> {
        let Some(i2s) = self.i2s_pins() else {
            return Ok(());
        };
        if !i2s.iter().all(|&p| pins::exists(p)) {
            return Err("an I2S pin this chip doesn't have");
        }
        if i2s.iter().enumerate().any(|(i, p)| i2s[..i].contains(p)) {
            return Err("an I2S pin is used twice");
        }
        let base = i2s_pio_base(i2s);
        if i2s.iter().any(|&p| p < base) {
            return Err("I2S LRC, BCLK and DIN must all be in GP0-31 or all in GP16-47");
        }
        Ok(())
    }

    /// The SD card's pins on their own: four different pins the chip has.
    /// Any four do: off an SPI block's order (`sd_spi`) the card runs on
    /// PIO0, whose window `check_pio0` checks.
    pub fn check_sd(&self) -> Result<(), &'static str> {
        if !self.sd.iter().all(|&p| pins::exists(p)) {
            return Err("an SD pin this chip doesn't have");
        }
        if self
            .sd
            .iter()
            .enumerate()
            .any(|(i, p)| self.sd[..i].contains(p))
        {
            return Err("an SD pin is used twice");
        }
        Ok(())
    }

    /// The pins PIO0 drives: the radio's DIO and CLK, and the SD card's
    /// MISO, SCK and MOSI when the card runs on PIO0 (its CS is a GPIO).
    fn pio0_pins(&self) -> impl Iterator<Item = u8> {
        let [miso, _, sck, mosi] = self.sd;
        let sd = sd_spi(self.sd).is_none();
        [self.wifi[WL_DIO], self.wifi[WL_CLK]]
            .into_iter()
            .chain([miso, sck, mosi].into_iter().filter(move |_| sd))
    }

    /// The 32 GPIOs PIO0 sees (its GPIOBASE): GP0-31 (0), or GP16-47 (16)
    /// when one of its pins is past GP31.
    pub fn pio0_base(&self) -> u8 {
        if self.pio0_pins().any(|p| p >= 32) {
            16
        } else {
            0
        }
    }

    /// PIO0's pins all in one window of 32 GPIOs (`pio0_base`).
    pub fn check_pio0(&self) -> Result<(), &'static str> {
        let base = self.pio0_base();
        if self.pio0_pins().any(|p| p < base) {
            return Err(if sd_spi(self.sd).is_none() {
                "Wi-Fi DIO and CLK and the SD card's MISO, SCK and MOSI (on PIO0) must all be in GP0-31 or all in GP16-47"
            } else {
                "Wi-Fi DIO and CLK must both be in GP0-31 or in GP16-47"
            });
        }
        Ok(())
    }

    /// Every pin core 1 keeps, with its name for Linux (gpio-line-names).
    /// The PSRAM's is there unless it is still to be found.
    pub fn used_pins(&self) -> heapless_pins::List {
        let mut l = heapless_pins::List::new();
        if self.psram_cs != CS_AUTO {
            l.push(self.psram_cs, "PSRAM_CS");
        }
        for (p, n) in self
            .sd
            .iter()
            .zip(["SD_MISO", "SD_CS", "SD_SCK", "SD_MOSI"])
        {
            l.push(*p, n);
        }
        for (p, n) in self.wifi.iter().zip(["WL_ON", "WL_D", "WL_CS", "WL_CLK"]) {
            l.push(*p, n);
        }
        for &(p, n) in self.board().power {
            l.push(p, n);
        }
        if self.display != 0 {
            let names = [
                ["HDMI_CK+", "HDMI_CK-"],
                ["HDMI_D0+", "HDMI_D0-"],
                ["HDMI_D1+", "HDMI_D1-"],
                ["HDMI_D2+", "HDMI_D2-"],
            ];
            for (p, [np, nn]) in self.hdmi_pins().into_iter().zip(names) {
                l.push(p, np);
                l.push(glass::hstx::partner(p), nn);
            }
        }
        if let Some(i2s) = self.i2s_pins() {
            for (p, n) in i2s.iter().zip(["I2S_LRC", "I2S_BCLK", "I2S_DIN"]) {
                l.push(*p, n);
            }
        }
        l
    }
}

/// A short fixed list of (pin, name), without an allocator.
pub mod heapless_pins {
    pub struct List {
        items: [(u8, &'static str); 24],
        len: usize,
    }
    impl List {
        pub const fn new() -> Self {
            List {
                items: [(0, ""); 24],
                len: 0,
            }
        }
        pub fn push(&mut self, p: u8, n: &'static str) {
            if self.len < self.items.len() {
                self.items[self.len] = (p, n);
                self.len += 1;
            }
        }
        pub fn name(&self, p: u8) -> Option<&'static str> {
            self.iter().find(|&&(q, _)| q == p).map(|&(_, n)| n)
        }
    }
    impl core::ops::Deref for List {
        type Target = [(u8, &'static str)];
        fn deref(&self) -> &Self::Target {
            &self.items[..self.len]
        }
    }
}

/// CRC-32 (IEEE 802.3, reflected, as zlib's crc32), bit by bit.
pub fn crc32(bytes: impl Iterator<Item = u8>) -> u32 {
    let mut crc = u32::MAX;
    for b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}
