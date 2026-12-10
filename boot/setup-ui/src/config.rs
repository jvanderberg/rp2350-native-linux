// SPDX-License-Identifier: MIT
//! Board configuration binary format (byte-for-byte compatible with boot/src/config.rs).

use crate::boards;
use crate::cpu::{CPU_PRESETS, preset_for, sd_level_hz};
use crate::pins::{self, SpiRole};

pub const ADDR: u32 = 0x103F_F000;
const MAGIC: u32 = u32::from_le_bytes(*b"RPCF");
const VERSION: u16 = 1;
pub const LEN: usize = 1024;
const LEGACY_WIFI_MAGIC: u32 = u32::from_le_bytes(*b"WIFI");

pub const CS_AUTO: u8 = 0xff;
pub const COUNTDOWN_MAX: u8 = 60;

pub const USB_CONSOLE: u8 = 0;
pub const USB_KEYBOARD: u8 = 1;

pub const NAME_DEFAULT: &[u8] = b"rp2350";
pub const NAME_MAX: usize = 32;
const ROOT: usize = 172;
const I2S: usize = 236;

pub const QMI_FULL: u8 = 0;
pub const QMI_REDUCED: u8 = 1;

pub const SD_SAFE: i8 = -2;
pub const SD_SLOW: i8 = -1;
pub const SD_NORMAL: i8 = 0;
pub const SD_FAST: i8 = 1;
pub const SD_SUPER: i8 = 2;
pub const SD_CLOCK_NAMES: [&str; 5] = ["Safe", "Slow", "Normal", "Fast", "Super"];

pub const PSRAM_HIGH_OFF: u8 = 0;
pub const PSRAM_HIGH_POOL: u8 = 1;

pub const SD_MISO: usize = 0;
pub const WL_DIO: usize = 1;
pub const WL_CLK: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Config {
    pub cpu: u8,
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
    /// 0: off; else `glass::mode::MODES` index + 1.
    pub display: u8,
    pub usb: u8,
    /// 0: Wi-Fi enabled when SSID is set; 1: Wi-Fi disabled (USB Ethernet in console mode).
    pub wifi_off: u8,
    /// + pins of CK, D0, D1, D2; all 0 = DVI Sock.
    pub hdmi: [u8; 4],
    pub psram_high: u8,
    pub qmi: u8,
    pub sd_clock: i8,
    pub name: [u8; NAME_MAX],
    pub name_len: u8,
    pub root: [u8; rootpw::HASH_LEN],
    /// LRC, BCLK, DIN; all 0 = off.
    pub i2s: [u8; 3],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Missing {
    Empty,
    Legacy,
    Invalid,
}

pub fn name_ok(n: &[u8]) -> bool {
    (1..=NAME_MAX).contains(&n.len())
        && n.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'-')
        && n[0] != b'-'
        && n[n.len() - 1] != b'-'
}

pub fn sd_spi(sd: [u8; 4]) -> Option<u8> {
    let [miso, _, sck, mosi] = sd;
    (pins::spi_role(miso) == SpiRole::Rx
        && pins::spi_role(sck) == SpiRole::Sck
        && pins::spi_role(mosi) == SpiRole::Tx
        && pins::spi_block(miso) == pins::spi_block(sck)
        && pins::spi_block(mosi) == pins::spi_block(sck))
    .then(|| pins::spi_block(sck))
}

pub fn i2s_pio_base(i2s: [u8; 3]) -> u8 {
    if i2s.iter().any(|&p| p >= 32) { 16 } else { 0 }
}

impl Config {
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

    pub fn qmi_max_hz(&self) -> u32 {
        if self.qmi == QMI_REDUCED {
            88_000_000
        } else {
            116_000_000
        }
    }

    pub fn sd_hz(&self, sys_hz: u32) -> u32 {
        sd_level_hz(self.sd_clock, sd_spi(self.sd).is_some(), sys_hz)
    }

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

    pub fn board_fixed(&self) -> bool {
        self.board != boards::GENERIC
    }

    pub fn apply_board_pins(&mut self) {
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

    pub fn mode(&self) -> Option<&'static glass::mode::Mode> {
        glass::mode::by_config(self.display)
    }

