//! The DMA control list that feeds the HSTX a whole frame, over and over,
//! with no CPU: two channels, `CH_CTRL` and `CH_DATA`.
//!
//! - `CH_CTRL` copies one 16-byte block of the list into `CH_DATA`'s
//!   CTRL, READ_ADDR, WRITE_ADDR and TRANS_COUNT_TRIG (alias 1, a write
//!   ring of 16 bytes), which starts `CH_DATA`.
//! - `CH_DATA` sends that block's words to the HSTX FIFO (paced by its
//!   DREQ) and, when done, chains back to `CH_CTRL` for the next block.
//! - A frame: the vertical front porch, the sync, the back porch (copies
//!   of the blanking line, `area::BLANK`), then the active lines eight at a
//!   time from the ring's two halves in turn, then a last block that copies
//!   the list's address back into `CH_CTRL`'s READ_ADDR.
//!
//! The blocks of the sync, the back porch and every active part raise
//! DMA_IRQ_0 when done (core 1's `video::isr`). By then `CH_CTRL` has
//! loaded the next block, so its READ_ADDR points at the block after that
//! (`target`): the active part due two blocks on, whose half of the ring the
//! block just done has freed. That one is drawn now.

use crate::hstx::BLANK_WORDS;
use crate::mode::Mode;
use crate::render::LINES_PER_BLOCK;

pub const CH_CTRL: u32 = 0;
pub const CH_DATA: u32 = 1;

// CTRL_TRIG fields (RP2350 datasheet 12.6.10)
pub const EN: u32 = 1 << 0;
pub const HIGH_PRIORITY: u32 = 1 << 1;
pub const SIZE_WORD: u32 = 2 << 2;
pub const INCR_READ: u32 = 1 << 4;
pub const INCR_WRITE: u32 = 1 << 6;
pub const fn ring_size(bits: u32) -> u32 {
    bits << 8
}
pub const RING_WRITE: u32 = 1 << 12;
pub const fn chain_to(ch: u32) -> u32 {
    ch << 13
}
pub const fn treq(t: u32) -> u32 {
    t << 17
}
pub const IRQ_QUIET: u32 = 1 << 23;
pub const BUSY: u32 = 1 << 26;
pub const TREQ_HSTX: u32 = 52;
pub const TREQ_PERMANENT: u32 = 63;

/// The control channel's CTRL: a 4-word block into the data channel's
/// alias 1 each time it is triggered (its own CHAIN_TO: no chain).
pub const CTRL_CHANNEL: u32 =
    EN | HIGH_PRIORITY | SIZE_WORD | INCR_READ | INCR_WRITE | ring_size(4) | RING_WRITE | chain_to(CH_CTRL) | treq(TREQ_PERMANENT) | IRQ_QUIET;

const DATA: u32 = EN | HIGH_PRIORITY | SIZE_WORD | INCR_READ | chain_to(CH_CTRL) | treq(TREQ_HSTX);
const WRAP_CTRL: u32 = EN | SIZE_WORD | chain_to(CH_CTRL) | treq(TREQ_PERMANENT) | IRQ_QUIET;

/// The first active block (after the front porch, the sync and the back porch).
pub const FIRST_ACTIVE: usize = 3;

/// Where things are, as the DMA sees them.
#[derive(Clone, Copy)]
pub struct Addrs {
    pub list: u32,
    pub blank: u32,
    pub wrap: u32,
    pub ring: u32,
    pub hstx_fifo: u32,
    /// `CH_CTRL`'s READ_ADDR register.
    pub ctrl_read_addr: u32,
}

/// Active blocks in a frame.
#[inline(always)]
pub const fn active_blocks(m: &Mode) -> usize {
    m.height() / LINES_PER_BLOCK
}

/// Blocks in the list.
pub const fn blocks(m: &Mode) -> usize {
    FIRST_ACTIVE + active_blocks(m) + 1
}

