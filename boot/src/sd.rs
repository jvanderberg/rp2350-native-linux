//! The SD card for Linux (linux/drivers/rp2350/rp2350-sd.c):
//! the card on SPI0 or SPI1, on the pins the board config gives (MISO,
//! pulled up; the chip select, a GPIO; SCK; MOSI), run by `sdcard`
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
/// The block's data and status registers, set by `BoardSd::new` (before
/// core 1 runs; read only after).
static mut SSPDR: *mut u32 = (SPI1_BASE + SSPDR_OFF) as *mut u32;
static mut SSPSR: *const u32 = (SPI1_BASE + SSPSR_OFF) as *const u32;
const SR_TNF: u32 = 1 << 1;
const SR_RNE: u32 = 1 << 2;
const SR_BSY: u32 = 1 << 4;
const FIFO: usize = 8;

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
/// out of Linux's buffer (PSRAM, see `FF`) by core 1 before the DMA sends
/// it. A piece, not a block: core 1's RAM has no 512 bytes to spare.
static mut TX_PIECE: [u8; TX_PIECE_LEN] = [0; TX_PIECE_LEN];
const TX_PIECE_LEN: usize = 128;

/// A read slot holds one data block.
const RD_SLOT_LEN: usize = 512;

/// Linux's RAM: the only place request buffers may be.
const RAM_START: u32 = 0x1140_0000;
const RAM_END: u32 = 0x11c0_0000;

/// The card's pins: MISO, CS, SCK, MOSI (config.rs `sd`).
#[derive(Clone, Copy)]
pub struct SdPins(pub [u8; 4]);

pub struct BoardSd {
    base: usize,
    cs: u8,
    peri_hz: u32,
    /// The rate the PL022 really runs at (clk_peri over its dividers)
    actual_hz: u32,
    /// Read blocks handed to Linux (`BLK_RD_FILLED`), and the CRC of the
    /// one in the slot being filled
    rd_filled: u32,
    rd_crc: u16,
    /// The SPI block (0 or 1), for the DMA's DREQs
    block: usize,
}

impl BoardSd {
    /// The SPI block of the pins (config.rs checked they share one), reset
    /// and set up at 400 kHz, and the pins on it.
    pub fn new(p: SdPins, resets: &mut hal::pac::RESETS, peri_hz: u32) -> Self {
        let [miso, cs, sck, mosi] = p.0;
        let block = pins::spi_block(sck);
        let base = if block == 0 { SPI0_BASE } else { SPI1_BASE };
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
        // SAFETY: core 0, before core 1 runs; read only from then on.
        unsafe {
            SSPDR = (base + SSPDR_OFF) as *mut u32;
            SSPSR = (base + SSPSR_OFF) as *const u32;
        }
        let mut b = BoardSd {
            base,
            cs,
            peri_hz,
            actual_hz: 0,
            rd_filled: rd(BLK_RD_FILLED),
            rd_crc: 0,
            block: usize::from(block),
        };
        // the DMA block, for data blocks (out of reset only: the display
        // may already be using it)
        resets.reset().modify(|_, w| w.dma().clear_bit());
        while !resets.reset_done().read().dma().bit() {}
        b.actual_hz = b.set_baudrate(400_000);
        wr(base + SSPCR0, (rd(base + SSPCR0) & !0xff) | CR0_DSS_8);
        wr(base + SSPDMACR, 3);
        wr(base + SSPCR1, rd(base + SSPCR1) | CR1_SSE);
        pins::output(cs, true);
        pins::set_function(miso, pins::FUNC_SPI);
        pins::set_pull(miso, true, false);
        for p in [sck, mosi] {
            pins::set_function(p, pins::FUNC_SPI);
            pins::set_pull(p, false, false);
        }
        b
    }

    /// The card's pins back to how reset left them (after a test in setup).
    pub fn release(p: SdPins) {
        for pin in p.0 {
            pins::release(pin);
        }
    }

