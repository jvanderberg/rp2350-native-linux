// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Josh Vanderberg
//! The SD card for Linux (linux/drivers/rp2350/rp2350-sd.c):
//! the card on SPI0 or SPI1, or on PIO0, on the pins the board config gives
//! (MISO, pulled up; the chip select, a GPIO; SCK; MOSI), run by `sdcard`
//! (sdcard/) (commands with CRCs, retries, insertion and removal) on core 1.
//!
//! Linux posts one request at a time in the I/O area (`BLK_*`): a sector,
//! read or write, and up to `BLK_MAX_SEGS` buffers in its RAM. For a write,
//! core 1 sends straight from those buffers (PSRAM, through the XIP cache the
//! cores share). For a read it never writes them: each block goes to one of
//! `BLK_RD_SLOTS` slots in the I/O area, and Linux copies it out (see
//! `recv_block`). Then core 1 sets `BLK_DONE` and rings `BELL_BLK`. The card's size is `BLK_SECTORS_*`
//! (0 while there is none); a change of card bumps `BLK_GEN` and rings too.
//!
//! The bus (`BoardSd`) uses TIMER0 as its clock: the
//! transfers drive the PL022's registers, keeping its FIFOs full. It is set
//! up by register too (`BoardSd::new`, as rp235x-hal's spi.rs does it), so
//! that the block and the pins can be chosen at run time.
//!
//! Pins that aren't an SPI block's RX, SCK and TX (`config::sd_spi`) run on
//! PIO0's SM2 instead, which takes any pins in any order (an SD adapter
//! plugged straight into a header, say): the same bytes through its FIFOs,
//! the same DMA and CRC sniffing, mode 0 at the same speeds (`Pio`).

use rp235x_hal as hal;
use sdcard::{SdCard, SdError, crc16};

use crate::io::{self, *};
use crate::pins;

const SPI0_BASE: usize = 0x4008_0000;
const SPI1_BASE: usize = 0x4008_8000;
const SSPCR0: usize = 0x00;
const SSPCR1: usize = 0x04;
const SSPDR_OFF: usize = 0x08;
const SSPSR_OFF: usize = 0x0c;
const SSPCPSR: usize = 0x10;
const SSPDMACR: usize = 0x24;
const CR1_SSE: u32 = 1 << 1;
/// 8-bit frames, Motorola format, mode 0 (CPOL 0, CPHA 0)
const CR0_DSS_8: u32 = 7;
const CR0_SCR_LSB: u32 = 8;
const SR_TNF: u32 = 1 << 1;
const SR_RNE: u32 = 1 << 2;
const SR_BSY: u32 = 1 << 4;
const SPI_FIFO: usize = 8;

// PIO0's SM2, when the pins aren't an SPI block's (`Pio`). SM0 is the
// radio's (instructions 24-31, wifi.rs), SM1 the display's (0-19,
// video.rs); the SD card's program is at 20-22. Shared registers are
// written through their atomic SET and CLR aliases.
const PIO0: usize = 0x5020_0000;
const PIO_CTRL: usize = PIO0;
const PIO_FSTAT: usize = PIO0 + 0x004;
const PIO_FDEBUG: usize = PIO0 + 0x008;
const PIO_TXF2: usize = PIO0 + 0x018;
const PIO_RXF2: usize = PIO0 + 0x028;
const PIO_INPUT_SYNC_BYPASS: usize = PIO0 + 0x038;
const PIO_INSTR_MEM: usize = PIO0 + 0x048;
const PIO_SM2_CLKDIV: usize = PIO0 + 0x0f8;
const PIO_SM2_EXECCTRL: usize = PIO0 + 0x0fc;
const PIO_SM2_SHIFTCTRL: usize = PIO0 + 0x100;
const PIO_SM2_INSTR: usize = PIO0 + 0x108;
const PIO_SM2_PINCTRL: usize = PIO0 + 0x10c;
const PIO_GPIOBASE: usize = PIO0 + 0x168;
const SET: usize = 0x2000;
const CLR: usize = 0x3000;
const SM: u32 = 2;
const CTRL_EN: u32 = 1 << SM;
const CTRL_RESTART: u32 = 1 << (4 + SM);
const CTRL_CLKDIV_RESTART: u32 = 1 << (8 + SM);
const FSTAT_RXEMPTY: u32 = 1 << (8 + SM);
const FSTAT_TXFULL: u32 = 1 << (16 + SM);
const FSTAT_TXEMPTY: u32 = 1 << (24 + SM);
const FDEBUG_TXSTALL: u32 = 1 << (24 + SM);
const PIO_FIFO: usize = 4;
/// Where the program sits, and its last instruction.
const PROG_AT: u32 = 20;
const PROG_TOP: u32 = PROG_AT + 2;
/// SHIFTCTRL: bytes, MSB first, both ways, autopull and autopush.
const SHIFT_BYTES: u32 = 1 << 16 | 1 << 17 | 8 << 20 | 8 << 25;
const FJOIN_RX: u32 = 1 << 31;
/// A bit's half takes up to this many PIO cycles (the delay field holds
/// 15 with one side-set bit; see `Pio::program`).
const HALF_MAX: u32 = 16;
/// SCK low or high lasts at least this long, in ps, whatever the dividers
/// allow: the card asks for 7 ns at 50 MHz, and 5.75 ns (87 MHz at
/// 348 MHz) has run on both test boards.
const PHASE_MIN_PS: u64 = 5_500;
/// Above this rate PIO0 reads MISO a cycle after SCK rises: on the Pico
/// LiPo 2 XL W, reading as it rises works at 67.2 MHz (14.9 ns a bit) and
/// fails at 84 (11.9 ns), under the card's output delay plus the pads'.
const LATE_HZ: u32 = 70_000_000;
/// DREQs: PIO0 SM2's TX, RX.
const DREQ_PIO_TX: u32 = SM;
const DREQ_PIO_RX: u32 = 4 + SM;

