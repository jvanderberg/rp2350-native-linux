//! The framebuffer: what the display shows while a program that has the
//! screen (an X server) says so (`area::OWNER_FB`), in place of text.
//!
//! - **Formats.** 640x480 or 320x200 pixels, of 4 bits (16 colours) or 2
//!   (4), or 640x480 of 1 bit (2), using the first 1 << depth RGB565
//!   colours at `area::PALETTE_OFF`; or 320x200 or 320x240 of 8 bits from a
//!   palette of 256 (`area::PALETTE8`). Rows are `Format::stride` bytes, from
//!   `area::FB`; a byte's leftmost pixel is in its top bits.
//! - **On the screen.** 640 pixels wide, in the middle of the mode's
//!   width; 320 wide is doubled both ways, to 640x400 or 640x480. Lines above and below
//!   are black. So 320x200 in 640x480 never changes the signal.
//! - **Lines.** The DMA list (`build_active`) sends the borders as copies
//!   of one black line (`black_line`, through a read ring) and the picture
//!   in blocks of `BLOCK_LINES` lines from two buffers (`area::LINES`), the
//!   one block's while core 1 fills the other's. A line in a buffer is its
//!   header, the left border (`CMD_TMDS_REPEAT` of black), 640 pixels and
//!   the right border: core 1 writes the header and borders once
//!   (`line_frame`), then only the pixels (`pixels`), from a table of the
//!   pixels each framebuffer byte makes (`lut`).
//!
//! - **Flips.** Linux may keep two framebuffers, drawing in the one not
//!   shown, and say which to show (`area::SHOW_AT_OFF`): core 1 takes it at
//!   a frame's start, so a frame is all one or all the other.
//! - **The pointer.** Core 1 draws it over the lines (`pointer_over`), as
//!   Linux last said at a frame's start: moving it draws nothing in the
//!   framebuffer.
//!
//! Everything core 1 calls here is inlined into its DMA handler, as in
//! `pio`: nothing in it may call into flash.

use crate::area;
use crate::hstx::{self, CMD_NOP, CMD_TMDS, CMD_TMDS_REPEAT};
use crate::list::{Addrs, DATA, FIRST_ACTIVE, WRAP_CTRL, ring_size};
use crate::mode::Mode;

/// Lines in a block of the picture.
pub const BLOCK_LINES: usize = 4;
/// The picture's width on the screen.
pub const SHOWN_WIDTH: usize = 640;
/// Pixel words in a line (two RGB565 pixels a word).
pub const PIXEL_WORDS: usize = SHOWN_WIDTH / 2;
/// Where a line's pixels start: after the header's first six words (all
/// but its `TMDS width`), the left border and `TMDS 640`.
pub const PIXELS_AT: usize = 6 + 2 + 1;
/// Words in a line: the pixels, then the right border.
pub const LINE_WORDS: usize = PIXELS_AT + PIXEL_WORDS + 2;
/// Words in the black line.
pub const BLACK_WORDS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Format {
    /// Bits a pixel: 1 (640 wide only), 2, 4 or 8 (320 wide only).
    pub depth: u8,
    /// 320x200 (or 320x240, `tall`), doubled; else 640x480.
    pub small: bool,
    /// 320x240: only with `small` and 8-bit pixels (`area::FEATURE_TALL8`).
    pub tall: bool,
}