    // SPDX-SnippetBegin
    // SPDX-SnippetCopyrightText: Copyright (c) 2021-2024 The rp-rs Developers
    // SPDX-License-Identifier: MIT OR Apache-2.0
    /// rp235x-hal's `Spi::set_baudrate` (spi.rs), on this block's registers.
    fn set_baudrate(&mut self, baudrate: u32) -> u32 {
        let freq_in = self.peri_hz;
        let mut prescale: u8 = u8::MAX;
        let mut postdiv: u8 = 0;

        // Find smallest prescale value which puts output frequency in range of
        // post-divide. Prescale is an even number from 2 to 254 inclusive.
        for prescale_option in (2u32..=254).step_by(2) {
            // We need to use an saturating_mul here because with a high baudrate certain invalid prescale
            // values might not fit in u32. However we can be sure those values exceed the max sys_clk frequency
            // So clamping a u32::MAX is fine here...
            if freq_in < ((prescale_option + 2) * 256).saturating_mul(baudrate) {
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

        wr(self.base + SSPCPSR, u32::from(prescale));
        wr(
            self.base + SSPCR0,
            (rd(self.base + SSPCR0) & !(0xff << CR0_SCR_LSB)) | u32::from(postdiv) << CR0_SCR_LSB,
        );

        // Return the frequency we were able to achieve
        freq_in / (prescale as u32 * (1 + postdiv as u32))
    }
    // SPDX-SnippetEnd

    #[inline(always)]
    fn run(n: usize, mut tx: impl FnMut(usize) -> u8, mut rx: impl FnMut(usize, u8)) {
        // SAFETY: the block's data and status registers; the block is ours,
        // and the pointers were set before core 1 started.
        unsafe {
            let (dr, sr_reg) = (SSPDR, SSPSR);
            while sr_reg.read_volatile() & SR_RNE != 0 {
                let _ = dr.read_volatile();
            }
            let (mut sent, mut got) = (0, 0);
            while got < n {
                let sr = sr_reg.read_volatile();
                if sent < n && sent - got < FIFO && sr & SR_TNF != 0 {
                    dr.write_volatile(u32::from(tx(sent)));
                    sent += 1;
                }
                if sr & SR_RNE != 0 {
                    rx(got, dr.read_volatile() as u8);
                    got += 1;
                }
            }
            while sr_reg.read_volatile() & SR_BSY != 0 {}
        }
    }

    /// `n` bytes by DMA: from `tx` (or 0xFF bytes), into `rx` (or nowhere);
    /// returns the CRC-16 of the bytes sent (`sniff_tx`) or received.
    /// Both buffers must be in memory the DMA reads or writes coherently
    /// with the CPUs: SRAM, or (read only) PSRAM through the XIP cache.
    /// `seed`: the sniffer's CRC starts again (else it runs on from the
    /// last transfer, for a block sent in pieces).
    fn dma_block(
        &self,
        tx: Option<*const u8>,
        rx: Option<*mut u8>,
        n: usize,
        sniff_tx: bool,
        seed: bool,
    ) -> u16 {
        // SAFETY: the SPI's data and status registers, the DMA's TX_CH and
        // RX_CH and the sniffer (ours); the buffers are the caller's.
        unsafe {
            let (dr, sr_reg) = (SSPDR, SSPSR);
            while sr_reg.read_volatile() & SR_RNE != 0 {
                let _ = dr.read_volatile();
            }
            if seed {
                wr(DMA_SNIFF_DATA, 0);
            }
            wr(
                DMA_SNIFF_CTRL,
                sniff_ctrl(if sniff_tx { TX_CH } else { RX_CH }),
            );
            let sink = core::ptr::addr_of_mut!(SINK);
            wr(dma_ch(RX_CH, CH_READ_ADDR), dr as u32);
            wr(dma_ch(RX_CH, CH_WRITE_ADDR), rx.unwrap_or(sink) as u32);
            wr(dma_ch(RX_CH, CH_TRANS_COUNT), n as u32);
            wr(dma_ch(TX_CH, CH_READ_ADDR), tx.unwrap_or(&FF) as u32);
            wr(dma_ch(TX_CH, CH_WRITE_ADDR), dr as u32);
            wr(dma_ch(TX_CH, CH_TRANS_COUNT), n as u32);
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            // RX first, so nothing the SPI receives is missed
            wr(
                dma_ch(RX_CH, CH_CTRL_TRIG),
                dma_ctrl(
                    RX_CH,
                    DREQ_SPI_RX[self.block],
                    false,
                    rx.is_some(),
                    !sniff_tx,
                ),
            );
            wr(
                dma_ch(TX_CH, CH_CTRL_TRIG),
                dma_ctrl(
                    TX_CH,
                    DREQ_SPI_TX[self.block],
                    tx.is_some(),
                    false,
                    sniff_tx,
                ),
            );
            let t0 = io::now_us();
            while rd(dma_ch(RX_CH, CH_CTRL_TRIG)) & DMA_BUSY != 0
                || rd(dma_ch(TX_CH, CH_CTRL_TRIG)) & DMA_BUSY != 0
            {
                if io::now_us() - t0 > BLOCK_TIMEOUT_US {
                    wr(DMA_CHAN_ABORT, 1 << TX_CH | 1 << RX_CH);
                    while rd(DMA_CHAN_ABORT) & (1 << TX_CH | 1 << RX_CH) != 0 {}
                    break;
                }
            }
            while sr_reg.read_volatile() & SR_BSY != 0 {}
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            let crc = rd(DMA_SNIFF_DATA) as u16;
            wr(DMA_SNIFF_CTRL, 0);
            crc
        }
    }
}

impl BoardSd {
    /// A data block of a request from Linux, which takes read blocks
    /// through the slots
    fn slot_block(&self, buf: &[u8]) -> bool {
        buf.len() == RD_SLOT_LEN
            && (RAM_START..RAM_END).contains(&(buf.as_ptr() as u32))
            && rd(BLK_RD_ON) == 1
    }
}

impl sdcard::SdBus for BoardSd {
    fn set_hz(&mut self, hz: u32) {
        self.actual_hz = self.set_baudrate(hz);
    }
    fn select(&mut self, on: bool) {
        pins::set(self.cs, !on);
    }
    fn transfer(&mut self, buf: &mut [u8]) {
        let p = buf.as_mut_ptr();
        // SAFETY: `i` < buf.len(); a byte is read before it is overwritten.
        Self::run(
            buf.len(),
            |i| unsafe { p.add(i).read() },
            |i, b| unsafe { p.add(i).write(b) },
        );
    }
    fn send(&mut self, tx: &[u8]) {
        let t0 = xfer_start(tx.len());
        Self::run(tx.len(), |i| tx[i], |_, _| {});
        xfer_end(t0);
    }
    fn send_block(&mut self, blk: &[u8]) -> u16 {
        // Out of Linux's buffer (PSRAM) into SRAM first, so the DMA reads
        // no PSRAM (see `FF`). The CRC is the copy's, the sniffer's as the
        // DMA sends it: Linux may write the buffer meanwhile (a process
        // woken while it is swapped out), and the CRC is of what the card got.
        let t0 = xfer_start(blk.len());
        let mut crc = 0;
        for (i, piece) in blk.chunks(TX_PIECE_LEN).enumerate() {
            // SAFETY: core 1's own buffer; the DMA is done with the last piece.
            let tx = unsafe { &mut *core::ptr::addr_of_mut!(TX_PIECE) };
            tx[..piece.len()].copy_from_slice(piece);
            // the sniffer's CRC runs on from piece to piece
            crc = self.dma_block(Some(tx.as_ptr()), None, piece.len(), true, i == 0);
        }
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
            // the card's registers and status, into core 1's own buffers;
            // or a kernel without the slots (BLK_RD_ON 0): straight in
            self.recv(buf);
            return crc16(buf);
        }
        // a slot Linux has copied (the card waits meanwhile: no clock)
        if self.rd_filled.wrapping_sub(rd(BLK_RD_COPIED)) >= BLK_RD_SLOTS as u32 {
            wr(DBG_SD_SLOT_WAITS, rd(DBG_SD_SLOT_WAITS).wrapping_add(1));
            while self.rd_filled.wrapping_sub(rd(BLK_RD_COPIED)) >= BLK_RD_SLOTS as u32 {
                // Linux writes flash with interrupts off, and waits for
                // core 1 to park: it can't copy until then
                if io::PARK_REQ.load(core::sync::atomic::Ordering::Acquire) {
                    io::serve_park();
                }
            }
        }
        let slot = BLK_RD_SLOT + RD_SLOT_LEN * (self.rd_filled as usize % BLK_RD_SLOTS);
        let t0 = xfer_start(RD_SLOT_LEN);
        let crc = self.dma_block(None, Some(slot as *mut u8), RD_SLOT_LEN, false, true);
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
        io::ring_other(BELL_BLK);
    }
    fn recv(&mut self, rx: &mut [u8]) {
        let t0 = xfer_start(rx.len());
        Self::run(rx.len(), |_| 0xFF, |i, b| rx[i] = b);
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
    /// when Linux probes.
    pub fn new(bus: BoardSd) -> Self {
        let mut card = SdCard::new(bus, sdcard::HIGH_HZ);
        card.start();
        let mut s = SdService {
            card,
            media_gen: 0,
            bad_requests: 0,
        };
        s.publish();
        s
    }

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
        if nseg == 0 || nseg > BLK_MAX_SEGS {
            self.bad_requests += 1;
            return false;
        }
        let mut segs: [&mut [u8]; BLK_MAX_SEGS] = Default::default();
        for (i, s) in segs.iter_mut().enumerate().take(nseg) {
            let a = rd(BLK_SEGS + 8 * i);
            let l = rd(BLK_SEGS + 8 * i + 4);
            if a < RAM_START
                || l == 0
                || !l.is_multiple_of(512)
                || a.checked_add(l).is_none_or(|e| e > RAM_END)
            {
                self.bad_requests += 1;
                return false;
            }
            // SAFETY: a buffer in Linux's RAM (checked above) that Linux
            // leaves alone until the request is done.
            *s = unsafe { core::slice::from_raw_parts_mut(a as *mut u8, l as usize) };
            wr(BLK_BYTES, rd(BLK_BYTES).wrapping_add(l));
        }
        match op {
            1 => self.card.read_segs(sector, &mut segs[..nseg]),
            2 => {
                let ro: [&[u8]; BLK_MAX_SEGS] = core::array::from_fn(|i| &*segs[i]);
                self.card.write_segs(sector, &ro[..nseg])
            }
            _ => false,
        }
    }
}
