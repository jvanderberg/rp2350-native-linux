//! The PIO text path: instead of core 1 drawing pixels, it writes a short
//! stream of words per line, and a PIO state machine turns them into the
//! HSTX's whole line, header and pixels, which the DMA moves to the HSTX.
//! No scanline holds pixels in memory.
//!
//! Each word's high half is an instruction the state machine executes
//! (`out exec, 16`), a jump to what the rest of the word, or the words
//! after it, are:
//!
//! | Word | What follows | Out |
//! |---|---|---|
//! | `GLYPH \| bits` | | one glyph row: bit 15 the leftmost pixel, `cw` pixels, fg for a 1 |
//! | `ATTR` | `fg << 16 \| bg` (a colour pair) | nothing: the colours from here |
//! | `PASS \| n - 1` | n words | the n words as they are (HSTX commands) |
//! | `RUN \| n - 1` | | n pixels of bg |
//! | `HALT` | | nothing more, until restarted |
//!
//! Pixels are RGB565, two to a 32-bit output word (the first in the low
//! half). A line is the header (a `PASS` of `hstx::HEADER_WORDS` words, the
//! last of them `TMDS width`), then exactly `width` pixels: the margins as
//! black runs, the cells, and lines with no text as one run. So every line
//! is `hstx::HEADER_WORDS + width / 2` words out, whatever the text, and
//! the DMA list's counts depend on the mode only (`list::build_pio`).
//!
//! The state machine's pull threshold is 16 + the cell width, so a glyph
//! word is done after its `cw` pixels (`jmp !osre`).

use crate::area;
use crate::render::{Screen, VGA_PALETTE};

/// The program, at offset 0 of its PIO (the glyph bit jumps to 0 or 1:
/// `out pc, 1`). Wrap: from 0 back to 2 (`WRAP_TOP`, `WRAP_BOTTOM`), so bg
/// costs no jump.
pub const PROGRAM: [u16; 20] = [
    0x4050, //  0 bg:     in y, 16
    0x4030, //  1 fg:     in x, 16
    0x00e5, //  2 more:   jmp !osre px
    0x80a0, //  3 reload: pull block
    0x60f0, //  4         out exec, 16
    0x60a1, //  5 px:     out pc, 1
    0x80a0, //  6 attr:   pull block
    0x6030, //  7         out x, 16
    0x6050, //  8         out y, 16
    0x0003, //  9         jmp reload
    0x6030, // 10 pass:   out x, 16
    0x80a0, // 11 ploop:  pull block
    0x40e0, // 12         in osr, 32
    0x004b, // 13         jmp x-- ploop
    0x0003, // 14         jmp reload
    0x6030, // 15 run:    out x, 16
    0x4050, // 16 rloop:  in y, 16
    0x0050, // 17         jmp x-- rloop
    0x0003, // 18         jmp reload
    0x0013, // 19 halt:   jmp halt
];
pub const WRAP_TOP: u32 = 0;
pub const WRAP_BOTTOM: u32 = 2;
/// Where the state machine starts: `reload`.
pub const START: u32 = 3;

pub const GLYPH: u32 = 5 << 16;
pub const ATTR: u32 = 6 << 16;
pub const PASS: u32 = 10 << 16;
pub const RUN: u32 = 15 << 16;
/// The end of a frame's stream: the state machine stops (until core 1
/// restarts it between frames), so it makes no more than the frame, and a
/// frame that came out short or long shows (`RXUNDER`, or words left).
pub const HALT: u32 = 19 << 16;

/// SHIFTCTRL for cells `cw` pixels wide: pull threshold 16 + cw, push
/// threshold 32 with autopush, OUT shifting left (MSB first), IN right.
/// (Inlined: core 1's NMI calls it, and it must not run from flash.)
#[inline(always)]
pub const fn shiftctrl(cw: usize) -> u32 {
    ((16 + cw as u32) & 31) << 25 | 1 << 18 | 1 << 16
}

/// The most words one line's stream takes, for `cols` cells (inlined, as
/// `shiftctrl`).
#[inline(always)]
pub const fn max_line_words(cols: usize) -> usize {
    // header, margins (colours and a run each), each cell's colours and glyph
    1 + crate::hstx::HEADER_WORDS + 3 + 3 + 3 * cols
}