impl Format {
    /// From `area::FB_FORMAT_OFF`: depth | small << 8 | tall << 9, nothing
    /// else.
    #[inline(always)]
    pub const fn from_word(w: u32) -> Option<Format> {
        let depth = (w & 0xff) as u8;
        let (small, tall) = (w & 0x100 != 0, w & 0x200 != 0);
        if w & !0x3ff != 0
            || !matches!(
                (depth, small, tall),
                (1, false, false) | (2 | 4, _, false) | (8, true, _)
            )
        {
            return None;
        }
        Some(Format { depth, small, tall })
    }
    pub const fn word(self) -> u32 {
        self.depth as u32 | (self.small as u32) << 8 | (self.tall as u32) << 9
    }
    #[inline(always)]
    pub const fn width(self) -> usize {
        if self.small { 320 } else { 640 }
    }
    #[inline(always)]
    pub const fn height(self) -> usize {
        match (self.small, self.tall) {
            (false, _) => 480,
            (true, false) => 200,
            (true, true) => 240,
        }
    }
    /// How many times each pixel and row is shown.
    #[inline(always)]
    pub const fn scale(self) -> usize {
        if self.small { 2 } else { 1 }
    }
    /// Bytes a row.
    #[inline(always)]
    pub const fn stride(self) -> usize {
        self.width() * self.depth as usize / 8
    }
    pub const fn bytes(self) -> usize {
        self.stride() * self.height()
    }
    #[inline(always)]
    pub const fn shown_height(self) -> usize {
        self.height() * self.scale()
    }
    /// Pixel words out for each framebuffer byte: its pixels, each shown
    /// `scale` times, two to a word.
    #[inline(always)]
    pub const fn words_per_byte(self) -> usize {
        // (8 / depth) * scale / 2, without a division (core 1's handler
        // can't reach a panic)
        match (self.depth, self.small) {
            (8, _) | (4, false) => 1,
            (4, true) | (2, false) => 2,
            _ => 4,
        }
    }
    /// Where its palette is in the area: `PALETTE_OFF`'s 16 colours, or
    /// for 8-bit pixels `PALETTE8`'s 256; RGB565 u16s, two to a word.
    #[inline(always)]
    pub const fn palette(self) -> usize {
        if self.depth == 8 {
            area::PALETTE8
        } else {
            area::PALETTE_OFF
        }
    }
    /// The framebuffers' room in the area: all of `FB_MAX`, or with 8-bit
    /// pixels up to their palette.
    #[inline(always)]
    pub const fn room(self) -> usize {
        if self.depth == 8 {
            area::FB_MAX8
        } else {
            area::FB_MAX
        }
    }
    /// Whether mode `m` can show it: wide and tall enough, and the list
    /// fits the area.
    #[inline(always)]
    pub const fn fits(self, m: &Mode) -> bool {
        m.width() >= SHOWN_WIDTH
            && m.height() >= self.shown_height()
            && blocks(m, self) <= area::LIST_MAX_BLOCKS
    }
}

/// The black lines above and below the picture.
#[inline(always)]
pub const fn borders(m: &Mode, f: Format) -> (usize, usize) {
    let top = (m.height() - f.shown_height()) / 2;
    (top, m.height() - f.shown_height() - top)
}

/// The picture's blocks.
#[inline(always)]
pub const fn picture_blocks(f: Format) -> usize {
    f.shown_height() / BLOCK_LINES
}

/// The first block of the picture.
#[inline(always)]
pub const fn first_picture(m: &Mode, f: Format) -> usize {
    FIRST_ACTIVE + (borders(m, f).0 > 0) as usize
}

/// Blocks in the list.
#[inline(always)]
pub const fn blocks(m: &Mode, f: Format) -> usize {
    let (top, bottom) = borders(m, f);
    FIRST_ACTIVE + (top > 0) as usize + picture_blocks(f) + (bottom > 0) as usize + 1
}

/// The picture's block `b` is, if it is one.
#[inline(always)]
pub fn picture_part(m: &Mode, f: Format, b: usize) -> Option<usize> {
    let k = b.checked_sub(first_picture(m, f))?;
    (k < picture_blocks(f)).then_some(k)
}

/// The line buffer of picture block `k`.
#[inline(always)]
pub const fn buffer(lines: u32, k: usize) -> u32 {
    lines + (k % 2 * area::LINES_BYTES) as u32
}

