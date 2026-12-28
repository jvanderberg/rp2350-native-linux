// SPDX-License-Identifier: MIT
//! Pre-boot config setup screen: thin hardware adapter over the shared `no_std`
//! `setup-ui` crate (exact same paged TUI as the Linux `config` utility), plus the
//! boot countdown and raw pre-boot hardware tests (PSRAM, SD, Wi-Fi, I2S, /home).

use core::fmt::Write as _;

use crate::board::{self, Mhz};
use crate::config::{self, CS_AUTO, Config};
use crate::console::{self, Console};
use crate::{boards, boot, codec, flash, i2s, io, pins, sd, wifi};
use rp235x_hal as hal;

pub use setup_ui::Why;

pub struct Hw<'a> {
    pub con: &'a mut Console,
    pub resets: &'a mut hal::pac::RESETS,
    pub sys_hz: u32,
    pub peri_hz: u32,
    /// The CPU preset the clocks run at now (a change needs a reboot).
    #[allow(dead_code)]
    pub cpu: u8,
}

fn poll(con: &mut Console) {
    con.poll();
    boot::watchdog_feed();
}

fn wait_us(hw: &mut Hw, us: u64) {
    let t0 = io::now_us();
    while io::now_us() - t0 < us {
        poll(hw.con);
    }
}

fn flush(hw: &mut Hw) {
    let t0 = io::now_us();
    while !console::out_empty() && console::terminal_open() && io::now_us() - t0 < 200_000 {
        poll(hw.con);
    }
}

/// The boot's countdown: true if a key came. The console is polled all along,
/// so the USB port comes up and the terminal sees it count.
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
            let mut buf = MsgBuf::<64>::new();
            let _ = write!(buf, "\rPress any key for config setup ({} s)...  ", left);
            console::ring_write(buf.as_bytes());
        }
    }
}

fn to_home_status(h: flash::Home) -> setup_ui::HomeStatus {
    match h {
        flash::Home::Jffs2 => setup_ui::HomeStatus::Jffs2,
        flash::Home::Erased => setup_ui::HomeStatus::Empty,
        flash::Home::Other => setup_ui::HomeStatus::Other,
    }
}

struct MsgBuf<const N: usize> {
    data: [u8; N],
    len: usize,
}
impl<const N: usize> MsgBuf<N> {
    const fn new() -> Self {
        Self {
            data: [0; N],
            len: 0,
        }
    }
    fn as_bytes(&self) -> &[u8] {
        &self.data[..self.len]
    }
}
impl<const N: usize> core::fmt::Write for MsgBuf<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let mut take = s.len().min(N - self.len);
        while take > 0 && !s.is_char_boundary(take) {
            take -= 1;
        }
        self.data[self.len..self.len + take].copy_from_slice(&s.as_bytes()[..take]);
        self.len += take;
        Ok(())
    }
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

fn put_msg(dst: &mut [u8], dst_len: &mut usize, args: core::fmt::Arguments) {
    let mut b = MsgBuf::<160>::new();
    let _ = b.write_fmt(args);
    let n = b.len.min(dst.len());
    dst[..n].copy_from_slice(&b.data[..n]);
    *dst_len = n;
}

/// SD card soak test (16 MiB read + 64 KiB rewrite). Kept `#[inline(never)]`
/// so its 1 KiB buffer is on core 0's stack only while running.
#[inline(never)]
fn sd_soak(hw: &mut Hw, card: &mut sdcard::SdCard<sd::BoardSd>) -> Result<(), &'static str> {
    const RUNS: u64 = 64;
    const SECTORS: u64 = 2;
    const PER_RUN: u64 = 256;
    if card.sectors() < SECTORS * PER_RUN {
        return Err("card too small for soak test");
    }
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

struct BootPlatform<'a, 'b> {
    hw: &'a mut Hw<'b>,
    dtr: bool,
    last_cr: bool,
}

impl BootPlatform<'_, '_> {
    fn query_term_size(&mut self) -> (u16, u16) {
        console::ring_write(b"\x1b7\x1b[999;999H\x1b[6n\x1b8");
        flush(self.hw);
        let t0 = io::now_us();
        let (mut state, mut rows, mut cols) = (0u8, 0u16, 0u16);
        while io::now_us() - t0 < 250_000 {
            poll(self.hw.con);
            let Some(b) = console::ring_getc() else {
                continue;
            };
            state = match (state, b) {
                (_, 0x1b) => 1,
                (1, b'[') => {
                    rows = 0;
                    cols = 0;
                    2
                }
                (2, b'0'..=b'9') => {
                    rows = rows.saturating_mul(10).saturating_add(u16::from(b - b'0'));
                    2
                }
                (2, b';') => 3,
                (3, b'0'..=b'9') => {
                    cols = cols.saturating_mul(10).saturating_add(u16::from(b - b'0'));
                    3
                }
                (3, b'R') => {
                    return (cols.clamp(60, 200), rows.clamp(20, 120));
                }
                _ => 0,
            };
        }
        (80, 24)
    }

