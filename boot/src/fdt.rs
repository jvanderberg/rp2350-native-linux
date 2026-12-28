//! The device tree Linux gets: the one in flash (`main::DTB`, built by
//! build.sh from rp2350.dts and rp2350-pins.dtsi), copied with this
//! board's config applied to the top `RESERVE` bytes of the PSRAM, which
//! the memory node then leaves out, so Linux never reuses them.
//!
//! What changes (only properties the tree already has, so the strings block
//! is copied as it is):
//! - every `clock-frequency` (clk_sys and clk_peri, which are equal): the
//!   CPU speed;
//! - the memory node's `reg`: the PSRAM's size, at most 8 MiB;
//! - `/chosen/rp2350,psram-high`: the PSRAM past those 8 MiB (device
//!   offset, size; `<0 0>` in the source), which Linux's ATRANS driver
//!   takes as its high pool;
//! - the GPIO controller's `gpio-reserved-ranges` and `gpio-line-names`:
//!   core 1's pins, the fixed pins of the Linux peripherals that stay on,
//!   and on an RP2350A the pins it doesn't have;
//! - on an RP2350A, the chip in the root's `model`;
//! - `status = "disabled"` on a Linux peripheral whose pins (or SPI block)
//!   core 1 has (`LINUX_PERIPHERALS`), and on the ADC of an RP2350A, whose
//!   ADC is on other pins.
//! - With the HDMI display on (`Want`): `status = "okay"` on the display
//!   node (and on the keyboard node if the USB port takes keyboards), the
//!   `sram-text` MTD without the display area (`glass::area`, 172 KiB up
//!   to the I/O area): its `reg` only what is below the area, at least
//!   `SRAM_TEXT_MIN` (it stays, so the MTDs keep their numbers: the root is
//!   mtdblock1), and the consoles in `/chosen/bootargs`: the display
//!   (`tty0`) as well as the USB console (`ttyRC0`), the one Linux's
//!   /dev/console is last: the display if the USB port takes keyboards. A
//!   kernel that leaves less than that much SRAM is no display.
//!
//! - `/chosen/bootargs` ends with `hostname=` and the system name (the
//!   config's), which the kernel takes as its hostname before init runs.
//! - `/chosen/rp2350,root-hash`: root's password hash (`rootpw`), or ""
//!   for none. The kernel takes it out of the tree, so only root can read
//!   it (`/proc/rp2350/root_hash`, linux/mach-rp2350/board.c), and
//!   overlay-init puts it in /etc/shadow.
//! - `/chosen/rp2350,i2s-pins`: I2S audio pins (`<LRC BCLK DIN>`), or `<0 0 0>`
//!   when off.
//!
//! `/chosen/rp2350,boot-watchdog` says the kernel feeds the watchdog the
//! stub starts (linux/mach-rp2350/board.c); `Patched::watchdog` reports it.

use crate::boards::Board;
use crate::config::Config;
use crate::pins;
use core::ptr::read_volatile;
use glass::area;

const FDT_MAGIC: u32 = 0xd00d_feed;
const FDT_BEGIN_NODE: u32 = 1;
const FDT_END_NODE: u32 = 2;
const FDT_PROP: u32 = 3;
const FDT_NOP: u32 = 4;
const FDT_END: u32 = 9;
const HEADER: usize = 40;

/// PSRAM kept for the tree at the top of the kernel's RAM.
pub const RESERVE: u32 = 16 * 1024;