/// The active part of the list for `f` and the wrap, from `FIRST_ACTIVE`
/// (the porches are the text's, `list::build`): `black` the black line,
/// `lines` the two buffers.
///
/// # Safety
/// `out` holds `blocks(m, f)` blocks.
#[inline(always)]
pub unsafe fn build_active(
    m: &Mode,
    f: Format,
    a: &Addrs,
    black: u32,
    lines: u32,
    out: *mut [u32; 4],
) {
    let fifo = a.hstx_fifo;
    let (top, bottom) = borders(m, f);
    // the black line over and over: a read ring of its 32 bytes
    let border = DATA | ring_size(5);
    // SAFETY: the caller's (no bounds check: core 1's handler can't panic).
    let put = |b: &mut usize, blk: [u32; 4]| {
        unsafe { *out.add(*b) = blk };
        *b += 1;
    };
    let mut b = FIRST_ACTIVE;
    if top > 0 {
        put(&mut b, [border, black, fifo, (top * BLACK_WORDS) as u32]);
    }
    for k in 0..picture_blocks(f) {
        put(
            &mut b,
            [
                DATA,
                buffer(lines, k),
                fifo,
                (BLOCK_LINES * LINE_WORDS) as u32,
            ],
        );
    }
    if bottom > 0 {
        put(&mut b, [border, black, fifo, (bottom * BLACK_WORDS) as u32]);
    }
    put(&mut b, [WRAP_CTRL, a.wrap, a.ctrl_read_addr, 1]);
}

/// A black active line of mode `m`.
#[inline(always)]
pub const fn black_line(m: &Mode) -> [u32; BLACK_WORDS] {
    let h = hstx::active_header(m);
    [
        h[0],
        h[1],
        h[2],
        h[3],
        h[4],
        h[5],
        CMD_TMDS_REPEAT | m.width() as u32,
        0,
    ]
}

/// A border of `n` black pixels: two words.
#[inline(always)]
const fn border(n: usize) -> [u32; 2] {
    if n == 0 {
        [CMD_NOP, CMD_NOP]
    } else {
        [CMD_TMDS_REPEAT | n as u32, 0]
    }
}

/// What every line of mode `m` has around its pixels: the first
/// `PIXELS_AT` words, then the last two.
#[inline(always)]
pub const fn line_frame(m: &Mode) -> ([u32; PIXELS_AT], [u32; 2]) {
    let h = hstx::active_header(m);
    let left = (m.width() - SHOWN_WIDTH) / 2;
    let (l, r) = (border(left), border(m.width() - SHOWN_WIDTH - left));
    (
        [
            h[0],
            h[1],
            h[2],
            h[3],
            h[4],
            h[5],
            l[0],
            l[1],
            CMD_TMDS | SHOWN_WIDTH as u32,
        ],
        r,
    )
}

/// The table of what each byte makes: `words_per_byte` pixel words for
/// each of the 256, from `pal(i)`, palette entry i's RGB565.
///
/// # Safety
/// `out` holds `256 * f.words_per_byte()` words.
#[inline(always)]
pub unsafe fn lut(f: Format, pal: impl Fn(usize) -> u32, out: *mut u32) {
    // shifts, not divisions: core 1's handler can't reach a panic
    let (d, s) = (
        match f.depth {
            1 => 1,
            2 => 2,
            4 => 4,
            _ => 8,
        },
        f.small as usize,
    );
    let k = f.words_per_byte();
    let mask = (1 << d) - 1;
    let mut o = out;
    for b in 0..256usize {
        // pixel p of the byte's output (each shown 1 << s times), leftmost from the top bits
        let px = |p: usize| pal((b >> (8 - d * ((p >> s) + 1))) & mask) & 0xffff;
        for j in 0..k {
            // SAFETY: the caller's.
            unsafe {
                *o = px(2 * j) | px(2 * j + 1) << 16;
                o = o.add(1);
            }
        }
    }
}