// Data blocks go by DMA, so the card's clock keeps running while core 1 is
// away (the display's NMI takes up to most of its time): channel TX_CH
// feeds the SPI's TX FIFO, RX_CH drains its RX FIFO, paced by the SPI's
// DREQs, and the sniffer takes the CRC-16 of the bytes that went through
// (of what the card got, or sent). Channels 0 and 1 are the display's,
// 2 the radio's (wifi.rs), 12-15 Linux's.
const TX_CH: usize = 3;
const RX_CH: usize = 4;
const DMA: usize = 0x5000_0000;
const fn dma_ch(ch: usize, off: usize) -> usize {
    DMA + 0x40 * ch + off
}
const CH_READ_ADDR: usize = 0x00;
const CH_WRITE_ADDR: usize = 0x04;
const CH_TRANS_COUNT: usize = 0x08;
const CH_CTRL_TRIG: usize = 0x0c;
const CH_AL1_CTRL: usize = 0x10;
const DMA_CHAN_ABORT: usize = DMA + 0x464;
const DMA_SNIFF_CTRL: usize = DMA + 0x454;
const DMA_SNIFF_DATA: usize = DMA + 0x458;
/// CTRL: enable, bytes, chained to itself (no chain), no interrupt.
const fn dma_ctrl(ch: usize, treq: u32, incr_read: bool, incr_write: bool, sniff: bool) -> u32 {
    1 | (incr_read as u32) << 4
        | (incr_write as u32) << 6
        | (ch as u32) << 13
        | treq << 17
        | 1 << 23
        | (sniff as u32) << 25
}
const DMA_BUSY: u32 = 1 << 26;
/// SNIFF_CTRL: on, for `ch`, CRC-16-CCITT (the SD card's).
const fn sniff_ctrl(ch: usize) -> u32 {
    1 | (ch as u32) << 1 | 0x2 << 5
}
/// DREQs: SPI0 TX, RX; SPI1 TX, RX.
const DREQ_SPI_TX: [u32; 2] = [24, 26];
const DREQ_SPI_RX: [u32; 2] = [25, 27];
/// A data block that takes longer than this is abandoned (the card
/// stopped answering mid-block: the CRC then fails).
const BLOCK_TIMEOUT_US: u64 = 100_000;
// COLD: setting the bus up and changing its clock run once a card, and
// stay in flash (their own `link_section`s, which core1.x's patterns for
// this module don't match): SRAM for core 1's hot path is short (memory.x).
/// What the TX channel sends when only reading, and the RX channel's sink
/// when only writing. Both in SRAM, as is every address a DMA channel
/// here touches: a DMA read of flash or PSRAM goes through the XIP port,
/// which core 0 keeps busy (the kernel runs from flash, its RAM is
/// PSRAM), and while it waits every other channel waits behind it, the
/// HDMI display's too, whose HSTX FIFO holds under a microsecond of pixels:
/// the monitor loses sync. A plain `static` is `.rodata`, in flash.
#[unsafe(link_section = ".data.sd_ff")]
static FF: u8 = 0xff;
static mut SINK: u8 = 0;
/// A block for the card goes out through here, a piece at a time, copied
/// out of Linux's buffer (PSRAM, see `FF`) by core 1 into one half while
/// the DMA sends the other (`send_block`). Pieces, not a block: core 1's
/// RAM has no 512 bytes to spare.
static mut TX_PIECES: [u8; 2 * TX_PIECE_LEN] = [0; 2 * TX_PIECE_LEN];
const TX_PIECE_LEN: usize = 128;

/// A read slot holds one data block.
const RD_SLOT_LEN: usize = 512;

/// SRAM (SRAM0-9), which the DMA reads and writes coherently with the CPUs.
const SRAM_START: u32 = 0x2000_0000;
const SRAM_END: u32 = 0x2008_2000;

/// Linux's RAM base and architectural window ceiling (at most 8 MiB direct-mapped
/// in ATRANS5/6). Actual bounds are enforced per-board by `SdService::ram_end`.
const RAM_START: u32 = 0x1140_0000;
const RAM_MAX_END: u32 = 0x11c0_0000;

/// The card's pins: MISO, CS, SCK, MOSI (config.rs `sd`).
#[derive(Clone, Copy)]
pub struct SdPins(pub [u8; 4]);

/// What runs the bus: the pins' SPI block (its registers' base, 0 or 1),
/// or PIO0's SM2.
#[derive(Clone, Copy)]
enum Engine {
    Spi { base: usize, block: usize },
    Pio,
}

pub struct BoardSd {
    engine: Engine,
    cs: u8,
    peri_hz: u32,
    sys_hz: u32,
    /// The rate the PL022 really runs at (clk_peri over its dividers)
    actual_hz: u32,
    /// Read blocks handed to Linux (`BLK_RD_FILLED`), and the CRC of the
    /// one in the slot being filled
    rd_filled: u32,
    rd_crc: u16,
}