/// The list for `m` into `out` (at least `blocks(m)` long); the word for
/// `Addrs::wrap` is `a.list`.
pub fn build(m: &Mode, a: &Addrs, out: &mut [[u32; 4]]) {
    let w = BLANK_WORDS as u32;
    let line = |n: u16| u32::from(n) * w;
    let slot = crate::area::slot_bytes(m.width()) as u32;
    let fifo = a.hstx_fifo;
    out[0] = [DATA | IRQ_QUIET, a.blank, fifo, line(m.v.front)];
    let on = a.blank + 4 * w * crate::area::BLANK_OFF_LINES as u32;
    out[1] = [DATA, on, fifo, line(m.v.sync)];
    out[2] = [DATA, a.blank, fifo, line(m.v.back)];
    let n = active_blocks(m);
    for k in 0..n {
        let half = (k % 2) as u32 * LINES_PER_BLOCK as u32 * slot;
        out[FIRST_ACTIVE + k] = [DATA, a.ring + half, fifo, LINES_PER_BLOCK as u32 * slot / 4];
    }
    out[FIRST_ACTIVE + n] = [WRAP_CTRL, a.wrap, a.ctrl_read_addr, 1];
}

/// The block `CH_CTRL` loads next, from its READ_ADDR.
#[inline(always)]
pub fn target(ctrl_read_addr: u32, list: u32) -> usize {
    (ctrl_read_addr.wrapping_sub(list) / 16) as usize
}

/// The active part block `b` is, if it is one.
#[inline(always)]
pub fn active_part(m: &Mode, b: usize) -> Option<usize> {
    let k = b.checked_sub(FIRST_ACTIVE)?;
    (k < active_blocks(m)).then_some(k)
}

