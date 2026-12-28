//! The board's audio codec (setup-ui's `boards::Codec`, a TLV320DAC3100),
//! set up before Linux starts and before setup's test tone: its MCLK on,
//! then the `tlv320` crate's register sequence over I2C. The I2C block goes
//! back in reset afterwards, and Linux has the bus (fdt.rs gives its I2C0
//! or I2C1 these pins), with the STEMMA QT port's devices.
//!
//! - **MCLK** is the 12 MHz crystal (CLK_GPOUTn's AUXSRC xosc_clksrc,
//!   divider 1) on the codec's MCLK pin, a clock output (F9). It stays on:
//!   the codec's clocks run from it whenever the I2S engine plays.
//! - **I2C** as Linux's rp2350-i2c.c drives the DesignWare block: 100 kHz,
//!   the pads' pull-ups, one byte in flight, every wait bounded.

use crate::io::{now_us, rd, wr};
use crate::pins;
use core::fmt;
use setup_ui::boards::Codec;
use tlv320::Step;

const RESETS: usize = 0x4002_0000;
const RESET_DONE: usize = RESETS + 0x08;
const SET: usize = 0x2000;
const CLR: usize = 0x3000;
/// RESETS' I2C0 bit (I2C1's is the next).
const RESET_I2C0: u32 = 1 << 4;

const CLOCKS: usize = 0x4001_0000;
/// CLK_GPOUTn_CTRL at 0x0c n, CLK_GPOUTn_DIV after it.
const GPOUT_STRIDE: usize = 0x0c;
const GPOUT_AUXSRC_XOSC: u32 = 6 << 5;
const GPOUT_ENABLE: u32 = 1 << 11;
/// DIV: INT in bits 31:16.
const GPOUT_DIV_1: u32 = 1 << 16;

const FUNC_I2C: u32 = 3;
const FUNC_GPCK: u32 = 9;

/// I2C0's registers; I2C1's are 0x8000 on.
const I2C0: usize = 0x4009_0000;
const IC_CON: usize = 0x00;
const CON_MASTER: u32 = 1 << 0;
const CON_SPEED_FAST: u32 = 2 << 1;
const CON_RESTART_EN: u32 = 1 << 5;
const CON_SLAVE_DISABLE: u32 = 1 << 6;
const CON_TX_EMPTY_CTRL: u32 = 1 << 8;
const IC_TAR: usize = 0x04;
const IC_DATA_CMD: usize = 0x10;
const CMD_READ: u32 = 1 << 8;
const CMD_STOP: u32 = 1 << 9;
const IC_FS_SCL_HCNT: usize = 0x1c;
const IC_FS_SCL_LCNT: usize = 0x20;
const IC_INTR_MASK: usize = 0x30;
const IC_RAW_INTR_STAT: usize = 0x34;
const INTR_RX_FULL: u32 = 1 << 2;
const INTR_TX_EMPTY: u32 = 1 << 4;
const INTR_STOP_DET: u32 = 1 << 9;
const IC_RX_TL: usize = 0x38;
const IC_TX_TL: usize = 0x3c;
const IC_CLR_TX_ABRT: usize = 0x54;
const IC_CLR_STOP_DET: usize = 0x60;
const IC_ENABLE: usize = 0x6c;
const IC_SDA_HOLD: usize = 0x7c;
const IC_TX_ABRT_SOURCE: usize = 0x80;
const ABRT_7B_ADDR_NOACK: u32 = 1 << 0;
const IC_ENABLE_STATUS: usize = 0x9c;
const IC_FS_SPKLEN: usize = 0xa0;

const BUS_HZ: u32 = 100_000;
/// The longest a byte may take (Linux's BYTE_US).
const BYTE_US: u64 = 5_000;

/// Why the codec couldn't be set up, with what tells one failure from
/// another in the log: the register, the controller's abort reasons, the
/// bus lines' levels.
pub struct Fail {
    why: &'static str,
    /// The register it was writing or reading: page, register.
    at: Option<(u8, u8)>,
    /// What the log shows of the register: IC_TX_ABRT_SOURCE when the
    /// controller gave up, or the value read.
    val: Option<(&'static str, u32)>,
    /// SDA's and SCL's levels then, once the pins are I2C's.
    lines: Option<(bool, bool)>,
}

impl Fail {
    fn new(why: &'static str) -> Fail {
        Fail {
            why,
            at: None,
            val: None,
            lines: None,
        }
    }
}

impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.why)?;
        if let Some((p, r)) = self.at {
            write!(f, " at page {} register {:#04x}", p, r)?;
        }
        if let Some((name, v)) = self.val {
            write!(f, ", {} {:#x}", name, v)?;
        }
        if let Some((sda, scl)) = self.lines {
            write!(f, ", SDA {}, SCL {}", u8::from(sda), u8::from(scl))?;
        }
        Ok(())
    }
}