impl BoardSd {
    /// The bus on the card's pins at 400 kHz: their SPI block, reset and
    /// set up, or (pins off an SPI block's order) PIO0's SM2, whose window
    /// of GPIOs starts at `pio_base` (`Config::pio0_base`, shared with the
    /// radio, which must be set up first: it resets PIO0).
    /// In flash, as the other set-up code here (`COLD`).
    #[unsafe(link_section = ".text.sd_cold.new")]
    pub fn new(
        p: SdPins,
        resets: &mut hal::pac::RESETS,
        peri_hz: u32,
        sys_hz: u32,
        pio_base: u8,
    ) -> Self {
        let [miso, cs, sck, mosi] = p.0;
        let engine = match crate::config::sd_spi(p.0) {
            Some(block) => Engine::Spi {
                base: if block == 0 { SPI0_BASE } else { SPI1_BASE },
                block: usize::from(block),
            },
            None => Engine::Pio,
        };
        // the DMA block, for data blocks (out of reset only: the display
        // may already be using it)
        resets.reset().modify(|_, w| w.dma().clear_bit());
        while !resets.reset_done().read().dma().bit() {}
        let mut b = BoardSd {
            engine,
            cs,
            peri_hz,
            sys_hz,
            actual_hz: 0,
            rd_filled: rd(BLK_RD_FILLED),
            rd_crc: 0,
        };
        pins::output(cs, true);
        match engine {
            Engine::Spi { base, block } => {
                resets.reset().modify(|_, w| {
                    if block == 0 {
                        w.spi0().set_bit()
                    } else {
                        w.spi1().set_bit()
                    }
                });
                resets.reset().modify(|_, w| {
                    if block == 0 {
                        w.spi0().clear_bit()
                    } else {
                        w.spi1().clear_bit()
                    }
                });
                while !(if block == 0 {
                    resets.reset_done().read().spi0().bit()
                } else {
                    resets.reset_done().read().spi1().bit()
                }) {}
                b.actual_hz = b.set_baudrate(400_000);
                wr(base + SSPCR0, (rd(base + SSPCR0) & !0xff) | CR0_DSS_8);
                wr(base + SSPDMACR, 3);
                wr(base + SSPCR1, rd(base + SSPCR1) | CR1_SSE);
                pins::set_function(miso, pins::FUNC_SPI);
                for p in [sck, mosi] {
                    pins::set_function(p, pins::FUNC_SPI);
                }
            }
            Engine::Pio => {
                // out of reset only: the radio has it, and resets it when
                // it is set up
                resets.reset().modify(|_, w| w.pio0().clear_bit());
                while !resets.reset_done().read().pio0().bit() {}
                Pio::setup(miso - pio_base, sck - pio_base, mosi - pio_base, pio_base);
                b.actual_hz = Pio::set_hz(sys_hz, 400_000);
                for p in [miso, sck, mosi] {
                    pins::set_function(p, pins::FUNC_PIO0);
                }
            }
        }
        pins::set_pull(miso, true, false);
        for p in [sck, mosi] {
            pins::set_pull(p, false, false);
        }
        b
    }

    /// The card's pins back to how reset left them (after a test in setup).
    #[unsafe(link_section = ".text.sd_cold.release")]
    pub fn release(p: SdPins) {
        if crate::config::sd_spi(p.0).is_none() {
            wr(PIO_CTRL + CLR, CTRL_EN);
        }
        for pin in p.0 {
            pins::release(pin);
        }
    }

    // SPDX-SnippetBegin
    // SPDX-SnippetCopyrightText: Copyright (c) 2021-2024 The rp-rs Developers
    // SPDX-License-Identifier: MIT OR Apache-2.0
    /// rp235x-hal's `Spi::set_baudrate` (spi.rs), on this block's registers.
    #[unsafe(link_section = ".text.sd_cold.set_baudrate")]
    fn set_baudrate(&mut self, baudrate: u32) -> u32 {
        let Engine::Spi { base, .. } = self.engine else {
            return 0;
        };
        let (prescale, postdiv) = pl022_divs(self.peri_hz, baudrate.min(pl022_max(self.peri_hz)));
        wr(base + SSPCPSR, u32::from(prescale));
        wr(
            base + SSPCR0,
            (rd(base + SSPCR0) & !(0xff << CR0_SCR_LSB)) | u32::from(postdiv) << CR0_SCR_LSB,
        );
        pl022_hz(self.peri_hz, prescale, postdiv)
    }
}

/// The PL022's prescale and post-divide for at most `baudrate` from
/// `freq_in` (clk_peri): from rp235x-hal's `Spi::set_baudrate`, but for
/// the prescale test, whose `(prescale + 2)` took a prescale the
/// post-divide (at most 256) couldn't bring down to `baudrate`: the 400 kHz
/// of the card's initialisation ran at 680 kHz at 348 MHz.
#[unsafe(link_section = ".text.sd_cold.pl022_divs")]
fn pl022_divs(freq_in: u32, baudrate: u32) -> (u8, u8) {
    let mut prescale: u8 = u8::MAX;
    let mut postdiv: u8 = 0;

    // Find smallest prescale value which puts output frequency in range of
    // post-divide (freq_in / prescale / 256 at most `baudrate`). Prescale is
    // an even number from 2 to 254 inclusive.
    for prescale_option in (2u32..=254).step_by(2) {
        // We need to use an saturating_mul here because with a high baudrate certain invalid prescale
        // values might not fit in u32. However we can be sure those values exceed the max sys_clk frequency
        // So clamping a u32::MAX is fine here...
        if freq_in <= (prescale_option * 256).saturating_mul(baudrate) {
            prescale = prescale_option as u8;
            break;
        }
    }

    // Find largest post-divide which makes output <= baudrate. Post-divide is
    // an integer in the range 0 to 255 inclusive.
    for postdiv_option in (1..=255u8).rev() {
        if freq_in / (prescale as u32 * postdiv_option as u32) > baudrate {
            postdiv = postdiv_option;
            break;
        }
    }

    (prescale, postdiv)
}
// SPDX-SnippetEnd

/// The rate the PL022 runs at with these dividers.
fn pl022_hz(freq_in: u32, prescale: u8, postdiv: u8) -> u32 {
    freq_in / (u32::from(prescale) * (1 + u32::from(postdiv)))
}

/// Whether `cycles` of a `hz` clock last `PHASE_MIN_PS`.
fn phase_ok(cycles: u32, hz: u32) -> bool {
    u64::from(cycles) * 1_000_000_000_000 >= PHASE_MIN_PS * u64::from(hz)
}

/// The fewest clk_peri cycles a PL022 bit takes: an even number (half low,
/// half high), each half `phase_ok`.
fn pl022_bit_min(freq_in: u32) -> u32 {
    (1..=127).find(|&k| phase_ok(k, freq_in)).unwrap_or(127) * 2
}

/// The PL022's fastest rate from `freq_in`.
fn pl022_max(freq_in: u32) -> u32 {
    freq_in / pl022_bit_min(freq_in)
}

