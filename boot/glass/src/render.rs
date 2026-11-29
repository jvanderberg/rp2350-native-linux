//! Scanlines from the text grid: one RGB332 byte per pixel, four to a
//! word, the leftmost pixel in the low byte (`hstx::EXPAND_TMDS`).
//!
//! The text sits in the middle of the screen (its left edge on a word),
//! black around it. A cell's glyph row comes from the font; its colours from
//! the palette by the cell's attribute: the foreground in bits 11:8, the
//! background in 15:12. Bit 15 is the background's intensity, not blink, as
//! fbcon takes it: the VT puts a bright background (`ESC [ 10x m`) there,
//! and with blink a bright background's text vanished half the time (mc's
//! selection bar and its F-key labels). The cursor blinks at about 2 Hz. Until Linux has set the grid up (`area`'s
//! owner word), the screen shows a test pattern: the 16 palette colours as
//! bars inside a white frame.
//!
//! Everything here is inlined into core 1's DMA handler, which runs from
//! SRAM (and while Linux writes flash): nothing in it may call into flash.

use crate::area;

/// Lines drawn at a time: each half of the ring, and each active DMA block.
pub const LINES_PER_BLOCK: usize = 8;

/// The nearest RGB332 colour, as the HSTX sends it: red and green 0, 32, ..
/// 224 (their 3 bits at the top of the lane's 8), blue 0, 64, 128, 192.
/// Rounded, not truncated: truncating made VGA's blue (170) 128, a dark
/// navy, and its greys yellow (blue 128 under red and green 160).
pub const fn rgb332(r: u8, g: u8, b: u8) -> u8 {
    const fn level(v: u8, step: u16, max: u16) -> u8 {
        let l = (v as u16 + step / 2) / step;
        (if l > max { max } else { l }) as u8
    }
    level(r, 32, 7) << 5 | level(g, 32, 7) << 2 | level(b, 64, 3)
}

/// The VGA text palette, by attribute colour (blue is bit 0).
pub const VGA_PALETTE: [u8; 16] = [
    rgb332(0, 0, 0),
    rgb332(0, 0, 170),
    rgb332(0, 170, 0),
    rgb332(0, 170, 170),
    rgb332(170, 0, 0),
    rgb332(170, 0, 170),
    rgb332(170, 85, 0),
    rgb332(170, 170, 170),
    rgb332(85, 85, 85),
    rgb332(85, 85, 255),
    rgb332(85, 255, 85),
    rgb332(85, 255, 255),
    rgb332(255, 85, 85),
    rgb332(255, 85, 255),
    rgb332(255, 255, 85),
    rgb332(255, 255, 255),
];

/// A nibble of glyph bits (bit 3 the leftmost pixel) as a byte mask.
const NIBBLE: [u32; 16] = {
    let mut t = [0u32; 16];
    let mut n = 0;
    while n < 16 {
        let mut k = 0;
        while k < 4 {
            if n & (8 >> k) != 0 {
                t[n] |= 0xff << (8 * k);
            }
            k += 1;
        }
        n += 1;
    }
    t
};

// The tables the renderer reads, as statics in `.data` so they are in SRAM
// on the board: a `const` table would be read from flash (`.rodata`).
#[cfg_attr(target_os = "none", unsafe(link_section = ".data.glass_nibble"))]
static NIBBLE_RAM: [u32; 16] = NIBBLE;
#[cfg_attr(target_os = "none", unsafe(link_section = ".data.glass_palette"))]
static PALETTE_RAM: [u8; 16] = VGA_PALETTE;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cursor {
    pub col: usize,
    pub row: usize,
    /// The cell lines it covers, from the top.
    pub first: usize,
    pub last: usize,
}

/// The screen as the shared area has it, checked.
pub struct Screen<'a> {
    pub grid: &'a [u16],
    pub font: &'a [u16],
    pub palette: [u8; 16],
    /// None: Linux hasn't set a grid up (or it doesn't fit): the test pattern.
    pub text: Option<Text>,
    pub cursor: Option<Cursor>,
    pub blank: bool,
    pub frames: u32,
    /// The palette's colours, each in all four bytes of a word.
    pub palw: [u32; 16],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Text {
    pub cols: usize,
    pub rows: usize,
    pub cw: usize,
    pub ch: usize,
}

