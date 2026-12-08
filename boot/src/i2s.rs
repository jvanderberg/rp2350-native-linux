//! I2S audio test tone for setup (`setup::run`): Standard Philips I2S
//! (16-bit stereo, 32 BCLKs per frame) on any three pins `[LRC, BCLK, DIN]`
//! within one 32-GPIO PIO window (e.g. a MAX98357A amplifier module).
//!
//! Uses PIO0's SM0 and DMA channel 6 while setup runs (core 1 has not
//! started yet); stops DMA, resets PIO0 and releases the pins on return.
//!
//! Timing: 1 BCLK = 4 PIO cycles (2 low, 2 high -> exact 50% duty cycle).
//! `BCLK` is side-set, `DIN` is `out`, `LRC` is `set`, so the three pins
//! need not be adjacent. At 32 kHz (128 PIO cycles per frame, 4.096 MHz PIO
//! tick), every CPU preset in `board::CPU_PRESETS` divides cleanly with zero
//! frequency error, and 32 samples per cycle give an exact 1000 Hz sine wave
//! in a 128-byte ring buffer (`RING_SIZE = 7`, DMA `ENDLESS` mode).

use core::sync::atomic::{Ordering, fence};

use crate::config;
use crate::io::{rd, wr};
use crate::pins;
use rp235x_hal as hal;

const PIO0: usize = 0x5020_0000;
const PIO_CTRL: usize = PIO0;
const PIO_TXF0: usize = PIO0 + 0x010;
const SET: usize = 0x2000;
const CLR: usize = 0x3000;

/// SHIFTCTRL: autopull at 32 bits (PULL_THRESH = 0), MSB first (OUT_SHIFTDIR = 0),
/// TX FIFO joined (8 words).
const SHIFT_I2S: u32 = 1 << 17 | 1 << 30;
const CTRL_SM0_EN: u32 = 1 << 0;
const CTRL_SM0_RESTART: u32 = 1 << 4;
const CTRL_SM0_CLKDIV_RESTART: u32 = 1 << 8;

/// DMA channel 6 (0-1 display, 2 radio, 3-4 SD card, 5 display stream, 7 the
/// kernel's display copy (rp2350-glass.c), 12-15 Linux's PIO).
const DMA_CH: usize = 6;
const DMA: usize = 0x5000_0000;
const CH_BASE: usize = DMA + 0x40 * DMA_CH;
const CH_READ_ADDR: usize = CH_BASE;
const CH_WRITE_ADDR: usize = CH_BASE + 0x04;
const CH_TRANS_COUNT: usize = CH_BASE + 0x08;
const CH_CTRL_TRIG: usize = CH_BASE + 0x0c;
const CH_AL1_CTRL: usize = CH_BASE + 0x10;
const DMA_CHAN_ABORT: usize = DMA + 0x464;
const DREQ_PIO0_TX0: u32 = 0;
/// MODE ENDLESS (RP2350 datasheet 12.6.10).
const TRANS_ENDLESS: u32 = 0xf << 28 | 1;
/// CTRL: enable, 32-bit words, read increment, 128-byte read ring (2^7),
/// chained to self (no chain), paced by PIO0 SM0 TX, no interrupt.
const DMA_CTRL: u32 =
    1 | 2 << 2 | 1 << 4 | 7 << 8 | (DMA_CH as u32) << 13 | DREQ_PIO0_TX0 << 17 | 1 << 23;

/// Sample rate: 32 samples per cycle = 1000.000 Hz.
pub const SAMPLE_HZ: u32 = 32_000;
/// 32 BCLKs per stereo frame x 4 PIO cycles per BCLK = 128 cycles per sample.
const PIO_HZ: u32 = SAMPLE_HZ * 128;

/// One cycle of a 1000 Hz sine wave at 32 kHz, peak 1600 (~-26 dBFS,
/// comfortable volume on a 3 W MAX98357A).
const SINE_1KHZ: [i16; 32] = [
    0, 312, 612, 889, 1131, 1330, 1478, 1569, 1600, 1569, 1478, 1330, 1131, 889, 612, 312, 0, -312,
    -612, -889, -1131, -1330, -1478, -1569, -1600, -1569, -1478, -1330, -1131, -889, -612, -312,
];

/// 128-byte aligned stereo buffer in SRAM (core 0's stack) for the DMA ring.
#[repr(align(128))]
struct ToneBuf([u32; 32]);

fn reset_pio0(resets: &mut hal::pac::RESETS) {
    resets.reset().modify(|_, w| w.pio0().set_bit());
    resets.reset().modify(|_, w| w.pio0().clear_bit());
    while !resets.reset_done().read().pio0().bit() {}
}