    pub fn hdmi_pins(&self) -> [u8; 4] {
        if self.hdmi == [0; 4] {
            glass::hstx::DVI_SOCK
        } else {
            self.hdmi
        }
    }

    pub fn i2s_pins(&self) -> Option<[u8; 3]> {
        (self.i2s != [0; 3]).then_some(self.i2s)
    }

    pub fn name(&self) -> &[u8] {
        match usize::from(self.name_len).min(NAME_MAX) {
            0 => NAME_DEFAULT,
            n => &self.name[..n],
        }
    }

    pub fn root_set(&self) -> bool {
        self.root != [0; rootpw::HASH_LEN]
    }

    pub fn ssid(&self) -> &[u8] {
        &self.ssid[..usize::from(self.ssid_len).min(32)]
    }

    pub fn pass(&self) -> &[u8] {
        &self.pass[..usize::from(self.pass_len).min(64)]
    }

    pub fn wifi_active(&self) -> bool {
        self.wifi_off == 0 && self.ssid_len > 0
    }

    pub fn usb_net(&self) -> bool {
        self.usb == USB_CONSOLE && !self.wifi_active()
    }

    /// Decode a 1024-byte config image.
    pub fn decode(raw: &[u8], gpio_count: u8) -> Result<Config, Missing> {
        if raw.len() < LEN {
            return Err(Missing::Invalid);
        }
        let w = |i: usize| u32::from_le_bytes([raw[i], raw[i + 1], raw[i + 2], raw[i + 3]]);
        if (0..LEN).step_by(4).all(|i| w(i) == u32::MAX) {
            return Err(Missing::Empty);
        }
        if w(0) == LEGACY_WIFI_MAGIC {
            return Err(Missing::Legacy);
        }
        let version = u16::from_le_bytes([raw[4], raw[5]]);
        let len = usize::from(u16::from_le_bytes([raw[6], raw[7]]));
        if w(0) != MAGIC
            || version != VERSION
            || len != LEN
            || crc32(raw[12..LEN].iter().copied()) != w(8)
        {
            return Err(Missing::Invalid);
        }
        let mut c = Config {
            cpu: raw[12],
            board: raw[15],
            countdown: raw[13],
            psram_cs: raw[14],
            sd: [raw[16], raw[17], raw[18], raw[19]],
            wifi: [raw[20], raw[21], raw[22], raw[23]],
            ssid: [0; 32],
            ssid_len: raw[24],
            pass: [0; 64],
            pass_len: raw[25],
            display: raw[124],
            usb: raw[125],
            wifi_off: raw[126],
            hdmi: [raw[128], raw[129], raw[130], raw[131]],
            psram_high: raw[132],
            qmi: raw[133],
            sd_clock: raw[134] as i8,
            name: [0; NAME_MAX],
            name_len: raw[136],
            root: [0; rootpw::HASH_LEN],
            i2s: [raw[I2S], raw[I2S + 1], raw[I2S + 2]],
        };
        c.root.copy_from_slice(&raw[ROOT..ROOT + rootpw::HASH_LEN]);
        c.name.copy_from_slice(&raw[140..140 + NAME_MAX]);
        c.ssid.copy_from_slice(&raw[28..60]);
        c.pass.copy_from_slice(&raw[60..124]);
        c.apply_board_pins();
        if c.check(gpio_count).is_err() {
            return Err(Missing::Invalid);
        }
        Ok(c)
    }

    /// Extract defaults + legacy `tools/wifi.sh` SSID/passphrase if present.
    pub fn defaults_from_legacy(raw: &[u8]) -> Config {
        let mut c = Config::DEFAULT;
        if raw.len() < 108 {
            return c;
        }
        let w = |i: usize| {
            u32::from_le_bytes([raw[4 * i], raw[4 * i + 1], raw[4 * i + 2], raw[4 * i + 3]])
        };
        let (slen, plen) = (w(1) as usize, w(2) as usize);
        if w(0) == LEGACY_WIFI_MAGIC && (1..=32).contains(&slen) && plen <= 64 {
            c.ssid[..slen].copy_from_slice(&raw[12..12 + slen]);
            c.pass[..plen].copy_from_slice(&raw[44..44 + plen]);
            c.ssid_len = slen as u8;
            c.pass_len = plen as u8;
        }
        c
    }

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