    fn do_reboot(&mut self, req: u32) -> ! {
        console::ring_write(b"\x1b[0m\x1b[2J\x1b[H\x1b[?25h");
        console::ring_print("nativeboot: rebooting\n");
        flush(self.hw);
        console::ring_drain_input();
        wait_us(self.hw, 100_000);
        boot::set_failed_boots(0);
        boot::request_next(req);
        boot::reboot();
    }
}

impl setup_ui::Platform for BootPlatform<'_, '_> {
    fn write(&mut self, bytes: &[u8]) {
        // Flow-control writes against the 4 KiB USB console ring so full-screen
        // redraws (~6 KiB) never drop bytes while the host terminal is open.
        for chunk in bytes.chunks(128) {
            let t0 = io::now_us();
            while console::terminal_open()
                && console::out_free() < chunk.len()
                && io::now_us().wrapping_sub(t0) < 200_000
            {
                poll(self.hw.con);
            }
            console::ring_write(chunk);
            poll(self.hw.con);
        }
    }

    fn flush(&mut self) {
        flush(self.hw);
    }

    fn read_byte(&mut self) -> Option<u8> {
        loop {
            poll(self.hw.con);
            let open = console::terminal_open();
            if open && !self.dtr {
                self.dtr = true;
                // Terminal just connected: trigger Ctrl-L redraw + size query
                return Some(0x0c);
            }
            self.dtr = open;
            if let Some(b) = console::ring_getc() {
                if self.last_cr && b == b'\n' {
                    self.last_cr = false;
                    continue;
                }
                self.last_cr = b == b'\r';
                return Some(b);
            }
        }
    }

    fn wait_byte(&mut self, timeout_ms: u32) -> Option<u8> {
        let t0 = io::now_us();
        let limit = u64::from(timeout_ms) * 1000;
        while io::now_us() - t0 < limit {
            poll(self.hw.con);
            if let Some(b) = console::ring_getc() {
                return Some(b);
            }
        }
        None
    }

    fn term_size(&mut self) -> (u16, u16) {
        self.query_term_size()
    }

    fn fill_random(&mut self, dst: &mut [u8]) {
        let hw = trng_words();
        let mut x = io::now_us() ^ (u64::from(hw[4]) | (u64::from(hw[5]) << 32));
        for (idx, chunk) in dst.chunks_mut(8).enumerate() {
            let h = u64::from(hw[(idx * 2) % hw.len()])
                | (u64::from(hw[(idx * 2 + 1) % hw.len()]) << 32);
            x = x.wrapping_add(0x9e37_79b9_7f4a_7c15) ^ h;
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^= z >> 31;
            chunk.copy_from_slice(&z.to_le_bytes()[..chunk.len()]);
        }
    }

    #[inline(never)]
    fn save_config(
        &mut self,
        img: &[u8; setup_ui::config::LEN],
    ) -> Result<&'static str, &'static str> {
        if flash::write_config(img).is_err() {
            return Err("Flash write failed.");
        }
        if config::load().is_err() {
            return Err("Flash verification readback failed.");
        }
        // Verify raw flash bytes match what we wrote
        for (i, &want) in img.iter().enumerate() {
            // SAFETY: uncached XIP read of the board config sector.
            let got = unsafe { core::ptr::read_volatile((0x143f_f000usize + i) as *const u8) };
            if got != want {
                return Err("Flash readback mismatch.");
            }
        }
        Ok("Saved to flash (verified). Reboot to apply.")
    }

