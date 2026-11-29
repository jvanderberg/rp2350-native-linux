//! The display area: 64 KiB of SRAM at `BASE`, the top of what the
//! `sram-text` MTD has when the display is off (the boot stub then gives
//! that MTD 64 KiB less, boot/src/fdt.rs). Its first `SHARED` bytes are
//! shared with Linux (linux/drivers/rp2350/rp2350-glass.h has the same
//! layout: keep the two in step); the rest is core 1's.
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
//! | 0x020 | 1: Linux draws (the fields below); 0: a test pattern | Linux |
//! | 0x024 | columns \| rows << 16 | Linux |
//! | 0x028 | cell width \| cell height << 8, pixels | Linux |
//! | 0x02c | flags: bit 0 blank | Linux |
//! | 0x030 | cursor column \| row << 16 | Linux |
//! | 0x034 | cursor: first line \| last line << 8 \| shown << 16 | Linux |
//! | 0x038 | a mode change: its number << 16 \| the mode (0: off) | Linux |
//! | 0x050 | how many modes there are (at most `MODES_MAX`) | core 1 |
//! | 0x054 | each mode: width \| height << 16, then its refresh in mHz | core 1 |
//! | 0x100 | the grid: `GRID_CELLS` u16 cells, row by row | Linux |
//! | 0x4100 | the font: `FONT_GLYPHS` glyphs of `FONT_ROWS` u16 rows | Linux |
//! | 0x8100 | the colour pairs: `PAIRS` u32s, fg << 16 \| bg, RGB565 | Linux |
//! | 0x8500 | nothing: core 1's part starts on the next page, past what /dev/glass maps | |
//! | 0x9000 | core 1's: its vector table, the DMA list, the blanking lines, the stream | core 1 |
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

pub const BASE: u32 = 0x2005_8000;
pub const SIZE: u32 = 0x1_0000;
/// What Linux maps: the header, the grid, the font and the pairs.
pub const SHARED: u32 = 0x8500;

pub const MAGIC: u32 = u32::from_le_bytes(*b"GLAS");
pub const VERSION: u32 = 3;

pub const MAGIC_OFF: usize = 0x000;
pub const VERSION_OFF: usize = 0x004;
pub const SIZE_OFF: usize = 0x008;
pub const FRAMES_OFF: usize = 0x00c;
pub const MODE_OFF: usize = 0x010;
pub const ACK_OFF: usize = 0x014;
pub const OWNER_OFF: usize = 0x020;
pub const GRID_SIZE_OFF: usize = 0x024;
pub const CELL_OFF: usize = 0x028;
pub const FLAGS_OFF: usize = 0x02c;
pub const CURSOR_OFF: usize = 0x030;
pub const CURSOR_SHAPE_OFF: usize = 0x034;
pub const REQUEST_OFF: usize = 0x038;
pub const MODES_OFF: usize = 0x050;
pub const MODES_MAX: usize = 8;
const _: () = assert!(crate::mode::MODES.len() <= MODES_MAX);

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

const _: () = assert!(GRID + 2 * GRID_CELLS == FONT && FONT + 2 * FONT_GLYPHS * FONT_ROWS == PAIRS_OFF);
const _: () = assert!(PAIRS_OFF + 4 * PAIRS == SHARED as usize);

// ---- core 1's part -----------------------------------------------------------------

/// Where core 1's part starts: the page after the shared part, so a
/// program's mapping of the shared part (/dev/glass, whole pages) can't
/// reach it.
pub const CORE1: usize = 0x9000;
/// Core 1's vector table while the display runs (512-byte aligned: 68
/// entries round up to 128).
pub const VTOR: usize = CORE1;
pub const VTOR_WORDS: usize = 16 + 52;
/// The DMA control list (`list`): 16 bytes a block.
pub const LIST: usize = 0x9200;
pub const LIST_MAX_BLOCKS: usize = 128;
/// The blanking lines: `BLANK_OFF_LINES` copies of the line outside the
/// vertical sync, then `BLANK_ON_LINES` of the line inside it.
pub const BLANK: usize = 0x9a00;
pub const BLANK_OFF_LINES: usize = 40;
pub const BLANK_ON_LINES: usize = 10;
/// The list's start address, which the last block copies back into the
/// control channel's read address.
pub const WRAP: usize = 0xa000;
/// The ring of stream words (`pio`) that a DMA channel feeds the PIO:
/// aligned to its size, for the DMA's read ring.
pub const STREAM: usize = 0xc000;
pub const STREAM_BITS: u32 = 14;
pub const STREAM_BYTES: usize = 1 << STREAM_BITS;

const _: () = assert!(CORE1.is_multiple_of(4096) && CORE1 >= SHARED as usize);
const _: () = assert!(VTOR.is_multiple_of(512) && VTOR >= CORE1 && VTOR + 4 * VTOR_WORDS <= LIST);
const _: () = assert!(LIST + 16 * LIST_MAX_BLOCKS <= BLANK);
const _: () = assert!(BLANK + 4 * crate::hstx::BLANK_WORDS * (BLANK_OFF_LINES + BLANK_ON_LINES) <= WRAP);
const _: () = assert!(WRAP + 4 <= STREAM && STREAM.is_multiple_of(STREAM_BYTES) && STREAM + STREAM_BYTES == SIZE as usize);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode::MODES;

    #[test]
    fn every_mode_fits() {
        for m in &MODES {
            assert!(usize::from(m.v.front.max(m.v.back)) <= BLANK_OFF_LINES, "{}", m.name);
            assert!(usize::from(m.v.sync) <= BLANK_ON_LINES, "{}", m.name);
            assert!(crate::list::blocks(m) <= LIST_MAX_BLOCKS, "{}", m.name);
            // a line of the narrowest cells fits the stream's ring
            assert!(4 * crate::pio::max_line_words(m.width() / 4) <= STREAM_BYTES, "{}", m.name);
        }
    }
}
