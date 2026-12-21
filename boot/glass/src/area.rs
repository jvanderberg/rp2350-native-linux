//! The display area: 172 KiB of SRAM at `BASE`, all but the first 4 KiB of
//! what the `sram-text` MTD has when the display is off (the boot stub then
//! gives that MTD only what is below `BASE`, boot/src/fdt.rs: it stays, so
//! the MTDs keep their numbers and the kernel finds its root, mtdblock1). Its first `LINUX` bytes
//! are shared with Linux (linux/drivers/rp2350/rp2350-glass.h has the same
//! layout: keep the two in step); the rest is core 1's.
//!
//! There is one display, and the console on view has all of it: text (the
//! grid, the font and the pairs) or a framebuffer (`FB`, over the same
//! SRAM), as its owner word says. A program that takes the screen
//! (an X server) writes the framebuffer; leaving it, the console driver
//! puts its font back.
//!
//! Every header field is a little-endian u32; each side writes only its own.
//!
//! | Offset | What | Written by |
//! |---|---|---|
//! | 0x000 | magic "GLAS", once the display runs | core 1 |
//! | 0x004 | version | core 1 |
//! | 0x008 | width \| height << 16, pixels | core 1 |
//! | 0x00c | frames shown | core 1 |
//! | 0x010 | the mode (`mode::MODES` index + 1; 0: off) | core 1 |
//! | 0x014 | the last request done: its number << 16 \| `ACK_*` | core 1 |
//! | 0x018 | what core 1 can do: `FEATURE_*` bits (0: none of them, an older core 1) | core 1 |
//! | 0x01c | the framebuffer shown this frame: its offset from `FB` (see 0x040) | core 1 |
//! | 0x020 | what is shown: 0 a test pattern, 1 text (the fields below), 2 the framebuffer | Linux |
//! | 0x024 | columns \| rows << 16 | Linux |
//! | 0x028 | cell width \| cell height << 8, pixels | Linux |
//! | 0x02c | flags: bit 0 blank | Linux |
//! | 0x030 | cursor column \| row << 16 | Linux |
//! | 0x034 | cursor: first line \| last line << 8 \| shown << 16 | Linux |
//! | 0x038 | a mode change: its number << 16 \| the mode (0: off) | Linux |
//! | 0x03c | the framebuffer's format (`fb`): depth (1 at 640 wide only, 2, 4, or 8 at 320 wide only) \| 320 wide << 8 \| 320x240 << 9 (8-bit only, `FEATURE_TALL8`) | Linux |
//! | 0x040 | the framebuffer to show: its offset from `FB` (0: the first), a multiple of 4 that leaves it inside `FB_MAX`; taken at each frame's start (`FEATURE_FLIP`) | Linux |
//! | 0x044 | the pointer's top left corner: x \| y << 16, i16s, in framebuffer pixels (`FEATURE_POINTER`) | Linux |
//! | 0x048 | the pointer: bit 0 shown | Linux |
//! | 0x04c | the pointer's colours: 1 \| 2 << 16, RGB565 | Linux |
//! | 0x050 | how many modes there are (at most `MODES_MAX`) | core 1 |
//! | 0x054 | each mode: width \| height << 16, then its refresh in mHz | core 1 |
//! | 0x094 | a copy into the framebuffer shown, its DMA channel and the XIP stream set up: its rows, first \| end << 16, which core 1 gives the stream behind its reads and then clears this; 0 none (`FEATURE_COPY`) | Linux, core 1 |
//! | 0x098 | the copy's state (core 1's `COPY_*`) \| its frame count's low byte << 8 \| the rows core 1 has read of that frame's picture << 16, for checks | core 1 |
//! | 0x0a0 | the framebuffer's palette: 16 RGB565 u16s (8-bit pixels: at 0x25700) | Linux |
//! | 0x100 | the grid: `GRID_CELLS` u16 cells, row by row | Linux |
//! | 0x4100 | the font: `FONT_GLYPHS` glyphs of `FONT_ROWS` u16 rows | Linux |
//! | 0x8100 | the colour pairs: `PAIRS` u32s, fg << 16 \| bg, RGB565 | Linux |
//! | 0x100 | or the framebuffer, up to 150 KiB, row by row (`fb`): one, or two of up to 75 KiB to flip between (0x040) | Linux |
//! | 0x25700 | with 8-bit pixels, their palette after the framebuffers: 256 RGB565 u16s (`FEATURE_DEPTH8`) | Linux |
//! | 0x25900 | the pointer's picture: 16 u32 rows of 16 2-bit pixels, the leftmost in bits 31:30; 0 none, 1 and 2 its colours (0x04c), 3 colour 2 | Linux |
//! | 0x25940 | nothing: core 1's part starts on the next page, past what /dev/glass maps | |
//! | 0x26000 | core 1's: its vector table, the DMA list, the blanking lines, the stream (or the framebuffer's lines) | core 1 |
//!
//! "Linux" is the kernel's console driver, or a program that has the
//! console in graphics mode and the area mapped (/dev/glass).
//!
//! A mode change: Linux writes a request with the next number (one more
//! than the acknowledged one); core 1, between two blocks, stops the
//! HSTX and its DMA, starts the new mode (or leaves it off), sets the size
//! and the mode, then acknowledges. The grid and the font stay as they
//! are: Linux refits the grid to the new size.
//!
//! A cell is the glyph in bits 7:0 and its colour pair in 15:8: any of
//! 65536 colours on any other, 256 pairs at a time. The kernel's console
//! fills the pairs with VGA's attributes (pair `a` is foreground `a & 15`
//! on background `a >> 4`), so its cells are VGA text cells. A glyph row
//! is a u16, its leftmost pixel in bit 15; glyph g's row r is at
//! `FONT + 2 * (g * FONT_ROWS + r)`.