#[inline(always)]
fn word(shared: &[u32], off: usize) -> u32 {
    // SAFETY: an in-bounds, aligned u32 that Linux may be writing; a torn
    // value is checked like any other.
    unsafe { core::ptr::read_volatile(shared.as_ptr().add(off / 4)) }
}

impl<'a> Screen<'a> {
    /// From the shared part of the area (`area::SHARED` bytes), for a
    /// `width` x `height` mode.
    #[inline(always)]
    pub fn from_shared(shared: &'a [u32], width: usize, height: usize) -> Screen<'a> {
        assert!(shared.len() * 4 >= area::SHARED as usize);
        let base = shared.as_ptr() as *const u8;
        // SAFETY: within `shared` (checked above) and aligned (u32 based).
        let grid = unsafe { core::slice::from_raw_parts(base.add(area::GRID) as *const u16, area::GRID_CELLS) };
        let font = unsafe {
            core::slice::from_raw_parts(base.add(area::FONT) as *const u16, area::FONT_GLYPHS * area::FONT_ROWS)
        };
        let mut palette = [0u8; 16];
        for i in 0..4 {
            palette[4 * i..4 * i + 4].copy_from_slice(&word(shared, area::PALETTE_OFF + 4 * i).to_le_bytes());
        }
        let size = word(shared, area::GRID_SIZE_OFF);
        let cell = word(shared, area::CELL_OFF);
        let (cols, rows) = ((size & 0xffff) as usize, (size >> 16) as usize);
        let (cw, ch) = ((cell & 0xff) as usize, (cell >> 8 & 0xff) as usize);
        let fits = (1..=area::CELL_W_MAX).contains(&cw)
            && (1..=area::CELL_H_MAX).contains(&ch)
            && cols > 0
            && rows > 0
            && cols * cw <= width
            && rows * ch <= height
            && cols * rows <= area::GRID_CELLS
            && cols * cw <= MAX_TEXT_PX;
        let text = (word(shared, area::OWNER_OFF) == 1 && fits).then_some(Text { cols, rows, cw, ch });
        let cur = word(shared, area::CURSOR_OFF);
        let shape = word(shared, area::CURSOR_SHAPE_OFF);
        let cursor = (shape & area::CURSOR_SHOWN != 0).then_some(Cursor {
            col: (cur & 0xffff) as usize,
            row: (cur >> 16) as usize,
            first: (shape & 0xff) as usize,
            last: (shape >> 8 & 0xff) as usize,
        });
        Screen {
            grid,
            font,
            palette,
            text,
            cursor,
            blank: word(shared, area::FLAGS_OFF) & area::FLAG_BLANK != 0,
            frames: word(shared, area::FRAMES_OFF),
            palw: palette.map(|c| u32::from(c) * 0x0101_0101),
        }
    }

    /// Line `y` of a `width` x `height` screen into `out` (`width / 4` words).
    #[inline(always)]
    pub fn line(&self, width: usize, height: usize, y: usize, out: &mut [u32]) {
        let out = &mut out[..width / 4];
        let Some(t) = self.text else {
            test_pattern(width, height, y, out);
            return;
        };
        let (tw, th) = (t.cols * t.cw, t.rows * t.ch);
        let x0 = ((width - tw) / 2) & !3;
        let y0 = (height - th) / 2;
        if self.blank || y < y0 || y >= y0 + th {
            out.fill(0);
            return;
        }
        // the borders: left, and right from the word the text ends in
        out[..x0 / 4].fill(0);
        out[(x0 + tw) / 4..].fill(0);
        let (r, gl) = ((y - y0) / t.ch, (y - y0) % t.ch);
        let blink_on = (self.frames / 16) & 1 == 0;
        // SAFETY: from_shared checked cols * rows <= GRID_CELLS (the grid's
        // length) and r < rows; a glyph row's index, (glyph < 256) * 32 + (gl
        // < ch <= 32), is inside the font; x0 + tw <= width, so the cells'
        // words are inside `out`.
        let cursor_col = match self.cursor {
            Some(c) if blink_on && c.row == r && c.col < t.cols && (c.first..=c.last).contains(&gl) => c.col,
            _ => usize::MAX,
        };
        unsafe {
            let row = self.grid.as_ptr().add(r * t.cols);
            let font = self.font.as_ptr().add(gl);
            let o = out.as_mut_ptr().add(x0 / 4);
            match t.cw {
                8 => cells_w::<2>(row, t.cols, font, &self.palw, o),
                12 => cells_w::<3>(row, t.cols, font, &self.palw, o),
                16 => cells_w::<4>(row, t.cols, font, &self.palw, o),
                4 => cells_w::<1>(row, t.cols, font, &self.palw, o),
                // the stream path draws the cursor itself
                5..=15 => return cells_stream(row, t.cols, t.cw, font, &self.palw, cursor_col, o),
                _ => cells_px(row, t.cols, t.cw, font, &self.palw, &self.palette, o as *mut u8),
            }
            // the cursor: its cell again, with the glyph's bits inverted
            if cursor_col != usize::MAX {
                let cell = row.add(cursor_col);
                if t.cw % 4 == 0 {
                    let n = t.cw / 4;
                    cell_words(*cell, !glyph_bits(*cell, font), &self.palw, n, o.add(cursor_col * n));
                } else {
                    // bytes, not words: a word would spill into the next cell
                    let px = (o as *mut u8).add(cursor_col * t.cw);
                    cell_px(*cell, !glyph_bits(*cell, font), t.cw, &self.palette, px);
                }
            }
        }
    }
}

/// The most text pixels a line has, for `cells_stream`'s bit stream.
const MAX_TEXT_PX: usize = 1280;

/// Colour runs `cells_stream` keeps track of; a row with more falls back
/// to working its colours out a word at a time.
const MAX_RUNS: usize = 64;

/// A row of cells 5 to 15 pixels wide (other than 8 and 12), in two passes.
/// First the cells' glyph bits into one bit stream (MSB first), noting
/// where the colours change (runs: most rows have one). Then each run's
/// words, four pixels each, from the stream with the run's colours; the
/// word where two runs meet takes its low bytes from the first.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
unsafe fn cells_stream(
    row: *const u16,
    cols: usize,
    cw: usize,
    font: *const u16,
    palw: &[u32; 16],
    cursor_col: usize,
    out: *mut u32,
) {
    let mut stream = [0u32; MAX_TEXT_PX / 32 + 1];
    // each run: its first pixel << 16 | the cells' colour attribute
    let mut runs = [0u32; MAX_RUNS];
    let mut nruns = 0;
    let mut attr = u32::MAX;
    // pass 1: the glyph rows, top-aligned in a u32, packed MSB first
    let top = 0xffff_0000_u32 << (16 - cw);
    let mut acc = 0u32;
    let mut n = 0;
    let mut j = 0;
    let mut x = 0;
    for c in 0..cols {
        // SAFETY: the caller's: cols cells at row; cols * cw <= MAX_TEXT_PX
        // (from_shared checks it), so j stays inside the stream.
        unsafe {
            let cell = *row.add(c);
            let a = u32::from(cell >> 8);
            if a != attr {
                attr = a;
                if nruns < MAX_RUNS {
                    *runs.get_unchecked_mut(nruns) = (x as u32) << 16 | a;
                }
                nruns += 1;
            }
            let mut g = glyph_bits(cell, font) << 16;
            if c == cursor_col {
                g = !g;
            }
            g &= top;
            acc |= g >> n;
            n += cw;
            x += cw;
            if n >= 32 {
                *stream.get_unchecked_mut(j) = acc;
                j += 1;
                n -= 32;
                // the bits that didn't fit (none when n is 0)
                acc = if n == 0 { 0 } else { g << (cw - n) };
            }
        }
    }
    if n > 0 {
        // SAFETY: as above.
        unsafe { *stream.get_unchecked_mut(j) = acc };
    }
    let colours = |a: u32| -> (u32, u32) {
        let bg = palw[(a >> 4 & 15) as usize];
        (bg, palw[(a & 15) as usize] ^ bg)
    };
    let words = x.div_ceil(4);
    if nruns > MAX_RUNS {
        // SAFETY: the caller's, as for the runs.
        unsafe { stream_words_cellwise(row, cols, cw, palw, &stream, words, out) };
        return;
    }
    // pass 2: each run's words
    for r in 0..nruns {
        let (start, a) = ((runs[r] >> 16) as usize, runs[r] & 0xffff);
        let end = if r + 1 < nruns { (runs[r + 1] >> 16) as usize } else { x };
        let (bgw, xw) = colours(a);
        let (w0, w1) = (start / 4, end.div_ceil(4));
        // the word shared with the run before: its low start % 4 bytes
        // are that run's (written already)
        // SAFETY: the words are inside the text's (w1 <= words), the
        // stream's index w / 8 inside the stream.
        unsafe {
            let keep = (1u32 << (8 * (start % 4))).wrapping_sub(1);
            let before = *out.add(w0) & keep;
            let mut w = w0;
            // to a stream word's start, a word at a time
            while w < w1 && w % 8 != 0 {
                let nib = *stream.get_unchecked(w / 8) >> (28 - 4 * (w % 8)) & 15;
                *out.add(w) = bgw ^ (xw & NIBBLE_RAM[nib as usize]);
                w += 1;
            }
            // whole stream words: eight words each
            while w + 8 <= w1 {
                let sw = *stream.get_unchecked(w / 8);
                let o = out.add(w);
                for k in 0..8 {
                    *o.add(k) = bgw ^ (xw & NIBBLE_RAM[(sw >> (28 - 4 * k) & 15) as usize]);
                }
                w += 8;
            }
            while w < w1 {
                let nib = *stream.get_unchecked(w / 8) >> (28 - 4 * (w % 8)) & 15;
                *out.add(w) = bgw ^ (xw & NIBBLE_RAM[nib as usize]);
                w += 1;
            }
            if start % 4 != 0 {
                *out.add(w0) = before | (*out.add(w0) & !keep);
            }
        }
    }
    // the partial last word's pixels past the text: black
    if x % 4 != 0 {
        // SAFETY: words - 1 is the text's last word.
        unsafe {
            let keep = (1u32 << (8 * (x % 4))) - 1;
            *out.add(words - 1) &= keep;
        }
    }
}

/// `cells_stream`'s second pass for a row of many colours: each word's
/// colours from the cells it covers (at most two: cells are wider than a
/// word). Inlined like the rest: the handler may call nothing in flash.
#[inline(always)]
unsafe fn stream_words_cellwise(row: *const u16, cols: usize, cw: usize, palw: &[u32; 16], stream: &[u32], words: usize, out: *mut u32) {
    // a cell's colours; black past the last cell (the partial last word)
    let colours = |c: usize| -> (u32, u32) {
        if c >= cols {
            return (0, 0);
        }
        // SAFETY: c < cols.
        let cell = unsafe { *row.add(c) };
        let bg = palw[usize::from(cell >> 12 & 15)];
        (bg, palw[usize::from(cell >> 8 & 15)] ^ bg)
    };
    let (mut bgw, mut xw) = colours(0);
    let mut c = 0;
    // what is left of cell c's pixels from this word on
    let mut rem = cw;
    let mut sw = 0u32;
    for w in 0..words {
        if w % 8 == 0 {
            sw = stream[w / 8];
        }
        let mask = NIBBLE_RAM[(sw >> 28) as usize];
        sw <<= 4;
        let first = bgw ^ (xw & mask);
        let v = if rem > 4 {
            rem -= 4;
            first
        } else {
            c += 1;
            (bgw, xw) = colours(c);
            if rem == 4 {
                rem = cw;
                first
            } else {
                // cell c - 1 has the low rem bytes, cell c the rest
                let m = (1u32 << (8 * rem)) - 1;
                rem = cw + rem - 4;
                (first & m) | ((bgw ^ (xw & mask)) & !m)
            }
        };
        // SAFETY: the caller's: words words at out.
        unsafe { *out.add(w) = v };
    }
}

/// A cell's glyph row: bit 15 the leftmost pixel.
#[inline(always)]
unsafe fn glyph_bits(cell: u16, font: *const u16) -> u32 {
    // SAFETY: the caller's: font + 32 * glyph is a glyph row.
    u32::from(unsafe { *font.add(usize::from(cell & 0xff) * area::FONT_ROWS) })
}

/// One cell `n` words wide (a width a multiple of 4).
#[inline(always)]
unsafe fn cell_words(cell: u16, bits: u32, palw: &[u32; 16], n: usize, o: *mut u32) {
    let bgw = palw[usize::from(cell >> 12 & 15)];
    let xw = palw[usize::from(cell >> 8 & 15)] ^ bgw;
    for k in 0..n {
        // SAFETY: the caller's: n words at o.
        unsafe { *o.add(k) = bgw ^ (xw & NIBBLE_RAM[(bits >> (12 - 4 * k) & 15) as usize]) };
    }
}

/// A row of `cols` cells `N` words (4N pixels) wide.
#[inline(always)]
unsafe fn cells_w<const N: usize>(row: *const u16, cols: usize, font: *const u16, palw: &[u32; 16], out: *mut u32) {
    let mut o = out;
    for c in 0..cols {
        // SAFETY: the caller's: cols cells at row, cols * N words at out.
        unsafe {
            let cell = *row.add(c);
            cell_words(cell, glyph_bits(cell, font), palw, N, o);
            o = o.add(N);
        }
    }
}

/// One cell `cw` pixels wide, a byte a pixel.
#[inline(always)]
unsafe fn cell_px(cell: u16, bits: u32, cw: usize, palette: &[u8; 16], px: *mut u8) {
    let bg = palette[usize::from(cell >> 12 & 15)];
    let x = palette[usize::from(cell >> 8 & 15)] ^ bg;
    for i in 0..cw {
        // a pixel's bit as 0 or 0xff
        let on = ((bits << (16 + i)) as i32 >> 31) as u8;
        // SAFETY: the caller's: cw bytes at px.
        unsafe { *px.add(i) = bg ^ (x & on) };
    }
}

/// A row of `cols` cells `cw` pixels wide (any width). Each cell whose
/// words end inside the text is written four pixels to an unaligned word
/// store (the M33 allows them to SRAM), its last word spilling into the
/// next cells, which then write over it; the cells at the end, a byte a
/// pixel, so nothing is written past the text.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
unsafe fn cells_px(
    row: *const u16,
    cols: usize,
    cw: usize,
    font: *const u16,
    palw: &[u32; 16],
    palette: &[u8; 16],
    out: *mut u8,
) {
    let n = cw.div_ceil(4);
    // the cells whose n words stay inside the text
    let fast = if cols * cw < 4 * n { 0 } else { ((cols * cw - 4 * n) / cw + 1).min(cols) };
    let mut px = out;
    for c in 0..cols {
        // SAFETY: the caller's: cols cells at row, cols * cw bytes at out;
        // a word spill stays inside the text (c < fast).
        unsafe {
            let cell = *row.add(c);
            let bits = glyph_bits(cell, font);
            if c < fast {
                let bgw = palw[usize::from(cell >> 12 & 15)];
                let xw = palw[usize::from(cell >> 8 & 15)] ^ bgw;
                for k in 0..n {
                    (px.add(4 * k) as *mut u32).write_unaligned(bgw ^ (xw & NIBBLE_RAM[(bits >> (12 - 4 * k) & 15) as usize]));
                }
            } else {
                cell_px(cell, bits, cw, palette, px);
            }
            px = px.add(cw);
        }
    }
}

/// The palette's 16 colours as bars, in a one-pixel white frame.
#[inline(always)]
fn test_pattern(width: usize, height: usize, y: usize, out: &mut [u32]) {
    let white = u32::from(PALETTE_RAM[15]) * 0x0101_0101;
    if y == 0 || y + 1 == height {
        out.fill(white);
        return;
    }
    for (i, w) in out.iter_mut().enumerate() {
        *w = u32::from(PALETTE_RAM[i * 4 * 16 / width]) * 0x0101_0101;
    }
    let last = out.len() - 1;
    out[0] = (out[0] & !0xff) | (white & 0xff);
    out[last] = (out[last] & 0x00ff_ffff) | (white & 0xff00_0000);
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::vec;
    use std::vec::Vec;

    /// A shared area in a word buffer, with Linux's side filled in.
    pub struct Fake {
        pub words: Vec<u32>,
    }
    impl Fake {
        pub fn new() -> Fake {
            Fake { words: vec![0; area::SHARED as usize / 4] }
        }
        pub fn set(&mut self, off: usize, v: u32) {
            self.words[off / 4] = v;
        }
        pub fn cell(&mut self, i: usize, v: u16) {
            let w = &mut self.words[(area::GRID + 2 * i) / 4];
            let sh = 16 * (i % 2);
            *w = (*w & !(0xffff << sh)) | u32::from(v) << sh;
        }
        pub fn glyph_row(&mut self, g: usize, r: usize, bits: u16) {
            let i = g * area::FONT_ROWS + r;
            let w = &mut self.words[(area::FONT + 2 * i) / 4];
            let sh = 16 * (i % 2);
            *w = (*w & !(0xffff << sh)) | u32::from(bits) << sh;
        }
        pub fn text(&mut self, cols: usize, rows: usize, cw: usize, ch: usize) {
            self.set(area::OWNER_OFF, 1);
            self.set(area::GRID_SIZE_OFF, (cols | rows << 16) as u32);
            self.set(area::CELL_OFF, (cw | ch << 8) as u32);
            for i in 0..4 {
                let p = &VGA_PALETTE[4 * i..4 * i + 4];
                self.set(area::PALETTE_OFF + 4 * i, u32::from_le_bytes([p[0], p[1], p[2], p[3]]));
            }
        }
    }

    pub fn frame(s: &Screen, width: usize, height: usize) -> Vec<u8> {
        let mut px = Vec::with_capacity(width * height);
        let mut line = vec![0u32; width / 4];
        for y in 0..height {
            s.line(width, height, y, &mut line);
            for w in &line {
                px.extend_from_slice(&w.to_le_bytes());
            }
        }
        px
    }

    /// Writes `px` (RGB332) as a binary PPM under target/, for looking at.
    fn save(name: &str, width: usize, height: usize, px: &[u8]) {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/glass-frames");
        std::fs::create_dir_all(&dir).unwrap();
        let mut f = std::format!("P6 {} {} 255\n", width, height).into_bytes();
        for &p in px {
            f.extend_from_slice(&[p & 0xe0, (p << 3) & 0xe0, (p << 6) & 0xc0]);
        }
        std::fs::write(dir.join(std::format!("{name}.ppm")), f).unwrap();
    }

    #[test]
    fn nibbles() {
        assert_eq!(NIBBLE[0b1000], 0x0000_00ff);
        assert_eq!(NIBBLE[0b0001], 0xff00_0000);
        assert_eq!(NIBBLE[0b1010], 0x00ff_00ff);
    }

    #[test]
    fn pattern_until_linux() {
        let f = Fake::new();
        let s = Screen::from_shared(&f.words, 640, 480);
        assert!(s.text.is_none());
        let px = frame(&s, 640, 480);
        assert_eq!(px[0], VGA_PALETTE[15]);
        assert_eq!(px[640 * 100 + 1], VGA_PALETTE[0]);
        assert_eq!(px[640 * 100 + 639], VGA_PALETTE[15]);
        assert_eq!(px[640 * 100 + 600], VGA_PALETTE[15]);
        assert_eq!(px[640 * 100 + 50], VGA_PALETTE[1]);
        save("pattern", 640, 480, &px);
    }

    /// A glyph whose rows spell out their own row number, so a wrong row shows.
    fn font(f: &mut Fake, cw: usize, ch: usize) {
        for g in 0..256 {
            for r in 0..ch {
                // the left pixel set on every glyph's every row; row r also
                // has pixel (r % cw) set
                let bits = (0x8000u16) | (0x8000u16 >> (r % cw));
                f.glyph_row(g, r, if g == 0 { 0 } else { bits });
            }
        }
    }

    #[test]
    fn cells_and_colours() {
        for (cw, ch) in [(8, 16), (6, 10), (10, 18), (12, 22), (16, 32)] {
            let (w, h) = (640, 480);
            let mut f = Fake::new();
            let (cols, rows) = (w / cw, h / ch);
            f.text(cols, rows, cw, ch);
            font(&mut f, cw, ch);
            // cell (col 2, row 1): glyph 'A' white on blue
            f.cell(cols + 2, 0x1f00 | 0x41);
            let s = Screen::from_shared(&f.words, w, h);
            assert_eq!(s.text, Some(Text { cols, rows, cw, ch }));
            let px = frame(&s, w, h);
            save(&std::format!("cells-{cw}x{ch}"), w, h, &px);
            let x0 = ((w - cols * cw) / 2) & !3;
            let y0 = (h - rows * ch) / 2;
            for r in 0..ch {
                let y = y0 + ch + r;
                for i in 0..cw {
                    let x = x0 + 2 * cw + i;
                    let on = i == 0 || i == r % cw;
                    let want = if on { VGA_PALETTE[15] } else { VGA_PALETTE[1] };
                    assert_eq!(px[y * w + x], want, "{cw}x{ch} row {r} px {i}");
                }
            }
            // an empty cell next to it: background black (attribute 0)
            assert_eq!(px[(y0 + ch) * w + x0 + 3 * cw], 0);
        }
    }

    #[test]
    fn cursor_and_bright_background() {
        let (w, h, cw, ch) = (640, 480, 8, 16);
        let mut f = Fake::new();
        f.text(80, 30, cw, ch);
        font(&mut f, cw, ch);
        f.set(area::CURSOR_OFF, 5 | 3 << 16);
        f.set(area::CURSOR_SHAPE_OFF, 14 | 15 << 8 | area::CURSOR_SHOWN);
        // a glyph at (0, 0), white on dark grey (bit 15: a bright black
        // background, not blink); the cursor's cell blank, grey on black
        f.cell(0, 0x8f41);
        f.cell(3 * 80 + 5, 0x0700);
        let s = Screen::from_shared(&f.words, w, h);
        let px = frame(&s, w, h);
        // cursor lines are inverted: the empty cell (5, 3) is grey there
        let y = 3 * ch + 14;
        assert!(px[y * w + 5 * cw..][..cw].iter().all(|&p| p == VGA_PALETTE[7]));
        assert!(px[(y - 1) * w + 5 * cw..][..cw].iter().all(|&p| p == 0));
        assert_eq!(px[0], VGA_PALETTE[15]);
        // half a second later: the cursor is off, the glyph still shows
        f.set(area::FRAMES_OFF, 16);
        let s = Screen::from_shared(&f.words, w, h);
        let px = frame(&s, w, h);
        assert!(px[y * w + 5 * cw..][..cw].iter().all(|&p| p == 0));
        assert_eq!(px[0], VGA_PALETTE[15]);
        // the cell's pixels are its glyph's white or its background, dark
        // grey (the bright black), and both show
        let cell: Vec<u8> = (0..ch).flat_map(|y| px[y * w..][..cw].to_vec()).collect();
        assert!(cell.iter().all(|&p| p == VGA_PALETTE[15] || p == VGA_PALETTE[8]));
        assert!(cell.contains(&VGA_PALETTE[8]));
    }

    #[test]
    fn a_grid_that_does_not_fit_is_ignored() {
        let mut f = Fake::new();
        f.text(81, 30, 8, 16);
        assert!(Screen::from_shared(&f.words, 640, 480).text.is_none());
        f.text(160, 90, 8, 8);
        assert!(Screen::from_shared(&f.words, 1280, 720).text.is_none());
        f.text(80, 30, 17, 16);
        assert!(Screen::from_shared(&f.words, 1360, 480).text.is_none());
    }

    #[test]
    fn centred() {
        // 1024x768 with a 10x18 font: 102 x 42 cells, 1020 x 756 pixels
        let mut f = Fake::new();
        f.text(102, 42, 10, 18);
        font(&mut f, 10, 18);
        for i in 0..102 * 42 {
            f.cell(i, 0x0741);
        }
        let s = Screen::from_shared(&f.words, 1024, 768);
        let px = frame(&s, 1024, 768);
        save("centred-1024x768-10x18", 1024, 768, &px);
        // the left edge on a word: no border left, four pixels right, six top and bottom
        assert!((0..6).all(|y| px[y * 1024..][..1024].iter().all(|&p| p == 0)));
        assert_eq!(px[6 * 1024], VGA_PALETTE[7]);
        assert_eq!(px[6 * 1024 + 1019], 0);
        assert_eq!(px[6 * 1024 + 1020], 0);
        assert_eq!(px[100 * 1024 + 1023], 0);
    }

    /// Every cell width against a plain pixel-by-pixel reference: random
    /// glyph rows, colours and blink bits, the cursor, both blink phases.
    #[test]
    fn every_width_matches_reference() {
        let mut seed = 0x1234_5678u32;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for &(width, height) in &[(640usize, 480usize), (1280, 720), (1024, 768), (720, 400)] {
            for (cw, runny) in (1..=16usize).flat_map(|cw| [(cw, false), (cw, true)]) {
                let ch = 16;
                let cols = (width / cw).min(area::GRID_CELLS / (height / ch));
                let rows = height / ch;
                let mut f = Fake::new();
                f.text(cols, rows, cw, ch);
                for g in 0..256 {
                    for r in 0..ch {
                        f.glyph_row(g, r, rnd() as u16);
                    }
                }
                // runny: the colours change at about one cell in eight
                let mut attr = rnd() as u16 & 0xff00;
                for i in 0..cols * rows {
                    if !runny || rnd() % 8 == 0 {
                        attr = rnd() as u16 & 0xff00;
                    }
                    f.cell(i, attr | (rnd() as u16 & 0xff));
                }
                let (cc, cr) = (rnd() as usize % cols, rnd() as usize % rows);
                f.set(area::CURSOR_OFF, (cc | cr << 16) as u32);
                f.set(area::CURSOR_SHAPE_OFF, 3 | 9 << 8 | area::CURSOR_SHOWN);
                for frames in [0u32, 16] {
                    f.set(area::FRAMES_OFF, frames);
                    let s = Screen::from_shared(&f.words, width, height);
                    assert!(s.text.is_some(), "{width}x{height} cw {cw}");
                    let got = frame(&s, width, height);
                    let blink_on = (frames / 16) & 1 == 0;
                    let (tw, th) = (cols * cw, rows * ch);
                    let (x0, y0) = (((width - tw) / 2) & !3, (height - th) / 2);
                    for y in 0..height {
                        for x in 0..width {
                            let want = if x < x0 || x >= x0 + tw || y < y0 || y >= y0 + th {
                                0
                            } else {
                                let (c, r, gx, gl) = ((x - x0) / cw, (y - y0) / ch, (x - x0) % cw, (y - y0) % ch);
                                let cell = s.grid[r * cols + c];
                                let mut bits = s.font[usize::from(cell & 0xff) * area::FONT_ROWS + gl];
                                if blink_on && c == cc && r == cr && (3..=9).contains(&gl) {
                                    bits = !bits;
                                }
                                let a = usize::from(cell >> 8);
                                if bits & (0x8000 >> gx) != 0 { s.palette[a & 15] } else { s.palette[a >> 4 & 15] }
                            };
                            assert_eq!(got[y * width + x], want, "{width}x{height} cw {cw} runny {runny} frames {frames} at ({x}, {y})");
                        }
                    }
                }
            }
        }
    }
}