/// The clock to ask the card for at SD card clock setting `level`
/// (`config::SD_*`), on an SPI block (`spi`, clk_peri = clk_sys) or PIO0
/// at clk_sys `sys_hz`: clk_sys over the cycles a bit takes (rounded up,
/// so the bus picks that count). Safe and Slow are at most 12.5 and
/// 25 MHz, in the card's default-speed mode; Normal at most 50 MHz, in
/// high-speed mode (CMD6), which at 150 MHz on PIO0 is a 3-cycle bit, SCK
/// low 6.7 ns (the card asks for 7); Fast a bit's cycle (PIO0) or two (the PL022's
/// even count) shorter than Normal; Super the shortest bit
/// (`PHASE_MIN_PS`). Fast and Super above 50 MHz are an overclock.
pub fn level_hz(level: i8, spi: bool, sys_hz: u32) -> u32 {
    use crate::config::{SD_FAST, SD_SAFE, SD_SLOW, SD_SUPER};
    let (min, step) = if spi {
        (pl022_bit_min(sys_hz), 2)
    } else {
        (Pio::bit_min(sys_hz), 1)
    };
    // the fewest cycles a bit at most `hz` takes
    let cycles = |hz: u32| {
        let n = sys_hz.div_ceil(hz);
        (if spi { n.next_multiple_of(2) } else { n }).max(min)
    };
    let normal = cycles(sdcard::HIGH_HZ);
    let n = match level {
        SD_SAFE => cycles(12_500_000),
        SD_SLOW => cycles(sdcard::DEFAULT_HZ),
        SD_FAST => normal.saturating_sub(step).max(min),
        SD_SUPER => min,
        _ => normal,
    };
    sys_hz.div_ceil(n)
}

impl BoardSd {
    /// Room in the TX FIFO.
    #[inline(always)]
    fn tx_room(&self) -> bool {
        match self.engine {
            Engine::Spi { base, .. } => rd(base + SSPSR_OFF) & SR_TNF != 0,
            Engine::Pio => rd(PIO_FSTAT) & FSTAT_TXFULL == 0,
        }
    }

    /// A byte in the RX FIFO.
    #[inline(always)]
    fn rx_has(&self) -> bool {
        match self.engine {
            Engine::Spi { base, .. } => rd(base + SSPSR_OFF) & SR_RNE != 0,
            Engine::Pio => rd(PIO_FSTAT) & FSTAT_RXEMPTY == 0,
        }
    }

    /// The TX FIFO's register: a byte written there goes out (PIO0 shifts
    /// out the top byte of the word, and a byte written to it fills all
    /// four: narrow writes are replicated, as the DMA's are).
    #[inline(always)]
    fn tx_reg(&self) -> usize {
        match self.engine {
            Engine::Spi { base, .. } => base + SSPDR_OFF,
            Engine::Pio => PIO_TXF2,
        }
    }

    /// The RX FIFO's register: its low byte is the byte received.
    #[inline(always)]
    fn rx_reg(&self) -> usize {
        match self.engine {
            Engine::Spi { base, .. } => base + SSPDR_OFF,
            Engine::Pio => PIO_RXF2,
        }
    }

    #[inline(always)]
    fn put(&self, b: u8) {
        let b = u32::from(b);
        wr(self.tx_reg(), b << 24 | b);
    }

    #[inline(always)]
    fn get(&self) -> u8 {
        rd(self.rx_reg()) as u8
    }

    fn fifo(&self) -> usize {
        match self.engine {
            Engine::Spi { .. } => SPI_FIFO,
            Engine::Pio => PIO_FIFO,
        }
    }

    /// The bus idle, SCK low, nothing left in either FIFO (what an
    /// abandoned DMA transfer left is dropped).
    fn wait_idle(&self) {
        match self.engine {
            Engine::Spi { base, .. } => while rd(base + SSPSR_OFF) & SR_BSY != 0 {},
            Engine::Pio => {
                // SM2 waits at `out` (SCK low) with nothing to send: the
                // stall flag, cleared first, sets again only then; a full
                // RX FIFO would hold it at `in`
                wr(PIO_FDEBUG, FDEBUG_TXSTALL);
                loop {
                    if self.rx_has() {
                        let _ = self.get();
                    }
                    if rd(PIO_FSTAT) & FSTAT_TXEMPTY != 0 && rd(PIO_FDEBUG) & FDEBUG_TXSTALL != 0 {
                        break;
                    }
                }
            }
        }
    }

    #[inline(always)]
    fn run(&self, n: usize, mut tx: impl FnMut(usize) -> u8, mut rx: impl FnMut(usize, u8)) {
        while self.rx_has() {
            let _ = self.get();
        }
        let fifo = self.fifo();
        let (mut sent, mut got) = (0, 0);
        while got < n {
            if sent < n && sent - got < fifo && self.tx_room() {
                self.put(tx(sent));
                sent += 1;
            }
            if self.rx_has() {
                rx(got, self.get());
                got += 1;
            }
        }
        self.wait_idle();
    }

    /// Empty the RX FIFO.
    #[inline(always)]
    fn drain_rx(&self) {
        while self.rx_has() {
            let _ = self.get();
        }
    }

    /// `n` bytes by DMA: from `tx` (or 0xFF bytes), into `rx` (or nowhere);
    /// returns the CRC-16 of the bytes sent (`sniff_tx`) or received.
    /// Both buffers must be in memory the DMA reads or writes coherently
    /// with the CPUs: SRAM, or (read only) PSRAM through the XIP cache.
    fn dma_block(
        &self,
        tx: Option<*const u8>,
        rx: Option<*mut u8>,
        n: usize,
        sniff_tx: bool,
    ) -> u16 {
        self.drain_rx();
        self.dma_start(tx, rx, n, sniff_tx, true);
        let _ = self.dma_wait();
        self.dma_end()
    }