pub const BASE: u32 = 0x2003_d000;
pub const SIZE: u32 = 0x2_b000;
/// Text's part of what Linux writes: the header, the grid, the font and the pairs.
pub const SHARED: u32 = 0x8500;
/// What Linux maps: the header, the framebuffer (over the text) and the
/// pointer's picture.
pub const LINUX: u32 = 0x2_5940;

pub const MAGIC: u32 = u32::from_le_bytes(*b"GLAS");
pub const VERSION: u32 = 4;

pub const MAGIC_OFF: usize = 0x000;
pub const VERSION_OFF: usize = 0x004;
pub const SIZE_OFF: usize = 0x008;
pub const FRAMES_OFF: usize = 0x00c;
pub const MODE_OFF: usize = 0x010;
pub const ACK_OFF: usize = 0x014;
pub const FEATURES_OFF: usize = 0x018;
pub const SHOWN_AT_OFF: usize = 0x01c;
pub const OWNER_OFF: usize = 0x020;
pub const GRID_SIZE_OFF: usize = 0x024;
pub const CELL_OFF: usize = 0x028;
pub const FLAGS_OFF: usize = 0x02c;
pub const CURSOR_OFF: usize = 0x030;
pub const CURSOR_SHAPE_OFF: usize = 0x034;
pub const REQUEST_OFF: usize = 0x038;
pub const FB_FORMAT_OFF: usize = 0x03c;
pub const SHOW_AT_OFF: usize = 0x040;
pub const POINTER_AT_OFF: usize = 0x044;
pub const POINTER_OFF: usize = 0x048;
pub const POINTER_COLOURS_OFF: usize = 0x04c;
pub const MODES_OFF: usize = 0x050;
pub const MODES_MAX: usize = 8;
const _: () = assert!(crate::mode::MODES.len() <= MODES_MAX);
pub const COPY_OFF: usize = 0x094;
pub const COPY_STATUS_OFF: usize = 0x098;
const _: () = assert!(MODES_OFF + 4 + 8 * MODES_MAX <= COPY_OFF);
pub const PALETTE_OFF: usize = 0x0a0;
const _: () = assert!(MODES_OFF + 4 + 8 * MODES_MAX <= PALETTE_OFF);

/// The owner word's values.
pub const OWNER_PATTERN: u32 = 0;
pub const OWNER_TEXT: u32 = 1;
pub const OWNER_FB: u32 = 2;

/// The framebuffer, `fb::Format::bytes` long.
pub const FB: usize = 0x100;
pub const FB_MAX: usize = 640 * 480 / 2;
/// The pointer's picture (`POINTER_ROWS` u32s), after the framebuffer.
pub const POINTER: usize = FB + FB_MAX;
pub const POINTER_ROWS: usize = 16;
/// With 8-bit pixels, their palette: 256 RGB565 u16s at the framebuffer's
/// end, so two 320x200 framebuffers (64000 bytes each) still fit before it.
pub const PALETTE8: usize = POINTER - 512;
/// The framebuffers' room with 8-bit pixels: up to their palette.
pub const FB_MAX8: usize = PALETTE8 - FB;
const _: () = assert!(PALETTE8 == 0x2_5700 && 2 * 320 * 200 <= FB_MAX8);
const _: () = assert!(POINTER + 4 * POINTER_ROWS == LINUX as usize);

/// What core 1 does (`FEATURES_OFF`): flips between framebuffers
/// (`SHOW_AT_OFF`), draws the pointer (`POINTER_*`), and feeds a copy
/// into the framebuffer to the XIP stream behind its reads, so that a
/// frame shows all of it or none (`COPY_OFF`); and shows 320x200 with
/// 8-bit pixels, from a palette of 256 (`PALETTE8`).
pub const FEATURE_FLIP: u32 = 1 << 0;
pub const FEATURE_POINTER: u32 = 1 << 1;
pub const FEATURE_COPY: u32 = 1 << 2;
pub const FEATURE_DEPTH8: u32 = 1 << 3;
/// 320x240 framebuffers of 8-bit pixels (`FB_FORMAT_OFF` bit 9): one fits
/// before `PALETTE8`, so they don't flip.
pub const FEATURE_TALL8: u32 = 1 << 4;
/// 640x480 with 1-bit pixels, MSB first, palette entries 0 and 1.
pub const FEATURE_DEPTH1: u32 = 1 << 5;
pub const POINTER_SHOWN: u32 = 1 << 0;