/// One row's pixel words: `stride` bytes from `src` (word aligned), each
/// to `K` words of `lut`.
///
/// # Safety
/// `src` holds `stride` bytes (a multiple of 4) and `out` `stride * K`
/// words; `lut` holds `256 * K`.
#[inline(always)]
pub unsafe fn pixels<const K: usize>(
    src: *const u32,
    stride: usize,
    lut: *const u32,
    out: *mut u32,
) {
    let mut o = out;
    for i in 0..stride / 4 {
        // SAFETY: the caller's.
        unsafe {
            let w = *src.add(i);
            for sh in [0, 8, 16, 24] {
                let t = lut.add(((w >> sh) & 0xff) as usize * K);
                for j in 0..K {
                    *o.add(j) = *t.add(j);
                }
                o = o.add(K);
            }
        }
    }
}

/// The framebuffer to show: `at` bytes on from the first (`area::SHOW_AT_OFF`),
/// if that is a multiple of 4 that leaves all of it in its room
/// (`Format::room`); else the first (0).
#[inline(always)]
pub const fn show_at(f: Format, at: u32) -> usize {
    let at = at as usize;
    if at.is_multiple_of(4) && at <= f.room() - f.bytes() {
        at
    } else {
        0
    }
}

/// Where the pointer is and how it looks, as core 1 took it at a frame's
/// start (`area::POINTER_*`); its picture stays in the area.
#[derive(Clone, Copy)]
pub struct Pointer {
    /// Its top left corner, in framebuffer pixels.
    pub x: i16,
    pub y: i16,
    /// Shown (`area::POINTER_SHOWN`).
    pub flags: u32,
    /// Its colours 1 | 2 << 16 (3 is 2), RGB565.
    pub colours: u32,
}

impl Pointer {
    pub const NONE: Pointer = Pointer {
        x: 0,
        y: 0,
        flags: 0,
        colours: 0,
    };

    /// From the header's words: where (x | y << 16, i16s), the flags and
    /// the colours.
    #[inline(always)]
    pub const fn from_words(at: u32, flags: u32, colours: u32) -> Pointer {
        Pointer {
            x: at as u16 as i16,
            y: (at >> 16) as u16 as i16,
            flags,
            colours,
        }
    }
}

/// The pointer over row `y` of the screen's picture, `out` its pixel words
/// (`line`'s): each of its pixels `f.scale()` times each way, from its
/// picture at `rows` (`area::POINTER_ROWS` u32s, 2 bits a pixel, the
/// leftmost in bits 31:30).
///
/// # Safety
/// `rows` holds `area::POINTER_ROWS` u32s, `out` `PIXEL_WORDS`; y <
/// `f.shown_height()`.
#[inline(always)]
pub unsafe fn pointer_over(f: Format, p: Pointer, rows: *const u32, y: usize, out: *mut u32) {
    let r = (y >> f.small as usize) as i32 - p.y as i32;
    if p.flags & area::POINTER_SHOWN == 0 || r < 0 || r >= area::POINTER_ROWS as i32 {
        return;
    }
    // SAFETY: r is in range (the caller's `rows`).
    let mut bits = unsafe { *rows.add(r as usize) };
    let w = f.width() as i32;
    // its pixels that aren't 0, left to right (a loop that can't unroll:
    // the handler is in core 1's small SRAM)
    while bits != 0 {
        let at = bits.leading_zeros() & !1;
        let v = bits >> (30 - at) & 3;
        bits &= !(3 << (30 - at));
        let fx = p.x as i32 + (at / 2) as i32;
        if fx < 0 || fx >= w {
            continue;
        }
        let c = if v == 1 {
            p.colours & 0xffff
        } else {
            p.colours >> 16
        };
        // a word is two pixels on the screen: one doubled pixel, or half of
        // two
        let (word, mask, v) = if f.small {
            (fx, !0, c * 0x1_0001)
        } else {
            (fx >> 1, 0xffff << ((fx & 1) * 16), c << ((fx & 1) * 16))
        };
        // SAFETY: fx < the width, so its word is in `out` (the caller's).
        unsafe {
            let o = out.add(word as usize);
            *o = (*o & !mask) | v;
        }
    }
}