    /// Start `n` bytes by DMA (as `dma_block`), with the RX FIFO empty;
    /// `dma_wait` waits for them. `seed`: the sniffer's CRC starts again
    /// (else it runs on from the last transfer, for a block sent in pieces).
    #[inline(always)]
    fn dma_start(
        &self,
        tx: Option<*const u8>,
        rx: Option<*mut u8>,
        n: usize,
        sniff_tx: bool,
        seed: bool,
    ) {
        let (txr, rxr) = (self.tx_reg(), self.rx_reg());
        let (dreq_tx, dreq_rx) = match self.engine {
            Engine::Spi { block, .. } => (DREQ_SPI_TX[block], DREQ_SPI_RX[block]),
            Engine::Pio => (DREQ_PIO_TX, DREQ_PIO_RX),
        };
        // the bus's FIFO registers, the DMA's TX_CH and RX_CH and the
        // sniffer (ours); the buffers are the caller's
        if seed {
            wr(DMA_SNIFF_DATA, 0);
        }
        wr(
            DMA_SNIFF_CTRL,
            sniff_ctrl(if sniff_tx { TX_CH } else { RX_CH }),
        );
        let sink = core::ptr::addr_of_mut!(SINK);
        wr(dma_ch(RX_CH, CH_READ_ADDR), rxr as u32);
        wr(dma_ch(RX_CH, CH_WRITE_ADDR), rx.unwrap_or(sink) as u32);
        wr(dma_ch(RX_CH, CH_TRANS_COUNT), n as u32);
        wr(dma_ch(TX_CH, CH_READ_ADDR), tx.unwrap_or(&FF) as u32);
        wr(dma_ch(TX_CH, CH_WRITE_ADDR), txr as u32);
        wr(dma_ch(TX_CH, CH_TRANS_COUNT), n as u32);
        // (and whatever the caller put in `tx` before this)
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        // RX first, so nothing the bus receives is missed
        wr(
            dma_ch(RX_CH, CH_CTRL_TRIG),
            dma_ctrl(RX_CH, dreq_rx, false, rx.is_some(), !sniff_tx),
        );
        wr(
            dma_ch(TX_CH, CH_CTRL_TRIG),
            dma_ctrl(TX_CH, dreq_tx, tx.is_some(), false, sniff_tx),
        );
    }

    /// Wait for what `dma_start` started: both channels done (true), or (the
    /// card stopped answering, `BLOCK_TIMEOUT_US`) both aborted (false), which
    /// may leave bytes in the RX FIFO.
    #[inline(always)]
    fn dma_wait(&self) -> bool {
        let t0 = io::now_us();
        while rd(dma_ch(RX_CH, CH_CTRL_TRIG)) & DMA_BUSY != 0
            || rd(dma_ch(TX_CH, CH_CTRL_TRIG)) & DMA_BUSY != 0
        {
            if io::now_us() - t0 > BLOCK_TIMEOUT_US {
                // RP2350-E5: disable before aborting, keeping CHAIN_TO = self so
                // an in-flight beat cannot chain to DMA ch 0 (display CH_CTRL).
                wr(dma_ch(TX_CH, CH_AL1_CTRL), (TX_CH as u32) << 13);
                wr(dma_ch(RX_CH, CH_AL1_CTRL), (RX_CH as u32) << 13);
                wr(DMA_CHAN_ABORT, 1 << TX_CH | 1 << RX_CH);
                while rd(DMA_CHAN_ABORT) & (1 << TX_CH | 1 << RX_CH) != 0 {}
                core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
                return false;
            }
        }
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        true
    }

    /// The sniffer's CRC of the transfers since the seed; the sniffer off
    /// and the bus idle.
    fn dma_end(&self) -> u16 {
        let crc = rd(DMA_SNIFF_DATA) as u16;
        wr(DMA_SNIFF_CTRL, 0);
        self.wait_idle();
        crc
    }
}

/// The bus on PIO0's SM2: SPI mode 0, MSB first, a byte per FIFO word.
/// The program, its delays set for the speed (`program`), is
///
/// ```text
///     out pins, 1   side 0 [L-1]   ; MOSI, SCK low: L cycles
///     in  pins, 1   side 1         ; SCK high: H cycles, MISO read in the first
///     nop           side 1 [H-2]
/// ```
///
/// with autopull and autopush at 8 bits: it waits at `out`, SCK low, while
/// the TX FIFO is empty, so nothing is lost when core 1 or the DMA is late.
/// MISO is read as SCK rises, as the PL022 reads it, with the input
/// synchroniser bypassed (it would read two cycles earlier). That suits both
/// of the card's timings: in default speed it changes MISO up to 14 ns
/// after a falling edge, half a bit before; in high speed (CMD6), up to
/// 14 ns after a rising edge, holding the bit before for only 2.5 ns, so a
/// read later in the high half could get the next bit. Overclocked, past
/// what the card promises, the `in` and the `nop` swap (`Pio::set_hz`).
struct Pio;

impl Pio {
    /// SM2 stopped and set up on the pins (relative to GPIOBASE, `base`):
    /// SCK low and MOSI high, both outputs, MISO an input.
    #[unsafe(link_section = ".text.sd_cold.pio_setup")]
    fn setup(miso: u8, sck: u8, mosi: u8, base: u8) {
        let exec = |i: u32| wr(PIO_SM2_INSTR, i);
        // SET opcode: pins (dest 0) or pindirs (dest 4), value
        let set = |pindirs: bool, v: u32| 0xe000 | u32::from(pindirs) << 7 | v;
        wr(PIO_CTRL + CLR, CTRL_EN);
        wr(PIO_GPIOBASE, u32::from(base));
        // the FIFOs emptied (FJOIN changed and back)
        wr(PIO_SM2_SHIFTCTRL, SHIFT_BYTES | FJOIN_RX);
        wr(PIO_SM2_SHIFTCTRL, SHIFT_BYTES);
        wr(PIO_SM2_EXECCTRL, PROG_TOP << 12 | PROG_AT << 7);
        for (p, level, out) in [(sck, 0, true), (mosi, 1, true), (miso, 0, false)] {
            // SET_BASE p, SET_COUNT 1, no side-set
            wr(PIO_SM2_PINCTRL, u32::from(p) << 5 | 1 << 26);
            exec(set(false, level));
            exec(set(true, u32::from(out)));
        }
        // OUT_BASE MOSI, SIDESET_BASE SCK, IN_BASE MISO, one pin each,
        // a side-set bit (not optional)
        wr(
            PIO_SM2_PINCTRL,
            u32::from(mosi) | u32::from(sck) << 10 | u32::from(miso) << 15 | 1 << 20 | 1 << 29,
        );
        wr(PIO_INPUT_SYNC_BYPASS + SET, 1 << miso);
        wr(PIO_CTRL + SET, CTRL_RESTART);
    }