/// A Linux peripheral (rp2350-pins.dtsi): its node, its pins (the
/// board's, `boards::Board`) and their names. `spi0` is also off if the SD
/// card uses SPI0.
struct LinuxPeripheral {
    node: &'static str,
    /// (pin, name, reserved): the chip select of SPI0 is a GPIO Linux's
    /// SPI driver takes through gpiolib, so it isn't reserved
    pins: [(u8, &'static str, bool); 8],
    n: usize,
    spi0: bool,
    /// Its pins are channels, each of which can be left out
    /// (`raspberrypi,channels`) rather than the whole peripheral.
    channels: bool,
}

const I2C0_NODE: &[u8] = b"i2c@40090000";
const I2C1_NODE: &[u8] = b"i2c@40098000";
const SPI0_NODE: &[u8] = b"spi@40080000";
const ADC_NODE: &[u8] = b"adc@400a0000";
/// The index of the ADC in `linux_peripherals`.
const ADC: usize = 3;

/// The Linux peripherals on board `b`'s pins.
fn linux_peripherals(b: &Board) -> [LinuxPeripheral; 4] {
    let none = (0, "", false);
    let [sda0, scl0] = b.i2c0;
    let [sda, scl] = b.i2c1;
    let [rx, cs, sck, tx] = b.spi0;
    [
        LinuxPeripheral {
            node: "i2c@40090000",
            pins: [
                (sda0, "I2C0_SDA", true),
                (scl0, "I2C0_SCL", true),
                none,
                none,
                none,
                none,
                none,
                none,
            ],
            n: 2,
            spi0: false,
            channels: false,
        },
        LinuxPeripheral {
            node: "i2c@40098000",
            pins: [
                (sda, "I2C1_SDA", true),
                (scl, "I2C1_SCL", true),
                none,
                none,
                none,
                none,
                none,
                none,
            ],
            n: 2,
            spi0: false,
            channels: false,
        },
        LinuxPeripheral {
            node: "spi@40080000",
            pins: [
                (rx, "SPI0_RX", true),
                (cs, "SPI0_CS", false),
                (sck, "SPI0_SCK", true),
                (tx, "SPI0_TX", true),
                none,
                none,
                none,
                none,
            ],
            n: 4,
            spi0: true,
            channels: false,
        },
        LinuxPeripheral {
            node: "adc@400a0000",
            pins: [
                (40, "ADC0", true),
                (41, "ADC1", true),
                (42, "ADC2", true),
                (43, "ADC3", true),
                (44, "ADC4", true),
                (45, "ADC5", true),
                (46, "ADC6", true),
                (47, "ADC7", true),
            ],
            n: 8,
            spi0: false,
            channels: true,
        },
    ]
}

impl LinuxPeripheral {
    fn pins(&self) -> &[(u8, &'static str, bool)] {
        &self.pins[..self.n]
    }
}

pub struct Patched {
    /// Where the tree is (the copy, or the one in flash if it couldn't be made).
    pub addr: u32,
    /// The kernel feeds the boot watchdog.
    pub watchdog: bool,
    /// Linux peripherals turned off, as a bit per `LINUX_PERIPHERALS` entry.
    pub disabled: u8,
    /// The display (and the keyboards) are Linux's: the tree has them.
    pub display: bool,
    pub keyboard: bool,
    /// The I2S sound engine is Linux's: the tree has `sound@20068300` and
    /// `pio@50400000` was disabled for core 1.
    pub sound: bool,
    /// The tree has `/chosen/rp2350,root-hash`, so root's password reaches Linux.
    pub root_hash: bool,
}

/// What the stub wants Linux to have of the display and audio.
#[derive(Clone, Copy)]
pub struct Want {
    /// The display runs (its mode matches the CPU speed).
    pub display: bool,
    /// The USB port takes keyboards (only with the display).
    pub keyboard: bool,
    /// I2S audio pins are configured (core 1 runs PIO2 for `/dev/sound`).
    pub sound: bool,
}

const DISPLAY_NODE: &[u8] = b"display@2003d000";
const KEYBOARD_NODE: &[u8] = b"keyboard@20068140";
const SOUND_NODE: &[u8] = b"sound@20068300";
const PIO2_NODE: &[u8] = b"pio@50400000";
const SRAM_TEXT_NODE: &[u8] = b"sram-text@0";
/// What `sram-text` keeps at least, with the display area out of it: the
/// MTD has to stay (the kernel's root is mtdblock1).
const SRAM_TEXT_MIN: u32 = 4096;
/// The console the tree's bootargs have, and what it becomes.
const CONSOLE: &[u8] = b"console=ttyRC0";
const CONSOLES_DISPLAY: &[u8] = b"console=tty0 console=ttyRC0";
const CONSOLES_KEYBOARD: &[u8] = b"console=ttyRC0 console=tty0";

/// What Linux is told about each GPIO.
struct PinPlan {
    reserved: [bool; 48],
    names: [&'static str; 48],
}

const GP_NAMES: [&str; 48] = [
    "GP0", "GP1", "GP2", "GP3", "GP4", "GP5", "GP6", "GP7", "GP8", "GP9", "GP10", "GP11", "GP12",
    "GP13", "GP14", "GP15", "GP16", "GP17", "GP18", "GP19", "GP20", "GP21", "GP22", "GP23", "GP24",
    "GP25", "GP26", "GP27", "GP28", "GP29", "GP30", "GP31", "GP32", "GP33", "GP34", "GP35", "GP36",
    "GP37", "GP38", "GP39", "GP40", "GP41", "GP42", "GP43", "GP44", "GP45", "GP46", "GP47",
];

/// Which Linux peripherals go off, the ADC's channels Linux gets (a bit
/// per pin from GP40), and the pins' reservations and names. `channels`:
/// the tree has the ADC's `raspberrypi,channels` (else a channel core 1
/// has turns the whole ADC off, as a kernel that predates it needs).
fn plan(c: &Config, psram_cs: u8, channels: bool) -> (u8, u8, PinPlan) {
    let n = pins::count();
    let mut core1 = c.used_pins();
    if c.psram_cs == crate::config::CS_AUTO {
        core1.push(psram_cs, "PSRAM_CS");
    }
    let lp = linux_peripherals(c.board());
    let sd_spi0 = crate::config::sd_spi(c.sd) == Some(0);
    let taken = |q: u8| core1.name(q).is_some() || q >= n;
    let mut disabled = 0u8;
    let mut adc_mask = 0u8;
    for (i, p) in lp.iter().enumerate() {
        let free = p.pins().iter().filter(|&&(q, _, _)| !taken(q)).count();
        let clash = if p.channels && channels {
            free == 0
        } else {
            free < p.n
        } || (p.spi0 && sd_spi0);
        if clash {
            disabled |= 1 << i;
        }
    }
    let mut pp = PinPlan {
        reserved: [false; 48],
        names: GP_NAMES,
    };
    for (i, p) in lp.iter().enumerate() {
        if disabled & 1 << i == 0 {
            for (k, &(q, name, res)) in p.pins().iter().enumerate() {
                if taken(q) {
                    continue;
                }
                if i == ADC {
                    adc_mask |= 1 << k;
                }
                pp.reserved[q as usize] = res;
                pp.names[q as usize] = name;
            }
        }
    }
    for &(q, name) in c.board().names {
        if q < n {
            pp.names[q as usize] = name;
        }
    }
    for &(q, name) in core1.iter() {
        pp.reserved[q as usize] = true;
        pp.names[q as usize] = name;
    }
    for q in n..48 {
        pp.reserved[q as usize] = true;
        pp.names[q as usize] = "NC";
    }
    (disabled, adc_mask, pp)
}

/// The big-endian word at `at`, if `b` has it.
fn be(b: &[u8], at: usize) -> Option<u32> {
    let w = sub(b, at, 4)?;
    Some(u32::from_be_bytes([w[0], w[1], w[2], w[3]]))
}

/// `len` bytes of `b` from `at`, if `b` has them.
fn sub(b: &[u8], at: usize, len: usize) -> Option<&[u8]> {
    b.get(at..at.checked_add(len)?)
}

/// Copies the tree at `dtb` with the config applied (see the module docs)
/// to the top `RESERVE` bytes of the kernel's RAM (`ram` bytes at
/// 0x11400000, mapped and writable). Falls back to the tree in flash,
/// unchanged, if it isn't one or the copy would not fit.
pub fn patch(
    dtb: u32,
    c: &Config,
    psram_cs: u8,
    ram: u32,
    high: u32,
    sys_hz: u32,
    want: Want,
) -> Patched {
    let mem_size = ram - RESERVE;
    let dest = 0x1140_0000 + mem_size;
    let fallback = Patched {
        addr: dtb,
        watchdog: false,
        disabled: 0,
        display: false,
        keyboard: false,
        sound: false,
        root_hash: false,
    };
    // SAFETY: the tree in flash (XIP), read only; its size from its header.
    let rd = |at: usize| unsafe { u32::from_be(read_volatile((dtb as usize + at) as *const u32)) };
    if rd(0) != FDT_MAGIC {
        return fallback;
    }
    let total = rd(4) as usize;
    if !(HEADER..=64 * 1024).contains(&total) {
        return fallback;
    }
    // SAFETY: as above, `total` bytes.
    let src = unsafe { core::slice::from_raw_parts(dtb as *const u8, total) };
    // SAFETY: the top of the kernel's RAM (PSRAM, mapped by ATRANS5/6),
    // which nothing else uses; Linux is told it isn't RAM.
    let out = unsafe { core::slice::from_raw_parts_mut(dest as *mut u8, RESERVE as usize) };
    let high = (high != 0).then_some((ram, high));
    match build(src, out, c, psram_cs, mem_size, high, sys_hz, want) {
        Some(b) => Patched {
            addr: dest,
            watchdog: b.watchdog,
            disabled: b.disabled,
            display: b.display,
            keyboard: b.keyboard,
            sound: b.sound,
            root_hash: b.root_hash,
        },
        None => fallback,
    }
}

pub struct Built {
    pub watchdog: bool,
    pub disabled: u8,
    pub display: bool,
    pub keyboard: bool,
    pub sound: bool,
    pub root_hash: bool,
}

/// The value of property `name` of the node named `node` (at any depth).
fn find_prop<'a>(
    src: &'a [u8],
    off_struct: usize,
    size_struct: usize,
    strings: &[u8],
    node: &[u8],
    name: &[u8],
) -> Option<&'a [u8]> {
    let name_at = |off: usize| -> &[u8] {
        let s = strings.get(off..).unwrap_or(b"");
        &s[..s.iter().position(|&b| b == 0).unwrap_or(s.len())]
    };
    let end = off_struct + size_struct;
    let mut i = off_struct;
    let mut cur: &[u8] = b"";
    while i < end {
        match be(src, i)? {
            FDT_BEGIN_NODE => {
                let s = src.get(i + 4..end)?;
                let n = s.iter().position(|&b| b == 0)?;
                cur = &s[..n];
                i += 4 + (n + 1).next_multiple_of(4);
            }
            FDT_PROP => {
                let vlen = be(src, i + 4)? as usize;
                let value = sub(src, i + 12, vlen)?;
                if cur == node && name_at(be(src, i + 8)? as usize) == name {
                    return Some(value);
                }
                i += 12 + vlen.next_multiple_of(4);
            }
            // a node's end: its properties are all before its children
            FDT_END_NODE => {
                cur = b"";
                i += 4;
            }
            FDT_NOP => i += 4,
            _ => return None,
        }
    }
    None
}

/// `sram-text`'s reg with the display area out of its top, if it has room.
fn sram_text_less_display(reg: &[u8]) -> Option<(u32, u32)> {
    if reg.len() != 8 {
        return None;
    }
    let base = u32::from_be_bytes([reg[0], reg[1], reg[2], reg[3]]);
    let size = u32::from_be_bytes([reg[4], reg[5], reg[6], reg[7]]);
    (base.checked_add(size)? == area::BASE + area::SIZE && size >= area::SIZE + SRAM_TEXT_MIN)
        .then_some((base, size - area::SIZE))
}

/// The rewrite itself: `src` (a whole tree) into `out`. Returns whether
/// /chosen asks for the boot watchdog, what was disabled, whether the
/// display is in and whether /chosen has the root hash placeholder, or None if `src` isn't a tree this understands or `out`
/// is too small.
/// `high`: PSRAM past the kernel's RAM (device offset, size), if any.
#[allow(clippy::too_many_arguments)]
pub fn build(
    src: &[u8],
    out: &mut [u8],
    c: &Config,
    psram_cs: u8,
    mem_size: u32,
    high: Option<(u32, u32)>,
    sys_hz: u32,
    want: Want,
) -> Option<Built> {
    // every offset and size is checked: a bad tree is None (the stub then
    // passes the one in flash as it is), never a panic
    if be(src, 0)? != FDT_MAGIC {
        return None;
    }
    let field = |at: usize| be(src, at).map(|v| v as usize);
    let (off_struct, off_strings, off_rsv) = (field(8)?, field(12)?, field(16)?);
    let (size_strings, size_struct) = (field(32)?, field(36)?);
    let header = sub(src, 0, HEADER)?;
    let strings = sub(src, off_strings, size_strings)?;
    sub(src, off_struct, size_struct)?;
    let name_at = |off: usize| -> &[u8] {
        let s = strings.get(off..).unwrap_or(b"");
        &s[..s.iter().position(|&b| b == 0).unwrap_or(s.len())]
    };
    let channels = find_prop(
        src,
        off_struct,
        size_struct,
        strings,
        ADC_NODE,
        b"raspberrypi,channels",
    )
    .is_some_and(|v| v.len() == 4);
    let (disabled, adc_mask, pp) = plan(c, psram_cs, channels);
    let lp = linux_peripherals(c.board());
    let board = c.board();
    // the display: its node and room for its area in sram-text
    let has_node = find_prop(
        src,
        off_struct,
        size_struct,
        strings,
        DISPLAY_NODE,
        b"status",
    )
    .is_some();
    let sram_text = if want.display && has_node {
        find_prop(
            src,
            off_struct,
            size_struct,
            strings,
            SRAM_TEXT_NODE,
            b"reg",
        )
        .and_then(sram_text_less_display)
    } else {
        None
    };
    let display = sram_text.is_some();
    let keyboard = display
        && want.keyboard
        && find_prop(
            src,
            off_struct,
            size_struct,
            strings,
            KEYBOARD_NODE,
            b"status",
        )
        .is_some();
    let sound = want.sound
        && find_prop(src, off_struct, size_struct, strings, SOUND_NODE, b"status").is_some()
        && find_prop(src, off_struct, size_struct, strings, PIO2_NODE, b"status").is_some();

    let mut w = Writer {
        buf: out,
        len: 0,
        ok: true,
    };
    w.bytes(header);
    // the memory reservation block, up to and including its terminator
    let rsv_out = w.len;
    let mut r = off_rsv;
    loop {
        let e = sub(src, r, 16)?;
        w.bytes(e);
        r += 16;
        if e.iter().all(|&b| b == 0) {
            break;
        }
    }
    let struct_out = w.len;
    let mut watchdog = false;
    let mut root_hash = false;
    let mut stack: [&[u8]; 8] = [b""; 8];
    let mut depth = 0usize;
    let mut i = off_struct;
    let end = off_struct + size_struct;
    while i < end {
        let tok = be(src, i)?;
        match tok {
            FDT_BEGIN_NODE => {
                let s = src.get(i + 4..end)?;
                let n = s.iter().position(|&b| b == 0)?;
                let len = 4 + (n + 1).next_multiple_of(4);
                w.bytes(sub(src, i, len)?);
                if depth < stack.len() {
                    stack[depth] = &s[..n];
                }
                depth += 1;
                i += len;
            }
            FDT_END_NODE => {
                w.bytes(sub(src, i, 4)?);
                depth = depth.saturating_sub(1);
                i += 4;
            }
            FDT_PROP => {
                let vlen = be(src, i + 4)? as usize;
                let nameoff = be(src, i + 8)?;
                let value = sub(src, i + 12, vlen)?;
                let node = if depth > 0 && depth <= stack.len() {
                    stack[depth - 1]
                } else {
                    b""
                };
                let name = name_at(nameoff as usize);
                if node == b"chosen" && name == b"rp2350,boot-watchdog" {
                    watchdog = true;
                }
                if node == b"chosen" && name == b"rp2350,root-hash" {
                    root_hash = true;
                }
                let mut prop = |v: &mut dyn FnMut(&mut Writer)| {
                    w.u32(FDT_PROP);
                    let at = w.len;
                    w.u32(0);
                    w.u32(nameoff);
                    let start = w.len;
                    v(&mut w);
                    let n = w.len - start;
                    w.set_u32(at, n as u32);
                    w.pad4();
                };
                match (node, name) {
                    (_, b"clock-frequency") if vlen == 4 => prop(&mut |w| w.u32(sys_hz)),
                    (b"memory@11400000", b"reg") if vlen == 8 => prop(&mut |w| {
                        w.u32(0x1140_0000);
                        w.u32(mem_size);
                    }),
                    (b"chosen", b"rp2350,psram-high")
                        if vlen == 8
                            && let Some((off, size)) = high =>
                    {
                        prop(&mut |w| {
                            w.u32(off);
                            w.u32(size);
                        })
                    }
                    (b"gpio@40028000", b"gpio-reserved-ranges") => prop(&mut |w| {
                        let mut p = 0;
                        while p < 48 {
                            if pp.reserved[p] {
                                let s = p;
                                while p < 48 && pp.reserved[p] {
                                    p += 1;
                                }
                                w.u32(s as u32);
                                w.u32((p - s) as u32);
                            } else {
                                p += 1;
                            }
                        }
                    }),
                    (b"gpio@40028000", b"gpio-line-names") => prop(&mut |w| {
                        for name in pp.names {
                            w.bytes(name.as_bytes());
                            w.bytes(&[0]);
                        }
                    }),
                    // Linux's I2C0, I2C1 and SPI0 on the board's pins
                    (I2C0_NODE, b"raspberrypi,pins") if vlen == 8 => prop(&mut |w| {
                        w.u32(u32::from(board.i2c0[0]));
                        w.u32(u32::from(board.i2c0[1]));
                    }),
                    (I2C1_NODE, b"raspberrypi,pins") if vlen == 8 => prop(&mut |w| {
                        w.u32(u32::from(board.i2c1[0]));
                        w.u32(u32::from(board.i2c1[1]));
                    }),
                    (SPI0_NODE, b"raspberrypi,pins") if vlen == 12 => prop(&mut |w| {
                        for k in [0, 2, 3] {
                            w.u32(u32::from(board.spi0[k]));
                        }
                    }),
                    // <&gpio0 CS flags>: the CS pin, the rest as it is
                    (SPI0_NODE, b"cs-gpios") if vlen == 12 => prop(&mut |w| {
                        w.bytes(&value[..4]);
                        w.u32(u32::from(board.spi0[1]));
                        w.bytes(&value[8..]);
                    }),
                    (ADC_NODE, b"raspberrypi,channels") if vlen == 4 => {
                        prop(&mut |w| w.u32(u32::from(adc_mask)))
                    }
                    // the model names the board, if it is a known one
                    (b"", b"model") if let Some(m) = board.model => prop(&mut |w| {
                        w.bytes(m.as_bytes());
                        w.bytes(&[0]);
                    }),
                    // or the chip (an RP2350B in the source)
                    (b"", b"model") if pins::count() == 30 && value.starts_with(b"RP2350B") => {
                        prop(&mut |w| {
                            w.bytes(b"RP2350A");
                            w.bytes(&value[7..]);
                        })
                    }
                    (n, b"status")
                        if lp
                            .iter()
                            .enumerate()
                            .any(|(k, p)| disabled & 1 << k != 0 && p.node.as_bytes() == n) =>
                    {
                        prop(&mut |w| w.bytes(b"disabled\0"))
                    }
                    (DISPLAY_NODE, b"status") if display => prop(&mut |w| w.bytes(b"okay\0")),
                    (KEYBOARD_NODE, b"status") if keyboard => prop(&mut |w| w.bytes(b"okay\0")),
                    (SOUND_NODE, b"status") if sound => prop(&mut |w| w.bytes(b"okay\0")),
                    (PIO2_NODE, b"status") if sound => prop(&mut |w| w.bytes(b"disabled\0")),
                    (SRAM_TEXT_NODE, b"reg") if let Some((base, size)) = sram_text => {
                        prop(&mut |w| {
                            w.u32(base);
                            w.u32(size);
                        })
                    }
                    (b"chosen", b"bootargs") => prop(&mut |w| {
                        let text = value.strip_suffix(b"\0").unwrap_or(value);
                        for (k, word) in text.split(|&b| b == b' ').enumerate() {
                            if k > 0 {
                                w.bytes(b" ");
                            }
                            w.bytes(match word {
                                CONSOLE if display && keyboard => CONSOLES_KEYBOARD,
                                CONSOLE if display => CONSOLES_DISPLAY,
                                _ => word,
                            });
                        }
                        w.bytes(b" hostname=");
                        w.bytes(c.name());
                        w.bytes(b"\0");
                    }),
                    (b"chosen", b"rp2350,root-hash") => prop(&mut |w| {
                        if c.root_set() {
                            w.bytes(&c.root);
                        }
                        w.bytes(b"\0");
                    }),
                    (b"chosen", b"rp2350,i2s-pins") if vlen == 12 => prop(&mut |w| {
                        for p in c.i2s {
                            w.u32(u32::from(p));
                        }
                    }),
                    _ => prop(&mut |w| w.bytes(value)),
                }
                i += 12 + vlen.next_multiple_of(4);
            }
            FDT_NOP => i += 4,
            FDT_END => {
                w.u32(FDT_END);
                break;
            }
            _ => return None,
        }
    }
    let struct_len = w.len - struct_out;
    let strings_out = w.len;
    w.bytes(strings);
    if !w.ok {
        return None;
    }
    let total_out = w.len;
    w.set_u32(4, total_out as u32);
    w.set_u32(8, struct_out as u32);
    w.set_u32(12, strings_out as u32);
    w.set_u32(16, rsv_out as u32);
    w.set_u32(36, struct_len as u32);
    Some(Built {
        watchdog,
        disabled,
        display,
        keyboard,
        sound,
        root_hash,
    })
}

/// Appends to the output buffer; `ok` drops if anything didn't fit.
struct Writer<'a> {
    buf: &'a mut [u8],
    len: usize,
    ok: bool,
}

impl Writer<'_> {
    fn bytes(&mut self, b: &[u8]) {
        if self.len + b.len() > self.buf.len() {
            self.ok = false;
            return;
        }
        self.buf[self.len..self.len + b.len()].copy_from_slice(b);
        self.len += b.len();
    }
    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_be_bytes());
    }
    fn set_u32(&mut self, at: usize, v: u32) {
        if at + 4 <= self.len {
            self.buf[at..at + 4].copy_from_slice(&v.to_be_bytes());
        }
    }
    fn pad4(&mut self) {
        while !self.len.is_multiple_of(4) {
            self.bytes(&[0]);
        }
    }
}

/// The names of the Linux peripherals turned off, for the boot banner.
pub fn disabled_names(bits: u8) -> impl Iterator<Item = &'static str> {
    const LINUX_NAMES: [&str; 4] = ["i2c0", "i2c1", "spi0", "adc"];
    (0..4)
        .filter(move |i| bits & 1 << i != 0)
        .map(|i| LINUX_NAMES[i])
}