/// Configure SM0 on the PIO block at `pio` (PIO0 or PIO2) for standard Philips
/// I2S TX at `SAMPLE_HZ` (32 kHz) on `[LRC, BCLK, DIN]`, flushing its TX FIFO
/// and leaving SM0 paused ready to enable once DMA is started.
pub fn setup_sm0(pio: usize, func: u32, sys_hz: u32, i2s: [u8; 3]) {
    let [lrc, bclk, din] = i2s;
    let base = config::i2s_pio_base(i2s);
    let (rlrc, rbclk, rdin) = (lrc - base, bclk - base, din - base);

    // Standard Philips I2S: 16-bit stereo, MSB first, 1-BCLK delay after LRC
    // edge. BCLK is side-set (1 bit, mandatory), DIN is out, LRC is set.
    let program = pio::pio_asm!(
        ".side_set 1"
        ".wrap_target"
        "bitloop_l:"
        "out pins, 1       side 0 [1]"
        "jmp x-- bitloop_l side 1 [1]"
        "out pins, 1       side 0"
        "set pins, 1       side 0"
        "set x, 14         side 1 [1]"
        "bitloop_r:"
        "out pins, 1       side 0 [1]"
        "jmp x-- bitloop_r side 1 [1]"
        "out pins, 1       side 0"
        "set pins, 0       side 0"
        "set x, 14         side 1 [1]"
        ".wrap"
    );

    wr(pio + CLR, CTRL_SM0_EN);
    wr(pio + 0x168, u32::from(base)); // GPIOBASE
    for (i, &w) in program.program.code.iter().enumerate() {
        wr(pio + 0x048 + 4 * i, u32::from(w)); // INSTR_MEM
    }
    let div256 = (u64::from(sys_hz) * 256 + u64::from(PIO_HZ) / 2) / u64::from(PIO_HZ);
    wr(pio + 0x0c8, (div256 as u32) << 8); // SM0_CLKDIV
    wr(
        pio + 0x0cc, // SM0_EXECCTRL
        u32::from(program.program.wrap.source) << 12 | u32::from(program.program.wrap.target) << 7,
    );
    // Toggle FJOIN_TX to flush any stale words left in TXF0 across standby/wake.
    wr(pio + 0x0d0, 0);
    wr(pio + 0x0d0, SHIFT_I2S); // SM0_SHIFTCTRL

    // Drive all three pins low as outputs before connecting them to the PIO block.
    for p in [rlrc, rbclk, rdin] {
        wr(pio + 0x0dc, u32::from(p) << 5 | 1 << 26); // SM0_PINCTRL
        wr(pio + 0x0d8, 0xe000); // set pins, 0
        wr(pio + 0x0d8, 0xe081); // set pindirs, 1
    }
    for p in i2s {
        pins::set_pull(p, false, false);
        pins::set_function(p, func);
    }

    // OUT = DIN (1 pin), SET = LRC (1 pin), SIDESET = BCLK (1 pin).
    wr(
        pio + 0x0dc,
        u32::from(rdin)
            | u32::from(rlrc) << 5
            | u32::from(rbclk) << 10
            | 1 << 20
            | 1 << 26
            | 1 << 29,
    );
    wr(pio + SET, CTRL_SM0_RESTART | CTRL_SM0_CLKDIV_RESTART);
    // Start at the last instruction (`set x, 14 side 1 [1]`) with LRC=0 so
    // the very first frame begins cleanly on a Left-channel boundary.
    let entry = (program.program.code.len() - 1) as u32;
    wr(pio + 0x0d8, entry);
}

/// Play a continuous 1000 Hz sine wave on `i2s` (`[LRC, BCLK, DIN]`) while
/// `keep_going` returns true. Stops DMA, resets PIO0 and releases the pins
/// before returning.
///
/// Never inlined: keeps the 128-byte aligned tone buffer off `setup::run`'s
/// stack frame when not running.
#[inline(never)]
pub fn test_tone(
    resets: &mut hal::pac::RESETS,
    sys_hz: u32,
    i2s: [u8; 3],
    mut keep_going: impl FnMut() -> bool,
) {
    // Pack the same 16-bit sample into both Left (upper) and Right (lower)
    // halves so MAX98357A plays it regardless of its SD_MODE channel selection.
    let mut buf = ToneBuf([0; 32]);
    for (slot, &s) in buf.0.iter_mut().zip(SINE_1KHZ.iter()) {
        let u = u32::from(s as u16);
        *slot = (u << 16) | u;
    }
    fence(Ordering::SeqCst);

    reset_pio0(resets);
    resets.reset().modify(|_, w| w.dma().clear_bit());
    while !resets.reset_done().read().dma().bit() {}

    setup_sm0(PIO0, pins::FUNC_PIO0, sys_hz, i2s);

    // Start DMA feeding PIO0 TXF0 endlessly around the 128-byte sine ring.
    wr(CH_READ_ADDR, buf.0.as_ptr() as u32);
    wr(CH_WRITE_ADDR, PIO_TXF0 as u32);
    wr(CH_TRANS_COUNT, TRANS_ENDLESS);
    wr(CH_CTRL_TRIG, DMA_CTRL);

    wr(PIO_CTRL + SET, CTRL_SM0_EN);

    while keep_going() {}

    // Stop DMA first (RP2350-E5: disable channel before abort), then PIO0.
    wr(CH_AL1_CTRL, DMA_CTRL & !1);
    wr(DMA_CHAN_ABORT, 1 << DMA_CH);
    while rd(DMA_CHAN_ABORT) & (1 << DMA_CH) != 0 {}

    wr(PIO_CTRL + CLR, CTRL_SM0_EN);
    reset_pio0(resets);
    for p in i2s {
        pins::release(p);
    }
}