/// A mode change's outcome (`ACK_OFF`'s low bits).
pub const ACK_DONE: u32 = 0;
pub const ACK_NO_MODE: u32 = 1;
/// Not at this CPU speed, or too big for the area.
pub const ACK_CANT: u32 = 2;

pub const FLAG_BLANK: u32 = 1 << 0;
pub const CURSOR_SHOWN: u32 = 1 << 16;

pub const GRID: usize = 0x100;
pub const GRID_CELLS: usize = 8192;
pub const FONT: usize = 0x4100;
pub const FONT_GLYPHS: usize = 256;
pub const FONT_ROWS: usize = 32;
pub const CELL_W_MAX: usize = 16;
pub const CELL_H_MAX: usize = FONT_ROWS;
pub const PAIRS_OFF: usize = 0x8100;
pub const PAIRS: usize = 256;

const _: () =
    assert!(GRID + 2 * GRID_CELLS == FONT && FONT + 2 * FONT_GLYPHS * FONT_ROWS == PAIRS_OFF);
const _: () = assert!(PAIRS_OFF + 4 * PAIRS == SHARED as usize);

// ---- core 1's part -----------------------------------------------------------------

/// Where core 1's part starts: the page after the shared part, so a
/// program's mapping of the shared part (/dev/glass, whole pages) can't
/// reach it.
pub const CORE1: usize = 0x2_6000;
/// Core 1's vector table while the display runs (512-byte aligned: 68
/// entries round up to 128).
pub const VTOR: usize = CORE1;
pub const VTOR_WORDS: usize = 16 + 52;
/// The DMA control list (`list`): 16 bytes a block.
pub const LIST: usize = CORE1 + 0x200;
pub const LIST_MAX_BLOCKS: usize = 128;
/// The blanking lines: `BLANK_OFF_LINES` copies of the line outside the
/// vertical sync, then `BLANK_ON_LINES` of the line inside it.
pub const BLANK: usize = CORE1 + 0xa00;
pub const BLANK_OFF_LINES: usize = 40;
pub const BLANK_ON_LINES: usize = 10;
/// A black active line (`fb::black_line`), for the framebuffer's borders:
/// 32-byte aligned, for the DMA's read ring.
pub const BLACK: usize = CORE1 + 0xf80;
/// The list's start address, which the last block copies back into the
/// control channel's read address.
pub const WRAP: usize = BLACK + 32;
/// The ring of stream words (`pio`) that a DMA channel feeds the PIO:
/// aligned to its size, for the DMA's read ring.
pub const STREAM: usize = 0x2_7000;
pub const STREAM_BITS: u32 = 14;
pub const STREAM_BYTES: usize = 1 << STREAM_BITS;

/// The framebuffer's lines as they go out, over the stream (unused then):
/// two buffers of `fb::BLOCK_LINES` lines, and the table core 1 makes the
/// pixels with.
pub const LINES: usize = STREAM;
pub const LINES_BYTES: usize = 0x1500;
pub const LUT: usize = STREAM + 0x3000;
pub const LUT_WORDS: usize = 1024;

const _: () = assert!(CORE1.is_multiple_of(4096) && CORE1 >= LINUX as usize && SHARED <= LINUX);
const _: () = assert!(
    BLACK.is_multiple_of(32)
        && BLANK + 4 * crate::hstx::BLANK_WORDS * (BLANK_OFF_LINES + BLANK_ON_LINES) <= BLACK
);
const _: () =
    assert!(LINES + 2 * LINES_BYTES <= LUT && LUT + 4 * LUT_WORDS == STREAM + STREAM_BYTES);
const _: () = assert!(4 * crate::fb::BLOCK_LINES * crate::fb::LINE_WORDS <= LINES_BYTES);
const _: () = assert!(VTOR.is_multiple_of(512) && VTOR >= CORE1 && VTOR + 4 * VTOR_WORDS <= LIST);
const _: () = assert!(LIST + 16 * LIST_MAX_BLOCKS <= BLANK);
// aligned to its size where it is, for the DMA's read ring
const _: () = assert!(
    WRAP + 4 <= STREAM
        && (BASE as usize + STREAM).is_multiple_of(STREAM_BYTES)
        && STREAM + STREAM_BYTES == SIZE as usize
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode::MODES;

    #[test]
    fn every_mode_fits() {
        for m in &MODES {
            assert!(
                usize::from(m.v.front.max(m.v.back)) <= BLANK_OFF_LINES,
                "{}",
                m.name
            );
            assert!(usize::from(m.v.sync) <= BLANK_ON_LINES, "{}", m.name);
            assert!(crate::list::blocks(m) <= LIST_MAX_BLOCKS, "{}", m.name);
            // a line of the narrowest cells fits the stream's ring
            assert!(
                4 * crate::pio::max_line_words(m.width() / 4) <= STREAM_BYTES,
                "{}",
                m.name
            );
        }
    }
}