/// Row `y` of the screen's picture (0 at its top) into `out`, a line's
/// pixel words, from the framebuffer at `fb`.
///
/// # Safety
/// `fb` holds `f.bytes()` bytes, `lut` the table for `f`, `out`
/// `PIXEL_WORDS` words; y < `f.shown_height()`.
#[inline(always)]
pub unsafe fn line(f: Format, fb: *const u8, y: usize, lut: *const u32, out: *mut u32) {
    let stride = f.stride();
    // SAFETY: the caller's; rows are word aligned (strides of 80, 160, 320).
    unsafe {
        let src = fb.add((y >> f.small as usize) * stride) as *const u32;
        match f.words_per_byte() {
            1 => pixels::<1>(src, stride, lut, out),
            2 => pixels::<2>(src, stride, lut, out),
            _ => pixels::<4>(src, stride, lut, out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::list::{self, INCR_READ, IRQ_QUIET};
    use crate::mode::MODES;
    use std::vec;
    use std::vec::Vec;

    const FORMATS: [Format; 7] = [
        Format {
            depth: 4,
            small: false,
            tall: false,
        },
        Format {
            depth: 2,
            small: false,
            tall: false,
        },
        Format {
            depth: 4,
            small: true,
            tall: false,
        },
        Format {
            depth: 2,
            small: true,
            tall: false,
        },
        Format {
            depth: 8,
            small: true,
            tall: false,
        },
        Format {
            depth: 8,
            small: true,
            tall: true,
        },
        Format {
            depth: 1,
            small: false,
            tall: false,
        },
    ];

    #[test]
    fn formats() {
        for f in FORMATS {
            assert_eq!(Format::from_word(f.word()), Some(f));
            assert!(f.bytes() <= f.room() && f.room() <= area::FB_MAX);
            assert_eq!(f.stride() * f.words_per_byte(), PIXEL_WORDS);
            assert_eq!(f.shown_height() % BLOCK_LINES, 0);
            assert!(f.words_per_byte() * 256 <= area::LUT_WORDS);
        }
        assert_eq!(Format::from_word(1).map(|f| f.bytes()), Some(38_400));
        // Doubling 1-bit pixels would need eight words per byte, twice the LUT.
        for word in [0x101, 0x201, 0x301] {
            assert_eq!(Format::from_word(word), None);
        }
        assert_eq!(Format::from_word(0), None);
        assert_eq!(Format::from_word(8), None);
        assert_eq!(Format::from_word(0x204), None);
        assert_eq!(Format::from_word(0x108).map(|f| f.bytes()), Some(64_000));
        assert_eq!(Format::from_word(0x110), None);
        // 320x240 is for 8-bit pixels at 320 wide only
        assert_eq!(Format::from_word(0x308).map(|f| f.bytes()), Some(76_800));
        assert_eq!(Format::from_word(0x208), None);
        assert_eq!(Format::from_word(0x304), None);
        assert_eq!(Format::from_word(0x204), None);
        assert_eq!(Format::from_word(0x408), None);
        assert_eq!(FORMATS[0].bytes(), 153_600);
        assert_eq!(FORMATS[3].bytes(), 16_000);
        assert_eq!(FORMATS[5].shown_height(), 480);
    }

    #[test]
    fn every_mode_shows_every_format() {
        for m in &MODES {
            for f in FORMATS {
                assert!(f.fits(m), "{} {f:?}", m.name);
            }
        }
    }

    /// The pixels of a frame's active lines, checking each line: the
    /// header, then `width` pixels (TMDS_REPEAT and TMDS), as RGB565.
    fn picture(m: &Mode, sent: &[u32]) -> Vec<Vec<u32>> {
        let hdr = hstx::active_header(m);
        let mut i = 0;
        let mut out = Vec::new();
        while i < sent.len() {
            if sent[i..i + 6] != hdr[..6] {
                // a blanking line
                assert_eq!(sent[i] & 0xf000, hstx::CMD_RAW_REPEAT, "word {i}");
                i += hstx::BLANK_WORDS;
                continue;
            }
            i += 6;
            let mut px = Vec::new();
            while px.len() < m.width() {
                let w = sent[i];
                let n = (w & 0xfff) as usize;
                match w & 0xf000 {
                    CMD_NOP => i += 1,
                    CMD_TMDS_REPEAT => {
                        px.extend(core::iter::repeat_n(sent[i + 1] & 0xffff, n));
                        i += 2;
                    }
                    CMD_TMDS => {
                        for &p in &sent[i + 1..i + 1 + n / 2] {
                            px.push(p & 0xffff);
                            px.push(p >> 16);
                        }
                        i += 1 + n / 2;
                    }
                    c => panic!("command {c:#x}"),
                }
            }
            assert_eq!(px.len(), m.width());
            // the right border's NOPs, if any
            while sent.get(i) == Some(&CMD_NOP) {
                i += 1;
            }
            out.push(px);
        }
        out
    }

    /// What the screen should show: pixel (x, y) of mode `m`.
    fn reference(m: &Mode, f: Format, fb: &[u8], pal: &[u32; 256], x: usize, y: usize) -> u32 {
        let (top, _) = borders(m, f);
        let left = (m.width() - SHOWN_WIDTH) / 2;
        if y < top || y >= top + f.shown_height() || x < left || x >= left + SHOWN_WIDTH {
            return 0;
        }
        let (fx, fy) = ((x - left) / f.scale(), (y - top) / f.scale());
        let d = f.depth as usize;
        let bit = fx * d;
        let byte = fb[fy * f.stride() + bit / 8];
        pal[(byte as usize >> (8 - d - bit % 8)) & ((1 << d) - 1)]
    }

    #[test]
    fn a_frame_is_the_framebuffer() {
        let base = 0x2000_0000u32;
        let mut seed = 0x9e37_79b9u32;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        let pal: [u32; 256] = core::array::from_fn(|i| (0x0841 * i as u32 + 3) & 0xffff);
        for m in &MODES {
            for f in FORMATS {
                let mut words = vec![0u32; area::SIZE as usize / 4];
                let a = Addrs {
                    list: base + area::LIST as u32,
                    blank: base + area::BLANK as u32,
                    wrap: base + area::WRAP as u32,
                    hstx_fifo: 0x5060_0004,
                    ctrl_read_addr: 0x5000_0000,
                };
                let mut lst = vec![[0u32; 4]; blocks(m, f)];
                list::build(m, &a, 0x5020_0024, &mut lst);
                let (black, lines) = (base + area::BLACK as u32, base + area::LINES as u32);
                // SAFETY: blocks(m, f) of them.
                unsafe { build_active(m, f, &a, black, lines, lst.as_mut_ptr()) };
                for (k, b) in lst.iter().enumerate() {
                    words[area::LIST / 4 + 4 * k..][..4].copy_from_slice(b);
                    assert_eq!(b[0] & IRQ_QUIET != 0, k == lst.len() - 1);
                }
                for l in 0..area::BLANK_OFF_LINES {
                    words[area::BLANK / 4 + l * 7..][..7]
                        .copy_from_slice(&hstx::blank_line(m, false));
                }
                for l in 0..area::BLANK_ON_LINES {
                    words[area::BLANK / 4 + (area::BLANK_OFF_LINES + l) * 7..][..7]
                        .copy_from_slice(&hstx::blank_line(m, true));
                }
                words[area::BLACK / 4..][..BLACK_WORDS].copy_from_slice(&black_line(m));
                // a random framebuffer and the table
                let fb: Vec<u8> = (0..f.bytes()).map(|_| rnd() as u8).collect();
                let mut lut_words = vec![0u32; area::LUT_WORDS];
                // SAFETY: LUT_WORDS is enough (`formats`).
                unsafe { lut(f, |i| pal[i], lut_words.as_mut_ptr()) };
                let (head, tail) = line_frame(m);
                // the DMA, block by block, each picture block's buffer as
                // core 1 filled it just before
                let mut sent = Vec::new();
                let mut b = 0;
                loop {
                    let blk: Vec<u32> = words[area::LIST / 4 + 4 * b..][..4].to_vec();
                    if blk[2] == a.ctrl_read_addr {
                        break;
                    }
                    if let Some(k) = picture_part(m, f, b) {
                        let buf = (blk[1] - base) as usize / 4;
                        assert_eq!(blk[1], buffer(lines, k));
                        for j in 0..BLOCK_LINES {
                            let at = buf + j * LINE_WORDS;
                            words[at..at + PIXELS_AT].copy_from_slice(&head);
                            words[at + PIXELS_AT + PIXEL_WORDS..at + LINE_WORDS]
                                .copy_from_slice(&tail);
                            // SAFETY: sizes as `line` needs them.
                            unsafe {
                                line(
                                    f,
                                    fb.as_ptr(),
                                    k * BLOCK_LINES + j,
                                    lut_words.as_ptr(),
                                    words[at + PIXELS_AT..].as_mut_ptr(),
                                )
                            };
                        }
                    }
                    sent.extend(frame_one(&words, base, &blk));
                    b += 1;
                }
                let got = picture(m, &sent);
                assert_eq!(got.len(), m.height(), "{} {f:?}", m.name);
                for (y, row) in got.iter().enumerate() {
                    for (x, &p) in row.iter().enumerate() {
                        let want = reference(m, f, &fb, &pal, x, y);
                        assert_eq!(p, want, "{} {f:?}: pixel ({x}, {y})", m.name);
                    }
                }
            }
        }
    }

    /// The words one block sends.
    fn frame_one(words: &[u32], base: u32, blk: &[u32]) -> Vec<u32> {
        let rd = |at: u32| words[((at - base) / 4) as usize];
        let (ctrl, read, _, count) = (blk[0], blk[1], blk[2], blk[3]);
        let ring = (ctrl >> 8) & 15;
        (0..count)
            .map(|i| {
                let off = 4 * i;
                let off = if ring > 0 { off % (1 << ring) } else { off };
                if ctrl & INCR_READ != 0 {
                    rd(read + off)
                } else {
                    rd(read)
                }
            })
            .collect()
    }

    #[test]
    fn flips_stay_inside() {
        let big = FORMATS[0];
        assert_eq!(show_at(big, 0), 0);
        assert_eq!(show_at(big, 4), 0, "only one 640x480x4 fits");
        let two = FORMATS[1];
        assert_eq!(show_at(two, two.bytes() as u32), two.bytes());
        assert_eq!(show_at(two, two.bytes() as u32 + 4), 0);
        // two 320x200x8 fit before their palette, and no further
        let deep = FORMATS[4];
        assert_eq!(show_at(deep, deep.bytes() as u32), deep.bytes());
        let past = (area::FB_MAX8 - deep.bytes() + 4) as u32;
        assert_eq!(show_at(deep, past), 0, "over the palette");
        // one 320x240x8 fits before the palette, not two
        let tall = FORMATS[5];
        assert_eq!(show_at(tall, 0), 0);
        assert!(2 * tall.bytes() > area::FB_MAX8);
        assert_eq!(show_at(tall, tall.bytes() as u32), 0, "two don't fit");
        assert_eq!(show_at(FORMATS[2], 6), 0, "a multiple of 4");
        assert_eq!(
            show_at(FORMATS[2], FORMATS[2].bytes() as u32),
            FORMATS[2].bytes()
        );
    }

    /// The pointer as `pointer_over` draws it, against a pixel by pixel
    /// reference, at every edge and both scales.
    #[test]
    fn the_pointer() {
        let mut rows = [0u32; area::POINTER_ROWS];
        let mut seed = 0x1234_5678u32;
        for r in rows.iter_mut() {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            *r = seed;
        }
        for f in FORMATS {
            for (x, y) in [
                (0, 0),
                (-5, -3),
                (f.width() as i32 - 7, 9),
                (100, f.height() as i32 - 4),
                (37, 61),
            ] {
                let p = Pointer::from_words(
                    (x as u16 as u32) | (y as u16 as u32) << 16,
                    area::POINTER_SHOWN,
                    0xaaaa | 0x5555 << 16,
                );
                assert_eq!((p.x as i32, p.y as i32), (x, y));
                for sy in 0..f.shown_height() {
                    let mut out = vec![0x0001_0001u32; PIXEL_WORDS];
                    // SAFETY: PIXEL_WORDS words; sy in the picture.
                    unsafe { pointer_over(f, p, rows.as_ptr(), sy, out.as_mut_ptr()) };
                    for sx in 0..SHOWN_WIDTH {
                        let got = out[sx / 2] >> (16 * (sx % 2)) & 0xffff;
                        let (fx, fy) = ((sx / f.scale()) as i32 - x, (sy / f.scale()) as i32 - y);
                        let v = if (0..16).contains(&fx) && (0..16).contains(&fy) {
                            rows[fy as usize] >> (30 - 2 * fx) & 3
                        } else {
                            0
                        };
                        let want = match v {
                            0 => 1,
                            1 => 0xaaaa,
                            _ => 0x5555,
                        };
                        assert_eq!(got, want, "{f:?} at ({x}, {y}): pixel ({sx}, {sy})");
                    }
                }
            }
        }
        // hidden: nothing
        let p = Pointer::from_words(0, 0, 0xffff);
        let mut out = vec![0u32; PIXEL_WORDS];
        // SAFETY: as above.
        unsafe { pointer_over(FORMATS[0], p, [!0u32; 16].as_ptr(), 0, out.as_mut_ptr()) };
        assert!(out.iter().all(|&w| w == 0));
    }

    #[test]
    fn the_table() {
        let pal: [u32; 16] = core::array::from_fn(|i| 0x100 + i as u32);
        let mut t = vec![0u32; area::LUT_WORDS];
        // SAFETY: LUT_WORDS is enough (`formats`).
        unsafe {
            lut(
                Format {
                    depth: 4,
                    small: false,
                    tall: false,
                },
                |i| pal[i],
                t.as_mut_ptr(),
            )
        };
        assert_eq!(t[0x3a], 0x103 | 0x10a << 16);
        // 8 bits: each byte's colour, twice
        let pal8: [u32; 256] = core::array::from_fn(|i| 0x8000 | i as u32);
        // SAFETY: as above.
        unsafe {
            lut(
                Format {
                    depth: 8,
                    small: true,
                    tall: false,
                },
                |i| pal8[i],
                t.as_mut_ptr(),
            )
        };
        assert_eq!(t[0xc5], 0x80c5 | 0x80c5 << 16);
        assert_eq!(t[0xff], 0x80ff | 0x80ff << 16);
        // SAFETY: as above.
        unsafe {
            lut(
                Format {
                    depth: 2,
                    small: true,
                    tall: false,
                },
                |i| pal[i],
                t.as_mut_ptr(),
            )
        };
        // 0b00_01_10_11: each pixel twice
        assert_eq!(
            &t[0x1b * 4..0x1b * 4 + 4],
            &[
                0x100 | 0x100 << 16,
                0x101 | 0x101 << 16,
                0x102 | 0x102 << 16,
                0x103 | 0x103 << 16
            ]
        );
    }
}