/// An I2C transfer's failure: why, and IC_TX_ABRT_SOURCE.
type BusErr = (&'static str, u32);

/// Sets up codec `c` with the DACs at `volume` (`tlv320::VOLUME`'s
/// units), its I2C block clocked at `peri_hz`; `idle` runs while it
/// waits (the console's poll). Its DAC flags register when the DACs are
/// powered, or why they aren't.
pub fn start(c: &Codec, peri_hz: u32, volume: i8, mut idle: impl FnMut()) -> Result<u8, Fail> {
    let Some(n) = pins::gpout(c.mclk) else {
        return Err(Fail::new("its MCLK pin has no clock output"));
    };
    let [sda, scl] = c.i2c;
    let Some(block) = pins::i2c_pair(sda, scl) else {
        return Err(Fail::new("its I2C pins aren't an I2C block's SDA and SCL"));
    };
    mclk_on(n, c.mclk);
    // the pin's input, sampled at uneven gaps so as not to alias 12 MHz
    let (mut hi, mut lo) = (false, false);
    for i in 0..64 {
        if pins::get(c.mclk) {
            hi = true;
        } else {
            lo = true;
        }
        for _ in 0..i % 7 {
            core::hint::spin_loop();
        }
    }
    if !(hi && lo) {
        return Err(Fail::new("no MCLK on its pin"));
    }
    let bus = Bus::new(block, sda, scl, peri_hz);
    // the codec out of its hardware reset (a board power pin) 1 ms or more
    wait_ms(2, &mut idle);
    let r = setup(&bus, volume, &mut idle).map_err(|mut e| {
        e.lines = Some((pins::get(sda), pins::get(scl)));
        e
    });
    bus.release(sda, scl);
    r
}

/// `tlv320::SETUP` on `bus`, then the DACs' power-up waited for (as
/// Linux's aic31xx_dapm_power_event does, 500 ms at most).
fn setup(bus: &Bus, volume: i8, idle: &mut impl FnMut()) -> Result<u8, Fail> {
    use tlv320::reg;
    if !pins::get(bus.sda) || !pins::get(bus.scl) {
        return Err(Fail::new("its I2C bus is held low"));
    }
    let fail = |(why, abrt): BusErr, page, r| Fail {
        why,
        at: Some((page, r)),
        val: (abrt != 0).then_some(("TX_ABRT_SOURCE", abrt)),
        lines: None,
    };
    let mut page = None;
    for &s in tlv320::SETUP {
        match s {
            Step::Write {
                page: p,
                reg: r,
                val,
            } => {
                if page != Some(p) {
                    bus.write(tlv320::ADDR, reg::PAGE, p)
                        .map_err(|e| fail(e, p, reg::PAGE))?;
                    page = Some(p);
                }
                let dac_vol = p == 0 && (r == reg::DAC_LVOL || r == reg::DAC_RVOL);
                let val = if dac_vol { volume as u8 } else { val };
                bus.write(tlv320::ADDR, r, val).map_err(|e| fail(e, p, r))?;
            }
            Step::WaitMs(ms) => wait_ms(ms, idle),
        }
    }
    // SETUP ends on page 0
    let mut flags = 0;
    for _ in 0..50 {
        flags = bus
            .read(tlv320::ADDR, reg::DAC_FLAGS)
            .map_err(|e| fail(e, 0, reg::DAC_FLAGS))?;
        if flags & tlv320::DACS_POWERED == tlv320::DACS_POWERED {
            return Ok(flags);
        }
        wait_ms(10, idle);
    }
    Err(Fail {
        why: "the DACs didn't power up (no clock from MCLK and the PLL?)",
        at: Some((0, reg::DAC_FLAGS)),
        val: Some(("read", flags.into())),
        lines: None,
    })
}

/// The crystal on clock output pin `pin` (CLK_GPOUTn).
fn mclk_on(n: u8, pin: u8) {
    let ctrl = CLOCKS + GPOUT_STRIDE * usize::from(n);
    wr(ctrl, 0);
    wr(ctrl + 4, GPOUT_DIV_1);
    wr(ctrl, GPOUT_AUXSRC_XOSC | GPOUT_ENABLE);
    pins::set_function(pin, FUNC_GPCK);
}

fn wait_ms(ms: u8, idle: &mut impl FnMut()) {
    let t0 = now_us();
    while now_us() - t0 < u64::from(ms) * 1000 {
        idle();
    }
}

/// An I2C block as the controller, set up for `BUS_HZ`.
struct Bus {
    base: usize,
    reset: u32,
    sda: u8,
    scl: u8,
}

impl Bus {
    /// I2C block `block` out of reset on `sda`, `scl`, set up as
    /// pico-sdk's i2c_init(BUS_HZ) does, the controller disabled.
    fn new(block: u8, sda: u8, scl: u8, peri_hz: u32) -> Bus {
        let b = Bus {
            base: I2C0 + 0x8000 * usize::from(block),
            reset: RESET_I2C0 << block,
            sda,
            scl,
        };
        wr(RESETS + SET, b.reset);
        wr(RESETS + CLR, b.reset);
        while rd(RESET_DONE) & b.reset == 0 {}
        for p in [sda, scl] {
            pins::set_pull(p, true, false);
            pins::set_function(p, FUNC_I2C);
        }
        let period = (peri_hz + BUS_HZ / 2) / BUS_HZ;
        let lcnt = period * 3 / 5;
        let hcnt = period - lcnt;
        b.wr(IC_ENABLE, 0);
        b.wr(
            IC_CON,
            CON_SPEED_FAST | CON_MASTER | CON_SLAVE_DISABLE | CON_RESTART_EN | CON_TX_EMPTY_CTRL,
        );
        b.wr(IC_TX_TL, 0);
        b.wr(IC_RX_TL, 0);
        b.wr(IC_INTR_MASK, 0);
        b.wr(IC_FS_SCL_HCNT, hcnt);
        b.wr(IC_FS_SCL_LCNT, lcnt);
        b.wr(IC_FS_SPKLEN, if lcnt < 16 { 1 } else { lcnt / 16 });
        b.wr(
            IC_SDA_HOLD,
            (b.rd(IC_SDA_HOLD) & !0xffff) | (peri_hz * 3 / 10_000_000 + 1),
        );
        b
    }

    fn rd(&self, r: usize) -> u32 {
        rd(self.base + r)
    }

    fn wr(&self, r: usize, v: u32) {
        wr(self.base + r, v)
    }

    /// Until `rd(r) & mask` is `mask`, or `BYTE_US`: whether it came.
    fn spin(&self, r: usize, mask: u32) -> bool {
        let t0 = now_us();
        loop {
            if self.rd(r) & mask == mask {
                return true;
            }
            if now_us() - t0 > BYTE_US {
                return self.rd(r) & mask == mask;
            }
        }
    }

    /// `val` into register `reg` of the device at `addr`: [reg, val], STOP.
    fn write(&self, addr: u8, reg: u8, val: u8) -> Result<(), BusErr> {
        self.xfer(addr, [u32::from(reg), CMD_STOP | u32::from(val)])
            .map(|_| ())
    }

    /// Register `reg` of the device at `addr`: [reg], RESTART, a byte read,
    /// STOP.
    fn read(&self, addr: u8, reg: u8) -> Result<u8, BusErr> {
        self.xfer(addr, [u32::from(reg), CMD_READ | CMD_STOP])?
            .ok_or(("no byte came back", 0))
    }

    /// The two commands `cmds` to the device at `addr`, the second with
    /// its STOP: the byte read, if one was.
    fn xfer(&self, addr: u8, cmds: [u32; 2]) -> Result<Option<u8>, BusErr> {
        self.wr(IC_ENABLE, 0);
        let t0 = now_us();
        while self.rd(IC_ENABLE_STATUS) & 1 != 0 {
            if now_us() - t0 > BYTE_US {
                return Err(("the I2C controller didn't stop", 0));
            }
        }
        self.wr(IC_TAR, u32::from(addr));
        self.rd(IC_CLR_TX_ABRT);
        self.rd(IC_CLR_STOP_DET);
        self.wr(IC_ENABLE, 1);
        for c in cmds {
            self.wr(IC_DATA_CMD, c);
            if !self.spin(IC_RAW_INTR_STAT, INTR_TX_EMPTY) {
                return Err(("its I2C bus is stuck (a byte didn't go)", 0));
            }
            if self.rd(IC_TX_ABRT_SOURCE) != 0 {
                return Err(self.aborted());
            }
        }
        if !self.spin(IC_RAW_INTR_STAT, INTR_STOP_DET) {
            return Err(("its I2C bus is stuck (no STOP)", 0));
        }
        self.rd(IC_CLR_STOP_DET);
        // an abort can show only once the STOP is out
        if self.rd(IC_TX_ABRT_SOURCE) != 0 {
            return Err(self.aborted());
        }
        Ok((self.rd(IC_RAW_INTR_STAT) & INTR_RX_FULL != 0).then(|| self.rd(IC_DATA_CMD) as u8))
    }

    /// Why the controller gave up (it ends the transfer with a STOP), and
    /// IC_TX_ABRT_SOURCE.
    fn aborted(&self) -> BusErr {
        let src = self.rd(IC_TX_ABRT_SOURCE);
        self.rd(IC_CLR_TX_ABRT);
        if self.spin(IC_RAW_INTR_STAT, INTR_STOP_DET) {
            self.rd(IC_CLR_STOP_DET);
        }
        let why = if src & ABRT_7B_ADDR_NOACK != 0 {
            "no ACK at its address (still in reset? not on these pins?)"
        } else {
            "the I2C transfer was aborted"
        };
        (why, src)
    }

    /// The block back in reset and its pins off it, for Linux's driver to
    /// take (it unresets the block and selects the pins again).
    fn release(self, sda: u8, scl: u8) {
        self.wr(IC_ENABLE, 0);
        wr(RESETS + SET, self.reset);
        for p in [sda, scl] {
            pins::set_function(p, pins::FUNC_NULL);
        }
    }
}