/// Whether the state machine keeps up with cells `cw` wide when clk_hstx
/// is clk_sys / `hstx_div`, at worst (new colours at every cell). A cell
/// takes it 3 + 3 * cw cycles (its glyph word, a pixel each), new colours
/// 7 more, plus 2 to spare; the HSTX takes a pixel each 5 * hstx_div
/// cycles. So 6 pixels or more at hstx_div 1, 2 or more at 2.
#[inline(always)]
pub const fn keeps_up(cw: usize, hstx_div: u8) -> bool {
    12 + 3 * cw <= 5 * hstx_div as usize * cw
}

/// The most words a line of the test pattern takes: a run for each of
/// the 16 bars and the frame's two edges, and the header.
pub const PATTERN_LINE_WORDS: usize = 1 + crate::hstx::HEADER_WORDS + 3 * 18;

/// RGB332 as RGB565, the low bits of each channel zero: the HSTX's lanes
/// then get the same bytes, and send the same TMDS symbols, as from RGB332
/// (repeating the bits into the low ones changes the symbols, and with
/// them how much the HDMI lines radiate into the Wi-Fi band: measured, a
/// screen of text cut the radio's throughput by more).
pub const fn rgb565_of_332(c: u8) -> u32 {
    let (r, g, b) = ((c >> 5) as u32, (c >> 2 & 7) as u32, (c & 3) as u32);
    r << 13 | g << 8 | b << 3
}

#[cfg_attr(target_os = "none", unsafe(link_section = ".data.glass_vga565"))]
static VGA565: [u32; 16] = {
    let mut t = [0u32; 16];
    let mut i = 0;
    while i < 16 {
        t[i] = rgb565_of_332(VGA_PALETTE[i]);
        i += 1;
    }
    t
};

/// Where the stream goes: a ring of `mask + 1` words (a power of two) at
/// `buf`, written at `pos` (free-running).
pub struct Out {
    pub buf: *mut u32,
    pub mask: usize,
    pub pos: usize,
}

impl Out {
    #[inline(always)]
    pub fn put(&mut self, w: u32) {
        // SAFETY: the owner's: buf holds mask + 1 words.
        unsafe { *self.buf.add(self.pos & self.mask) = w };
        self.pos = self.pos.wrapping_add(1);
    }
}

/// The header of every active line: `hstx::active_header(m)` (its last
/// word `TMDS width`).
#[inline(always)]
fn header(hdr: &[u32; crate::hstx::HEADER_WORDS], out: &mut Out) {
    out.put(PASS | (crate::hstx::HEADER_WORDS as u32 - 1));
    for &w in hdr {
        out.put(w);
    }
}

/// `n` pixels of `colour` (n > 0).
#[inline(always)]
fn run(colour: u32, n: usize, out: &mut Out) {
    out.put(ATTR);
    out.put(colour);
    out.put(RUN | (n as u32 - 1));
}

/// A black line.
#[inline(always)]
pub fn black_line(width: usize, hdr: &[u32; crate::hstx::HEADER_WORDS], out: &mut Out) {
    header(hdr, out);
    run(0, width, out);
}

impl Screen<'_> {
    /// Line `y` of a `width` x `height` screen as stream words into `out`.
    #[inline(always)]
    pub fn stream_line(
        &self,
        width: usize,
        height: usize,
        y: usize,
        hdr: &[u32; crate::hstx::HEADER_WORDS],
        out: &mut Out,
    ) {
        let Some(t) = self.text else {
            header(hdr, out);
            pattern(width, height, y, out);
            return;
        };
        let (tw, th) = (t.cols * t.cw, t.rows * t.ch);
        let x0 = ((width - tw) / 2) & !3;
        let y0 = (height - th) / 2;
        if self.blank || y < y0 || y >= y0 + th {
            black_line(width, hdr, out);
            return;
        }
        header(hdr, out);
        if x0 > 0 {
            run(0, x0, out);
        }
        let (r, gl) = ((y - y0) / t.ch, (y - y0) % t.ch);
        let blink_on = (self.frames / 16) & 1 == 0;
        let cursor_col = match self.cursor {
            Some(c)
                if blink_on && c.row == r && c.col < t.cols && (c.first..=c.last).contains(&gl) =>
            {
                c.col
            }
            _ => usize::MAX,
        };
        let mut attr = usize::MAX;
        // SAFETY: from_shared checked cols * rows <= GRID_CELLS and r <
        // rows; a glyph row's index, glyph * 32 + gl (< 32), is in the font;
        // a pair's index is a byte, and there are 256.
        unsafe {
            let row = self.grid.as_ptr().add(r * t.cols);
            let font = self.font.as_ptr().add(gl);
            for c in 0..t.cols {
                let cell = *row.add(c);
                let a = usize::from(cell >> 8);
                if a != attr {
                    attr = a;
                    out.put(ATTR);
                    out.put(*self.pairs.get_unchecked(a));
                }
                let mut bits = u32::from(*font.add(usize::from(cell & 0xff) * area::FONT_ROWS));
                if c == cursor_col {
                    bits ^= 0xffff;
                }
                out.put(GLYPH | bits);
            }
        }
        let right = width - x0 - tw;
        if right > 0 {
            run(0, right, out);
        }
    }
}