    fn run_action(
        &mut self,
        act: setup_ui::Action,
        bcfg: &setup_ui::Config,
        msg: &mut [u8],
        msg_len: &mut usize,
    ) -> setup_ui::ActionResult {
        let cfg = *bcfg;
        match act {
            setup_ui::Action::FindPsram => {
                let used = cfg.used_pins();
                let mut cands = [0u8; 4];
                let mut n = 0;
                if cfg.psram_cs != CS_AUTO
                    && pins::exists(cfg.psram_cs)
                    && pins::CS1_PINS.contains(&cfg.psram_cs)
                {
                    cands[0] = cfg.psram_cs;
                    n = 1;
                }
                for &p in &pins::CS1_PINS {
                    if pins::exists(p)
                        && used.name(p).is_none()
                        && !cands[..n].contains(&p)
                        && n < cands.len()
                    {
                        cands[n] = p;
                        n += 1;
                    }
                }
                board::flash_clock(self.hw.sys_hz, cfg.qmi_max_hz());
                let Ok(ps) = board::psram_init(None, &cands[..n], self.hw.sys_hz, cfg.qmi_max_hz())
                else {
                    return setup_ui::ActionResult::Err(
                        "No PSRAM answered on GP0, GP8, GP19, or GP47.",
                    );
                };
                let r = board::psram_test(ps.size, |_| {
                    poll(self.hw.con);
                });
                pins::release(ps.cs);
                match r {
                    Ok(()) => {
                        put_msg(
                            msg,
                            msg_len,
                            format_args!(
                                "PSRAM OK on GP{}: {} KiB at {} MHz.",
                                ps.cs,
                                ps.size >> 10,
                                ps.sck_hz / 1_000_000
                            ),
                        );
                        setup_ui::ActionResult::FoundPsram {
                            cs: ps.cs,
                            mb: (ps.size >> 20) as u8,
                        }
                    }
                    Err((at, want, got)) => {
                        put_msg(
                            msg,
                            msg_len,
                            format_args!(
                                "PSRAM GP{} FAILED at {:#x}: wrote {:08x}, got {:08x}.",
                                ps.cs, at, want, got
                            ),
                        );
                        setup_ui::ActionResult::ErrMsg
                    }
                }
            }
            setup_ui::Action::TestSd => {
                if let Err(e) = cfg.check_sd(pins::count()).and_then(|_| cfg.check_pio0()) {
                    return setup_ui::ActionResult::Err(e);
                }
                boards::power_up(cfg.board());
                let p = sd::SdPins(cfg.sd);
                let bus = sd::BoardSd::new(
                    p,
                    self.hw.resets,
                    self.hw.peri_hz,
                    self.hw.sys_hz,
                    cfg.pio0_base(),
                );
                let mut card = sdcard::SdCard::new(bus, cfg.sd_hz(self.hw.sys_hz));
                card.start();
                let n = card.sectors();
                if n == 0 {
                    sd::BoardSd::release(p);
                    return setup_ui::ActionResult::Err("No SD card answered on these pins.");
                }
                let gb10 = n * 512 / 100_000_000;
                let hz = card.bus.clock();
                let r = sd_soak(self.hw, &mut card);
                let now = card.bus.clock();
                sd::BoardSd::release(p);
                match r {
                    Err(what) => {
                        put_msg(
                            msg,
                            msg_len,
                            format_args!(
                                "{}.{} GB ({} MHz): {}.",
                                gb10 / 10,
                                gb10 % 10,
                                Mhz(hz / 1000),
                                what
                            ),
                        );
                        setup_ui::ActionResult::ErrMsg
                    }
                    Ok(()) if now != hz => {
                        put_msg(
                            msg,
                            msg_len,
                            format_args!(
                                "{}.{} GB: fell back {} -> {} MHz ({} retries).",
                                gb10 / 10,
                                gb10 % 10,
                                Mhz(hz / 1000),
                                Mhz(now / 1000),
                                card.stats.errors
                            ),
                        );
                        setup_ui::ActionResult::Ok
                    }
                    Ok(()) => {
                        put_msg(
                            msg,
                            msg_len,
                            format_args!(
                                "SD OK: {}.{} GB at {} MHz (16 MiB read + 64 KiB rewrite, {} retries).",
                                gb10 / 10,
                                gb10 % 10,
                                Mhz(hz / 1000),
                                card.stats.errors
                            ),
                        );
                        setup_ui::ActionResult::Ok
                    }
                }
            }
            setup_ui::Action::TestRadio => {
                if !cfg.radio() {
                    return setup_ui::ActionResult::Err("This board has no Wi-Fi radio.");
                }
                if !cfg.wifi.iter().all(|&gp| pins::exists(gp)) {
                    return setup_ui::ActionResult::Err(
                        "A Wi-Fi pin is out of range for this chip.",
                    );
                }
                if !(0..4).all(|i| (i + 1..4).all(|j| cfg.wifi[i] != cfg.wifi[j])) {
                    return setup_ui::ActionResult::Err("Wi-Fi pins must all be distinct.");
                }
                if let Err(e) = cfg.check_pio0() {
                    return setup_ui::ActionResult::Err(e);
                }
                let v = wifi::probe(
                    self.hw.resets,
                    self.hw.sys_hz,
                    wifi::RadioPins(cfg.wifi, cfg.pio0_base()),
                );
                if v == 0xfeed_bead {
                    setup_ui::ActionResult::Message(
                        "Wi-Fi radio OK (CYW43439 responded 0xfeedbead).",
                    )
                } else {
                    put_msg(
                        msg,
                        msg_len,
                        format_args!(
                            "No Wi-Fi radio answered (got {:#010x}, want 0xfeedbead).",
                            v
                        ),
                    );
                    setup_ui::ActionResult::ErrMsg
                }
            }
            setup_ui::Action::TestI2s => {
                let Some(i2s_pins) = cfg.i2s_pins() else {
                    return setup_ui::ActionResult::Err(
                        "I2S audio is Off: configure LRC/BCLK/DIN first.",
                    );
                };
                if let Err(e) = cfg.check_i2s(pins::count()) {
                    return setup_ui::ActionResult::Err(e);
                }
                boards::power_up(cfg.board());
                // the board's codec first, if it has one (it plays nothing
                // until it is set up)
                // (at 0 dB, loud enough to hear the test tone)
                let mut flags = None;
                if let Some(c) = cfg.codec() {
                    let con = &mut *self.hw.con;
                    match codec::start(&c, self.hw.peri_hz, 0, || poll(con)) {
                        Ok(f) => flags = Some(f),
                        Err(e) => {
                            put_msg(msg, msg_len, format_args!("TLV320DAC3100: {}.", e));
                            return setup_ui::ActionResult::ErrMsg;
                        }
                    }
                }
                console::ring_drain_input();
                // Play a 1.5-second 1000 Hz tone (or stop early on any key)
                let t0 = io::now_us();
                i2s::test_tone(self.hw.resets, self.hw.sys_hz, i2s_pins, || {
                    poll(self.hw.con);
                    io::now_us() - t0 < 1_500_000 && console::ring_getc().is_none()
                });
                wait_us(self.hw, 30_000);
                console::ring_drain_input();
                match flags {
                    Some(f) => {
                        put_msg(
                            msg,
                            msg_len,
                            format_args!(
                                "Played 1000 Hz tone (TLV320DAC3100 DAC flags {:#04x}).",
                                f
                            ),
                        );
                        setup_ui::ActionResult::Ok
                    }
                    None => setup_ui::ActionResult::Message("Played 1000 Hz I2S test tone."),
                }
            }
            setup_ui::Action::InitHome => {
                let r = flash::format_home(|_, _| {
                    poll(self.hw.con);
                });
                match r {
                    Ok(()) => setup_ui::ActionResult::HomeFormatted(to_home_status(flash::home())),
                    Err(_) => setup_ui::ActionResult::HomeFailed(
                        to_home_status(flash::home()),
                        "Failed to initialize /home flash.",
                    ),
                }
            }
            setup_ui::Action::Reboot => self.do_reboot(boot::REQ_NO_COUNTDOWN),
            setup_ui::Action::RebootSetup => self.do_reboot(boot::REQ_SETUP),
        }
    }
}

/// Open the pre-boot paged BIOS setup screen. Never returns (ends in a chip reset).
#[inline(never)]
pub fn run(hw: &mut Hw, initial: Config, saved: Option<Config>, why: Why) -> ! {
    // Wait briefly for a terminal so the first frame isn't lost if USB is still enumerating
    let t0 = io::now_us();
    while !console::terminal_open() && io::now_us() - t0 < 500_000 {
        poll(hw.con);
    }
    let env = setup_ui::EnvInfo {
        chip_name: pins::chip_name(),
        gpio_count: pins::count(),
        cur_cpu_khz: hw.sys_hz / 1000,
        preboot: true,
        home_status: to_home_status(flash::home()),
        mode_tag: "PRE-BOOT",
    };
    let mut plat = BootPlatform {
        hw,
        dtr: console::terminal_open(),
        last_cr: false,
    };
    let _ = setup_ui::run(&mut plat, initial, saved, env, why);
    plat.do_reboot(boot::REQ_NO_COUNTDOWN);
}