    /// The program for `l` cycles with SCK low (1..=16) and `h` high
    /// (2..=16), reading MISO as SCK rises, or a cycle later (`late`).
    /// A bit of 3 cycles is one low and two high (the `in` and the `nop`).
    fn program(l: u32, h: u32, late: bool) -> [u32; 3] {
        const SIDE1: u32 = 1 << 12;
        let read = 0x4001 | SIDE1; // in pins, 1  side 1
        let wait = 0xa042 | SIDE1; // nop         side 1
        let (first, then) = if late { (wait, read) } else { (read, wait) };
        [0x6001 | (l - 1) << 8, first, then | (h - 2) << 8]
    }

    /// A bit's cycles with SCK low and high: half each (the odd one low,
    /// MOSI's setup), at least two high.
    fn halves(bit: u32) -> (u32, u32) {
        let high = (bit / 2).max(2);
        (bit - high, high)
    }

    /// The fewest cycles a bit takes at a PIO clock of `pio_hz`: at least
    /// 3, each half `phase_ok`.
    fn bit_min(pio_hz: u32) -> u32 {
        (3..2 * HALF_MAX)
            .find(|&b| {
                let (l, h) = Self::halves(b);
                phase_ok(l.min(h), pio_hz)
            })
            .unwrap_or(2 * HALF_MAX)
    }

    /// The PIO's clock divider and the cycles a bit takes, for at most `hz`
    /// at clk_sys `sys_hz`.
    fn timing(sys_hz: u32, hz: u32) -> (u32, u32) {
        let hz = hz.max(1);
        let div = sys_hz
            .div_ceil((2 * HALF_MAX).saturating_mul(hz))
            .clamp(1, 0xffff);
        let pio_hz = sys_hz / div;
        let bit = pio_hz
            .div_ceil(hz)
            .clamp(Self::bit_min(pio_hz), 2 * HALF_MAX);
        (div, bit)
    }

    /// SM2 stopped, its program and clock set for at most `hz`, started
    /// again at the program's start; the rate it runs at. The bit is a
    /// whole number of cycles of the PIO's clock (clk_sys, or clk_sys over
    /// a whole divider below `HALF_MAX` cycles a half), at least 3 and
    /// `bit_min`. Unlike the PL022's, it may be odd: 50 MHz asked for at
    /// 336 MHz is 48 (7 cycles), where the PL022's even count gives 42
    /// (8), and at 150 MHz it is 50 (3), where the PL022 gives 37.5 (4).
    /// Above `LATE_HZ` MISO is read a cycle after SCK rises; the card's
    /// next bit comes later than that cycle.
    #[unsafe(link_section = ".text.sd_cold.pio_set_hz")]
    fn set_hz(sys_hz: u32, hz: u32) -> u32 {
        let (div, bit) = Self::timing(sys_hz, hz);
        let (low, high) = Self::halves(bit);
        let late = sys_hz / div / bit > LATE_HZ;
        wr(PIO_CTRL + CLR, CTRL_EN);
        for (i, w) in Self::program(low, high, late).into_iter().enumerate() {
            wr(PIO_INSTR_MEM + 4 * (PROG_AT as usize + i), w);
        }
        wr(PIO_SM2_CLKDIV, div << 16);
        wr(PIO_SM2_INSTR, PROG_AT); // jmp PROG_AT
        wr(PIO_CTRL + SET, CTRL_CLKDIV_RESTART);
        wr(PIO_CTRL + SET, CTRL_EN);
        sys_hz / div / bit
    }
}

impl BoardSd {
    /// A data block of a request from Linux, which takes read blocks
    /// through the slots
    fn slot_block(&self, buf: &[u8]) -> bool {
        buf.len() == RD_SLOT_LEN
            && (RAM_START..RAM_MAX_END).contains(&(buf.as_ptr() as u32))
            && rd(BLK_RD_ON) == 1
    }
}

impl BoardSd {
    /// The rate the bus really runs at.
    pub fn clock(&self) -> u32 {
        self.actual_hz
    }
}