/// The test pattern (`render::test_pattern`): the 16 VGA colours as bars,
/// four pixels a step, in a one-pixel white frame.
#[inline(always)]
fn pattern(width: usize, height: usize, y: usize, out: &mut Out) {
    let white = VGA565[15];
    if y == 0 || y + 1 == height {
        run(white, width, out);
        return;
    }
    run(white, 1, out);
    // bars: pixel x has colour (x / 4) * 64 / width, from 1 to width - 2
    let mut x = 1;
    while x < width - 1 {
        let i = (x / 4) * 64 / width;
        // the first word whose colour is past i, as a pixel
        let mut end = x;
        while end < width - 1 && (end / 4) * 64 / width == i {
            end += 4 - end % 4;
        }
        let end = end.min(width - 1);
        run(VGA565[i], end - x, out);
        x = end;
    }
    run(white, 1, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hstx::{self, CMD_TMDS};
    use crate::mode::MODES;
    use crate::render::tests::Fake;
    use std::vec;
    use std::vec::Vec;

    #[test]
    fn program_matches_the_assembler() {
        let p = pio::pio_asm!(
            "bg:",
            "in y, 16",
            "fg:",
            "in x, 16",
            "more:",
            "jmp !osre px",
            "reload:",
            "pull block",
            "out exec, 16",
            "px:",
            "out pc, 1",
            "attr:",
            "pull block",
            "out x, 16",
            "out y, 16",
            "jmp reload",
            "pass:",
            "out x, 16",
            "ploop:",
            "pull block",
            "in osr, 32",
            "jmp x-- ploop",
            "jmp reload",
            "run:",
            "out x, 16",
            "rloop:",
            "in y, 16",
            "jmp x-- rloop",
            "jmp reload",
            "halt:",
            "jmp halt",
        );
        assert_eq!(&p.program.code[..], &PROGRAM[..]);
        assert_eq!(GLYPH >> 16, 5);
        assert_eq!(ATTR >> 16, 6);
        assert_eq!(PASS >> 16, 10);
        assert_eq!(RUN >> 16, 15);
        assert_eq!(HALT >> 16, 19);
    }

    /// Runs the stream as the state machine does (`cw`: the cell width it
    /// was set up for); returns the words it sends.
    fn simulate(words: &[u32], cw: usize) -> Vec<u32> {
        let mut out = Vec::new();
        let (mut fg, mut bg) = (0u32, 0u32);
        let mut isr = Vec::new();
        let px = |p: u32, out: &mut Vec<u32>, isr: &mut Vec<u32>| {
            isr.push(p & 0xffff);
            if isr.len() == 2 {
                out.push(isr[0] | isr[1] << 16);
                isr.clear();
            }
        };
        let mut i = 0;
        while i < words.len() {
            let w = words[i];
            i += 1;
            match w & 0xffff_0000 {
                GLYPH => {
                    for k in 0..cw {
                        let p = if w & (0x8000 >> k) != 0 { fg } else { bg };
                        px(p, &mut out, &mut isr);
                    }
                }
                ATTR => {
                    fg = words[i] >> 16;
                    bg = words[i] & 0xffff;
                    i += 1;
                }
                PASS => {
                    assert!(isr.is_empty(), "a pass between the halves of a word");
                    let n = (w & 0xffff) as usize + 1;
                    out.extend_from_slice(&words[i..i + n]);
                    i += n;
                }
                RUN => {
                    for _ in 0..=(w & 0xffff) {
                        px(bg, &mut out, &mut isr);
                    }
                }
                HALT => break,
                x => panic!("word {x:#x}"),
            }
        }
        assert!(isr.is_empty());
        out
    }

    /// The picture a stream makes, as RGB565 per pixel, checking each line
    /// is the header and then exactly `width` pixels.
    fn picture(
        sent: &[u32],
        width: usize,
        height: usize,
        hdr: &[u32; hstx::HEADER_WORDS],
    ) -> Vec<u32> {
        let per = hstx::HEADER_WORDS + width / 2;
        assert_eq!(sent.len(), per * height);
        assert_eq!(hdr[hstx::HEADER_WORDS - 1], CMD_TMDS | width as u32);
        let mut px = Vec::new();
        for l in 0..height {
            let line = &sent[l * per..(l + 1) * per];
            assert_eq!(&line[..hstx::HEADER_WORDS], hdr, "line {l}");
            for &w in &line[hstx::HEADER_WORDS..] {
                px.push(w & 0xffff);
                px.push(w >> 16);
            }
        }
        px
    }

    fn stream(
        s: &Screen,
        width: usize,
        height: usize,
        hdr: &[u32; hstx::HEADER_WORDS],
    ) -> Vec<u32> {
        let mut buf = vec![0u32; 1 << 20];
        let mut out = Out {
            buf: buf.as_mut_ptr(),
            mask: (1 << 20) - 1,
            pos: 0,
        };
        let cols = s.text.map_or(0, |t| t.cols);
        for y in 0..height {
            let p = out.pos;
            s.stream_line(width, height, y, hdr, &mut out);
            let most = if s.text.is_some() {
                max_line_words(cols)
            } else {
                PATTERN_LINE_WORDS
            };
            assert!(out.pos - p <= most, "line {y}: {} words", out.pos - p);
        }
        out.put(HALT);
        // what a halted machine was still given changes nothing
        out.put(GLYPH | 0xffff);
        buf.truncate(out.pos);
        buf
    }

    /// The picture, pixel by pixel (RGB565), from the area's description.
    fn reference(s: &Screen, width: usize, height: usize) -> Vec<u32> {
        let mut px = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                px.push(match s.text {
                    None if y == 0 || y + 1 == height || x == 0 || x + 1 == width => VGA565[15],
                    None => VGA565[(x / 4) * 64 / width],
                    Some(t) => {
                        let (tw, th) = (t.cols * t.cw, t.rows * t.ch);
                        let (x0, y0) = (((width - tw) / 2) & !3, (height - th) / 2);
                        if s.blank || x < x0 || x >= x0 + tw || y < y0 || y >= y0 + th {
                            0
                        } else {
                            let (c, r, gx, gl) = (
                                (x - x0) / t.cw,
                                (y - y0) / t.ch,
                                (x - x0) % t.cw,
                                (y - y0) % t.ch,
                            );
                            let cell = s.grid[r * t.cols + c];
                            let mut bits = s.font[usize::from(cell & 0xff) * area::FONT_ROWS + gl];
                            let blink_on = (s.frames / 16) & 1 == 0;
                            if let Some(k) = s.cursor {
                                if blink_on
                                    && (k.col, k.row) == (c, r)
                                    && (k.first..=k.last).contains(&gl)
                                {
                                    bits = !bits;
                                }
                            }
                            let pair = s.pairs[usize::from(cell >> 8)];
                            if bits & (0x8000 >> gx) != 0 {
                                pair >> 16
                            } else {
                                pair & 0xffff
                            }
                        }
                    }
                });
            }
        }
        px
    }

    /// The stream's picture equals the reference, colour for colour.
    fn same_as_reference(f: &Fake, width: usize, height: usize) {
        let m = MODES
            .iter()
            .find(|m| m.width() == width)
            .unwrap_or(&MODES[0]);
        let mut hdr = hstx::active_header(m);
        hdr[hstx::HEADER_WORDS - 1] = CMD_TMDS | width as u32;
        let s = Screen::from_shared(&f.words, width, height);
        let cw = s.text.map_or(8, |t| t.cw);
        let sent = simulate(&stream(&s, width, height, &hdr), cw);
        let got = picture(&sent, width, height, &hdr);
        let want = reference(&s, width, height);
        assert_eq!(got.len(), want.len());
        if let Some(i) = (0..got.len()).find(|&i| got[i] != want[i]) {
            panic!(
                "pixel ({}, {}): {:#06x}, the reference {:#06x}",
                i % width,
                i / width,
                got[i],
                want[i]
            );
        }
    }

    fn font(f: &mut Fake, cw: usize, ch: usize) {
        for g in 0..256usize {
            for r in 0..ch {
                let bits = 0x8000u16 | (0x8000u16 >> ((r + g) % cw));
                f.glyph_row(g, r, if g == 0 { 0 } else { bits });
            }
        }
    }

    #[test]
    fn pattern_until_linux() {
        let f = Fake::new();
        same_as_reference(&f, 640, 480);
        same_as_reference(&f, 1280, 720);
        same_as_reference(&f, 848, 480);
    }

    #[test]
    fn text_every_width_and_colour() {
        for (cw, ch) in [
            (8, 16),
            (6, 10),
            (7, 14),
            (10, 18),
            (12, 22),
            (16, 32),
            (4, 6),
            (5, 8),
            (1, 8),
            (9, 16),
        ] {
            for (w, h) in [(640, 480), (1280, 720), (848, 480), (1024, 768)] {
                let mut f = Fake::new();
                let (cols, rows) = ((w - 10) / cw, (h - 7) / ch);
                if cols * rows > area::GRID_CELLS {
                    continue;
                }
                f.text(cols, rows, cw, ch);
                font(&mut f, cw, ch);
                for i in 0..cols * rows {
                    // runs of colours, and a change every few cells
                    let a = ((i / 3) * 37 % 256) as u16;
                    f.cell(i, a << 8 | (i % 256) as u16);
                }
                same_as_reference(&f, w, h);
            }
        }
    }

    #[test]
    fn any_colours_in_the_pairs() {
        let (cw, ch, w, h) = (8, 16, 640, 480);
        let mut f = Fake::new();
        f.text(80, 30, cw, ch);
        font(&mut f, cw, ch);
        let mut seed = 0x1234_5678u32;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for a in 0..area::PAIRS {
            f.pair(a, rnd() as u16, rnd() as u16);
        }
        for i in 0..80 * 30 {
            f.cell(i, rnd() as u16);
        }
        same_as_reference(&f, w, h);
    }

    #[test]
    fn cursor_blank_and_blink() {
        let (cw, ch, w, h) = (8, 16, 640, 480);
        let mut f = Fake::new();
        f.text(80, 30, cw, ch);
        font(&mut f, cw, ch);
        for i in 0..80 * 30 {
            f.cell(i, 0x1f00 | (i % 200) as u16 + 1);
        }
        f.set(area::CURSOR_OFF, 5 | 7 << 16);
        f.set(area::CURSOR_SHAPE_OFF, area::CURSOR_SHOWN | 14 | 15 << 8);
        same_as_reference(&f, w, h);
        f.set(area::FRAMES_OFF, 16); // the blink's off half
        same_as_reference(&f, w, h);
        f.set(area::FLAGS_OFF, area::FLAG_BLANK);
        same_as_reference(&f, w, h);
    }

    #[test]
    fn vga_white_on_blue() {
        // the kernel's pairs: attribute 0x1f is white on blue
        let mut f = Fake::new();
        f.text(80, 30, 8, 16);
        font(&mut f, 8, 16);
        f.cell(0, 0x1f41);
        let s = Screen::from_shared(&f.words, 640, 480);
        let px = reference(&s, 640, 480);
        assert_eq!(px[0], rgb565_of_332(VGA_PALETTE[15]));
        assert_eq!(px[640 + 7], rgb565_of_332(VGA_PALETTE[1]));
    }

    #[test]
    fn keeping_up() {
        assert!(!keeps_up(5, 1) && keeps_up(6, 1) && keeps_up(8, 1));
        assert!(!keeps_up(1, 2) && keeps_up(2, 2) && keeps_up(1, 3));
    }

    #[test]
    fn the_ring_wraps() {
        let mut buf = vec![0u32; 8];
        let mut out = Out {
            buf: buf.as_mut_ptr(),
            mask: 7,
            pos: 6,
        };
        for v in 1..=4 {
            out.put(v);
        }
        assert_eq!(out.pos, 10);
        assert_eq!(&buf[..], &[3, 4, 0, 0, 0, 0, 1, 2]);
    }

    #[test]
    fn palette_expands() {
        assert_eq!(rgb565_of_332(0xff), 0xe718);
        assert_eq!(rgb565_of_332(0), 0);
    }
}