/// Byte offset in the ring of the slot for line `i` of active part `k`.
#[inline(always)]
pub fn slot_offset(m: &Mode, k: usize, i: usize) -> usize {
    ((k % 2) * LINES_PER_BLOCK + i) * crate::area::slot_bytes(m.width())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area;
    use crate::hstx::{self, CMD_NOP, CMD_RAW_REPEAT, CMD_TMDS};
    use crate::mode::MODES;
    use std::vec;
    use std::vec::Vec;

    /// A memory of words at fake addresses, for the simulated DMA.
    struct Mem {
        base: u32,
        words: Vec<u32>,
    }
    impl Mem {
        fn rd(&self, a: u32) -> u32 {
            self.words[((a - self.base) / 4) as usize]
        }
    }

    /// Runs the two channels as the hardware does, until `want` words have
    /// gone to the FIFO; returns them and, per word, the block whose IRQ
    /// fired just after it (with `CH_CTRL`'s READ_ADDR at the time).
    fn run(mem: &Mem, a: &Addrs, want: usize) -> (Vec<u32>, Vec<(usize, u32)>) {
        let mut fifo = Vec::new();
        let mut irqs = Vec::new();
        let mut ctrl_read = a.list;
        loop {
            // CH_CTRL: four words into alias 1; the last one triggers CH_DATA
            let b = target(ctrl_read, a.list);
            let blk: Vec<u32> = (0..4).map(|i| mem.rd(ctrl_read + 4 * i)).collect();
            ctrl_read += 16;
            let (ctrl, mut read, write, count) = (blk[0], blk[1], blk[2], blk[3]);
            assert!(ctrl & EN != 0);
            for _ in 0..count {
                let v = mem.rd(read);
                if write == a.hstx_fifo {
                    fifo.push(v);
                } else {
                    assert_eq!(write, a.ctrl_read_addr);
                    ctrl_read = v;
                }
                if ctrl & INCR_READ != 0 {
                    read += 4;
                }
            }
            if ctrl & IRQ_QUIET == 0 {
                // CH_DATA chains to CH_CTRL, which loads the next block
                // before the handler reads its READ_ADDR
                irqs.push((b, ctrl_read + 16));
            }
            assert_eq!((ctrl >> 13) & 15, CH_CTRL);
            if fifo.len() >= want {
                return (fifo, irqs);
            }
        }
    }

    /// One frame's lines from the FIFO words: per line, whether VSYNC was
    /// in its pulse and the ring slot its pixels came from (None: blank).
    fn lines(m: &crate::mode::Mode, words: &[u32], ring: u32, slots: &[u32]) -> Vec<(bool, Option<usize>)> {
        let mut out = Vec::new();
        let mut i = 0;
        let mut px = 0;
        let mut vs = false;
        let mut slot = None;
        let pulse_v = |w: u32| ((w & 0x3ff) == 0x154 || (w & 0x3ff) == 0x2ab) == m.v.positive;
        while i < words.len() {
            let w = words[i];
            match w & 0xf000 {
                CMD_RAW_REPEAT => {
                    if px == 0 {
                        vs = pulse_v(words[i + 1]);
                    }
                    px += w & 0xfff;
                    i += 2;
                }
                CMD_TMDS => {
                    let n = (w & 0xfff) as usize;
                    // the slot is told by its first pixel word, which holds its address
                    let tag = words[i + 1];
                    slot = slots.iter().position(|&s| s == tag);
                    assert!(slot.is_some(), "pixels not from a slot: {tag:#x} (ring {ring:#x})");
                    px += n as u32;
                    i += 1 + n / 4;
                }
                CMD_NOP => i += 1,
                c => panic!("command {c:#x}"),
            }
            if px == m.h.total() {
                out.push((vs, slot.take()));
                px = 0;
            }
            assert!(px < m.h.total() || px == 0);
        }
        out
    }

    #[test]
    fn a_frame_is_the_mode() {
        for m in &MODES {
            let base = 0x2000_0000;
            let mut words = vec![0u32; area::SIZE as usize / 4];
            let a = Addrs {
                list: base + area::LIST as u32,
                blank: base + area::BLANK as u32,
                wrap: base + area::WRAP as u32,
                ring: base + area::RING as u32,
                hstx_fifo: 0x5060_0004,
                ctrl_read_addr: 0x5000_0000,
            };
            let mut list = vec![[0u32; 4]; blocks(m)];
            build(m, &a, &mut list);
            for (k, b) in list.iter().enumerate() {
                for (j, &v) in b.iter().enumerate() {
                    words[area::LIST / 4 + 4 * k + j] = v;
                }
            }
            words[area::WRAP / 4] = a.list;
            for l in 0..area::BLANK_OFF_LINES {
                words[area::BLANK / 4 + l * 7..][..7].copy_from_slice(&hstx::blank_line(m, false));
            }
            for l in 0..area::BLANK_ON_LINES {
                words[area::BLANK / 4 + (area::BLANK_OFF_LINES + l) * 7..][..7].copy_from_slice(&hstx::blank_line(m, true));
            }
            let mut slots = Vec::new();
            for s in 0..2 * LINES_PER_BLOCK {
                let off = area::RING + s * area::slot_bytes(m.width());
                words[off / 4..][..7].copy_from_slice(&hstx::active_header(m));
                // each slot's first pixel word: its own address
                let tag = base + off as u32;
                words[off / 4 + 7] = tag;
                slots.push(tag);
            }
            let mem = Mem { base, words };
            let per_frame: usize = (m.v.total() - u32::from(m.v.active)) as usize * 7
                + m.height() * area::slot_bytes(m.width()) / 4;
            let (fifo, irqs) = run(&mem, &a, 2 * per_frame);
            assert_eq!(fifo.len(), 2 * per_frame, "{}", m.name);
            let ls = lines(m, &fifo, a.ring, &slots);
            assert_eq!(ls.len() as u32, 2 * m.v.total(), "{}", m.name);
            let (front, sync, back) = (usize::from(m.v.front), usize::from(m.v.sync), usize::from(m.v.back));
            for (n, &(vs, slot)) in ls.iter().enumerate() {
                let y = n % m.v.total() as usize;
                assert_eq!(vs, (front..front + sync).contains(&y), "{} line {}", m.name, y);
                let blank = front + sync + back;
                if y < blank {
                    assert_eq!(slot, None, "{} line {}", m.name, y);
                } else {
                    let l = y - blank;
                    assert_eq!(slot, Some(((l / LINES_PER_BLOCK) % 2) * LINES_PER_BLOCK + l % LINES_PER_BLOCK));
                }
            }
            // the handler draws each active part once, while the other half shows
            let mut drawn = Vec::new();
            for &(done, ctrl_read) in &irqs[..irqs.len() / 2] {
                let t = target(ctrl_read, a.list);
                assert_eq!(t, done + 2);
                if let Some(k) = active_part(m, t) {
                    drawn.push(k);
                }
            }
            assert_eq!(drawn, (0..active_blocks(m)).collect::<Vec<_>>(), "{}", m.name);
        }
    }
}