impl sdcard::SdBus for BoardSd {
    fn set_hz(&mut self, hz: u32) {
        self.actual_hz = match self.engine {
            Engine::Spi { .. } => self.set_baudrate(hz),
            Engine::Pio => Pio::set_hz(self.sys_hz, hz),
        };
    }
    fn select(&mut self, on: bool) {
        pins::set(self.cs, !on);
    }
    fn transfer(&mut self, buf: &mut [u8]) {
        let p = buf.as_mut_ptr();
        // SAFETY: `i` < buf.len(); a byte is read before it is overwritten.
        self.run(
            buf.len(),
            |i| unsafe { p.add(i).read() },
            |i, b| unsafe { p.add(i).write(b) },
        );
    }
    fn send(&mut self, tx: &[u8]) {
        let t0 = xfer_start(tx.len());
        self.run(tx.len(), |i| tx[i], |_, _| {});
        xfer_end(t0);
    }
    fn send_block(&mut self, blk: &[u8]) -> u16 {
        // Out of Linux's buffer (PSRAM) into SRAM first, so the DMA reads
        // no PSRAM (see `FF`). The CRC is the copy's, the sniffer's as the
        // DMA sends it: Linux may write the buffer meanwhile (a process
        // woken while it is swapped out), and the CRC is of what the card
        // got. Each piece is copied while the DMA sends the one before
        // (the sniffer's CRC runs on from piece to piece), so the card's
        // clock barely stops between them.
        if blk.is_empty() {
            return 0;
        }
        // Linux writes flash with interrupts off and waits for core 1 to
        // park: don't hold it out across a 128 KiB multi-block write.
        io::serve_park();
        let t0 = xfer_start(blk.len());
        let half = |k: usize| {
            // SAFETY: inside core 1's own TX_PIECES (k is 0 or 1)
            unsafe { (core::ptr::addr_of_mut!(TX_PIECES) as *mut u8).add(k * TX_PIECE_LEN) }
        };
        let mut ok = true;
        for (i, piece) in blk.chunks(TX_PIECE_LEN).enumerate() {
            let dst = half(i % 2);
            // SAFETY: a half the DMA is done with (the last transfer read
            // the other one; the one before that has been waited for), a
            // piece at most TX_PIECE_LEN long
            unsafe { core::ptr::copy_nonoverlapping(piece.as_ptr(), dst, piece.len()) };
            if i > 0 && !self.dma_wait() {
                ok = false;
                break;
            }
            self.drain_rx();
            self.dma_start(Some(dst), None, piece.len(), true, i == 0);
        }
        if ok {
            let _ = self.dma_wait();
        }
        let crc = self.dma_end();
        xfer_end(t0);
        crc
    }
    fn recv_block(&mut self, buf: &mut [u8]) -> u16 {
        // A block for Linux goes to a free slot in SRAM, not to its buffer:
        // core 1 never writes Linux's RAM (PSRAM, through the XIP cache).
        // Linux cleans and invalidates that cache line by line, as two
        // operations (rp2350-atrans.c, xip_flush_all, at each switch between
        // ATRANS processes), so a line core 1 wrote between the two would be
        // dropped, and could be dropped after any check core 1 made. With
        // only core 0 dirtying PSRAM lines, that flush can't lose anything.
        // Linux copies each block out of its slot (rp2350-sd.c).
        if !self.slot_block(buf) {
            // the card's registers and status, into core 1's own buffers
            // (and setup's, on core 0): in SRAM, which the DMA may write;
            // a kernel without the slots (BLK_RD_ON 0): straight into its
            // buffer, by core 1 (see `FF`)
            let p = buf.as_mut_ptr();
            if (SRAM_START..SRAM_END).contains(&(p as u32)) {
                return self.dma_block(None, Some(p), buf.len(), false);
            }
            self.recv(buf);
            return crc16(buf);
        }
        // a slot Linux has copied (the card waits meanwhile: no clock)
        if self.rd_filled.wrapping_sub(rd(BLK_RD_COPIED)) >= BLK_RD_SLOTS as u32 {
            wr(DBG_SD_SLOT_WAITS, rd(DBG_SD_SLOT_WAITS).wrapping_add(1));
            // (rung already, unless Linux asked for more than there are slots)
            io::ring_other(BELL_BLK);
            while self.rd_filled.wrapping_sub(rd(BLK_RD_COPIED)) >= BLK_RD_SLOTS as u32 {
                // Linux writes flash with interrupts off, and waits for
                // core 1 to park: it can't copy until then
                if io::park_requested() {
                    io::serve_park();
                }
            }
        }
        let slot = BLK_RD_SLOT + RD_SLOT_LEN * (self.rd_filled as usize % BLK_RD_SLOTS);
        let t0 = xfer_start(RD_SLOT_LEN);
        let crc = self.dma_block(None, Some(slot as *mut u8), RD_SLOT_LEN, false);
        xfer_end(t0);
        self.rd_crc = crc;
        crc
    }
    fn block_ok(&mut self, buf: &mut [u8]) {
        if !self.slot_block(buf) {
            return;
        }
        let a = buf.as_ptr() as u32;
        // hand the slot to Linux: where it goes, its CRC (Linux checks its
        // copy against it), then the count
        let k = self.rd_filled as usize % BLK_RD_SLOTS;
        wr(BLK_RD_DEST + 4 * k, a);
        wr(BLK_RD_CRC + 4 * k, u32::from(self.rd_crc));
        self.rd_filled = self.rd_filled.wrapping_add(1);
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        wr(BLK_RD_FILLED, self.rd_filled);
        // Linux copies the blocks waiting when rung, and those that come
        // meanwhile: a ring every `BLK_RD_BATCH` blocks spares it
        // interrupts; the request's end (`BLK_DONE`) rings for the rest
        let batch = rd(BLK_RD_BATCH).clamp(1, BLK_RD_SLOTS as u32);
        if self.rd_filled.wrapping_sub(rd(BLK_RD_COPIED)) >= batch {
            io::ring_other(BELL_BLK);
        }
    }
    fn recv(&mut self, rx: &mut [u8]) {
        let t0 = xfer_start(rx.len());
        self.run(rx.len(), |_| 0xFF, |i, b| rx[i] = b);
        xfer_end(t0);
    }
    fn now_us(&mut self) -> u64 {
        io::now_us()
    }
}

/// Data blocks (512 bytes and up) are timed: `DBG_SD_XFER_US` is the time
/// spent moving data on the bus, apart from commands, tokens, CRCs and busy.
#[inline(always)]
fn xfer_start(n: usize) -> u64 {
    if n >= 512 { io::now_us() } else { 0 }
}
#[inline(always)]
fn xfer_end(t0: u64) {
    if t0 != 0 {
        wr(
            DBG_SD_XFER_US,
            rd(DBG_SD_XFER_US).wrapping_add((io::now_us() - t0) as u32),
        );
    }
}

pub struct SdService {
    card: SdCard<BoardSd>,
    ram_end: u32,
    media_gen: u32,
    bad_requests: u32,
}