    pub fn check(&self, gpio_count: u8) -> Result<(), &'static str> {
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
            && !(pins::CS1_PINS.contains(&self.psram_cs) && pins::exists(self.psram_cs, gpio_count))
        {
            return Err("PSRAM CS must be GP0, GP8, GP19 or GP47");
        }
        let used = self.used_pins();
        for (i, &(p, _)) in used.iter().enumerate() {
            if !pins::exists(p, gpio_count) {
                return Err("a pin this chip doesn't have");
            }
            if used[..i].iter().any(|&(q, _)| q == p) {
                return Err("a pin is used twice");
            }
        }
        self.check_sd(gpio_count)?;
        self.check_pio0()?;
        self.check_i2s(gpio_count)?;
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
            && preset_for(m.cpu_khz) != Some(self.cpu)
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

    pub fn check_i2s(&self, gpio_count: u8) -> Result<(), &'static str> {
        let Some(i2s) = self.i2s_pins() else {
            return Ok(());
        };
        if !i2s.iter().all(|&p| pins::exists(p, gpio_count)) {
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

    pub fn check_sd(&self, gpio_count: u8) -> Result<(), &'static str> {
        if !self.sd.iter().all(|&p| pins::exists(p, gpio_count)) {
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

    fn pio0_pins(&self) -> impl Iterator<Item = u8> {
        let [miso, _, sck, mosi] = self.sd;
        let sd = sd_spi(self.sd).is_none();
        [self.wifi[WL_DIO], self.wifi[WL_CLK]]
            .into_iter()
            .chain([miso, sck, mosi].into_iter().filter(move |_| sd))
    }

    pub fn pio0_base(&self) -> u8 {
        if self.pio0_pins().any(|p| p >= 32) {
            16
        } else {
            0
        }
    }

    pub fn check_pio0(&self) -> Result<(), &'static str> {
        let base = self.pio0_base();
        if self.pio0_pins().any(|p| p < base) {
            return Err(if sd_spi(self.sd).is_none() {
                "Wi-Fi DIO/CLK and SD MISO/SCK/MOSI (PIO0) must all be in GP0-31 or GP16-47"
            } else {
                "Wi-Fi DIO and CLK must both be in GP0-31 or both in GP16-47"
            });
        }
        Ok(())
    }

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

    /// Find the first duplicate pin conflict for diagnostic display.
    pub fn first_pin_conflict(&self) -> Option<(u8, &'static str, &'static str)> {
        let used = self.used_pins();
        for (i, &(p, n2)) in used.iter().enumerate() {
            if let Some(&(_, n1)) = used[..i].iter().find(|&&(q, _)| q == p) {
                return Some((p, n1, n2));
            }
        }
        None
    }
}

pub mod heapless_pins {
    pub struct List {
        items: [(u8, &'static str); 24],
        len: usize,
    }
    impl Default for List {
        fn default() -> Self {
            Self::new()
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_encode_decode() {
        let mut c = Config::for_board(2);
        c.cpu = 5;
        c.display = 1;
        c.psram_high = PSRAM_HIGH_POOL;
        c.wifi_off = 1;
        c.ssid[..4].copy_from_slice(b"home");
        c.ssid_len = 4;
        c.pass[..8].copy_from_slice(b"12345678");
        c.pass_len = 8;
        c.name[..6].copy_from_slice(b"rp2350");
        c.name_len = 6;
        c.i2s = [26, 27, 28];

        let mut buf = [0u8; LEN];
        c.encode(&mut buf);
        let d = Config::decode(&buf, 48).expect("valid decode");
        assert!(d == c);
    }

    #[test]
    fn empty_and_bad_crc() {
        let blank = [0xffu8; LEN];
        assert_eq!(Config::decode(&blank, 48).err(), Some(Missing::Empty));

        let mut buf = [0u8; LEN];
        Config::DEFAULT.encode(&mut buf);
        buf[50] ^= 1;
        assert_eq!(Config::decode(&buf, 48).err(), Some(Missing::Invalid));
    }
}