/// `DBG_SD_LAST_ERR`: the kind, and the byte some kinds carry, << 8.
fn err_code(e: Option<SdError>) -> u32 {
    match e {
        None => 0,
        Some(SdError::NoResponse) => 1,
        Some(SdError::R1(b)) => 2 | u32::from(b) << 8,
        Some(SdError::Timeout) => 3,
        Some(SdError::Crc) => 4,
        Some(SdError::Token(b)) => 5 | u32::from(b) << 8,
        Some(SdError::Write(b)) => 6 | u32::from(b) << 8,
        Some(SdError::Init) => 7,
        Some(SdError::Unsupported) => 8,
    }
}

impl SdService {
    /// Looks for a card at once (core 0, at boot), so one that is in is there
    /// when Linux probes; it runs at up to `hz` (`Config::sd_hz`).
    #[unsafe(link_section = ".text.cold.boot")]
    pub fn new(bus: BoardSd, hz: u32, ram_size: u32) -> Self {
        let mut card = SdCard::new(bus, hz);
        card.start();
        let mut s = SdService {
            card,
            ram_end: RAM_START.saturating_add(ram_size).min(RAM_MAX_END),
            media_gen: 0,
            bad_requests: 0,
        };
        s.publish();
        s
    }

    #[inline(never)]
    #[unsafe(link_section = ".text.sd_cold.publish")]
    fn publish(&mut self) {
        let n = self.card.sectors();
        wr(BLK_SECTORS_LO, n as u32);
        wr(BLK_SECTORS_HI, (n >> 32) as u32);
        wr(BLK_CLOCK, if n != 0 { self.card.bus.actual_hz } else { 0 });
        self.media_gen = self.media_gen.wrapping_add(1);
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
        wr(BLK_GEN, self.media_gen);
    }

    pub fn present(&self) -> bool {
        self.card.present()
    }

    /// The rate the card's bus runs at.
    pub fn clock(&self) -> u32 {
        self.card.bus.clock()
    }

    /// One pass: a request, if Linux posted one; otherwise the card check
    /// (about once a second, inside `poll`).
    pub fn poll(&mut self) {
        let req = rd(BLK_REQ);
        if req != rd(BLK_DONE) {
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            let t0 = io::now_us();
            let ok = self.request();
            wr(
                BLK_BUSY_US,
                rd(BLK_BUSY_US).wrapping_add((io::now_us() - t0) as u32),
            );
            wr(BLK_STATUS, u32::from(!ok));
            let st = &self.card.stats;
            wr(BLK_READS, st.reads);
            wr(BLK_WRITES, st.writes);
            wr(BLK_ERRORS, st.errors);
            wr(DBG_SD_CRC, st.crc_errors);
            wr(DBG_SD_REJECTS, st.write_rejects);
            wr(DBG_SD_TIMEOUTS, st.timeouts);
            wr(DBG_SD_FAILED, st.failed);
            wr(DBG_SD_INITS, st.inits);
            wr(DBG_SD_BUSY_MAX_US, st.busy_us_max);
            wr(DBG_SD_LAST_ERR, err_code(st.last_error));
            wr(DBG_SD_BAD_REQ, self.bad_requests);
            // the clock can drop to the default speed after CRC errors
            wr(BLK_CLOCK, self.card.bus.actual_hz);
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            wr(BLK_DONE, req);
            io::ring_other(BELL_BLK);
            return;
        }
        if self.card.poll() {
            self.publish();
            io::ring_other(BELL_BLK);
        }
        // a card that won't initialise says why (core1_stats)
        if !self.card.present() {
            wr(DBG_SD_INITS, self.card.stats.inits);
            wr(DBG_SD_TIMEOUTS, self.card.stats.timeouts);
            wr(DBG_SD_LAST_ERR, err_code(self.card.stats.last_error));
        }
    }

    fn request(&mut self) -> bool {
        let op = rd(BLK_OP);
        let nseg = rd(BLK_NSEG) as usize;
        let sector = u64::from(rd(BLK_SECTOR_LO)) | u64::from(rd(BLK_SECTOR_HI)) << 32;
        if (op != 1 && op != 2) || nseg == 0 || nseg > BLK_MAX_SEGS {
            self.bad_requests += 1;
            return false;
        }
        let mut raw = [(core::ptr::null_mut::<u8>(), 0usize); BLK_MAX_SEGS];
        let mut total = 0u32;
        for i in 0..nseg {
            let a = rd(BLK_SEGS + 8 * i);
            let l = rd(BLK_SEGS + 8 * i + 4);
            let bad = a < RAM_START
                || l == 0
                || !l.is_multiple_of(512)
                || a.checked_add(l).is_none_or(|end| {
                    end > self.ram_end
                        || (op == 1
                            && raw[..i].iter().any(|&(p, pl)| {
                                let pa = p as u32;
                                a < pa + pl as u32 && pa < end
                            }))
                });
            if bad {
                self.bad_requests += 1;
                return false;
            }
            raw[i] = (a as *mut u8, l as usize);
            total = total.wrapping_add(l);
        }
        wr(BLK_BYTES, rd(BLK_BYTES).wrapping_add(total));
        match op {
            1 => {
                let mut segs: [&mut [u8]; BLK_MAX_SEGS] = core::array::from_fn(|i| {
                    if i < nseg {
                        // SAFETY: non-overlapping buffers in Linux's RAM (checked
                        // above) that Linux leaves alone until the request is done.
                        unsafe { core::slice::from_raw_parts_mut(raw[i].0, raw[i].1) }
                    } else {
                        &mut []
                    }
                });
                self.card.read_segs(sector, &mut segs[..nseg])
            }
            2 => {
                let ro: [&[u8]; BLK_MAX_SEGS] = core::array::from_fn(|i| {
                    if i < nseg {
                        // SAFETY: validated buffers in Linux's RAM (read-only).
                        unsafe { core::slice::from_raw_parts(raw[i].0, raw[i].1) }
                    } else {
                        &[]
                    }
                });
                self.card.write_segs(sector, &ro[..nseg])
            }
            _ => false,
        }
    }
}
