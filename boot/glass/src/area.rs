//! The display area: 64 KiB of SRAM at `BASE`, the top of what the
//! `sram-text` MTD has when the display is off (the boot stub then gives
//! that MTD 64 KiB less, boot/src/fdt.rs). Its first `SHARED` bytes are
//! shared with Linux's console driver (linux/drivers/rp2350/rp2350-glass.h
//! has the same layout: keep the two in step); the rest is core 1's.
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
//! | 0x040 | the palette: 16 RGB332 bytes, by attribute colour | Linux |
//! | 0x050 | how many modes there are (at most `MODES_MAX`) | core 1 |
//! | 0x054 | each mode: width \| height << 16, then its refresh in mHz | core 1 |
//! | 0x100 | the grid: `GRID_CELLS` u16 cells, row by row | Linux |
//! | 0x4100 | the font: `FONT_GLYPHS` glyphs of `FONT_ROWS` u16 rows | Linux |
//! | 0x8100 | core 1's: its vector table, the DMA list, the blanking lines, the ring | core 1 |
//!
//! A mode change: Linux writes a request with the next number (one more
//! than the acknowledged one); core 1, between two blocks, stops the
//! HSTX and its DMA, starts the new mode (or leaves it off), sets the size
//! and the mode, then acknowledges. The grid and the font stay as they
//! are: Linux refits the grid to the new size.
//!
//! A cell is a VGA text cell: the glyph in bits 7:0, the foreground colour
//! in 11:8, the background in 14:12, blink in 15. A glyph row is a u16, its
//! leftmost pixel in bit 15; glyph g's row r is at `FONT + 2 * (g * FONT_ROWS + r)`.

pub const BASE: u32 = 0x2005_8000;
pub const SIZE: u32 = 0x1_0000;
/// What Linux maps: the header, the grid and the font.
pub const SHARED: u32 = 0x8100;

pub const MAGIC: u32 = u32::from_le_bytes(*b"GLAS");
pub const VERSION: u32 = 2;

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
pub const PALETTE_OFF: usize = 0x040;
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
const _: () = assert!(GRID + 2 * GRID_CELLS == FONT && FONT + 2 * FONT_GLYPHS * FONT_ROWS == SHARED as usize);

// ---- core 1's part -----------------------------------------------------------------

/// Core 1's vector table while the display runs (512-byte aligned: 68
/// entries round up to 128).
pub const VTOR: usize = 0x8200;
pub const VTOR_WORDS: usize = 16 + 52;
/// The DMA control list (`list`): 16 bytes a block.
pub const LIST: usize = 0x8400;
pub const LIST_MAX_BLOCKS: usize = 128;
/// The blanking lines: `BLANK_OFF_LINES` copies of the line outside the
/// vertical sync, then `BLANK_ON_LINES` of the line inside it.
pub const BLANK: usize = 0x8c00;
pub const BLANK_OFF_LINES: usize = 40;
pub const BLANK_ON_LINES: usize = 10;
/// The list's start address, which the last block copies back into the
/// control channel's read address.
pub const WRAP: usize = 0x9200;
/// The ring of scanlines: two halves of `render::LINES_PER_BLOCK` slots,
/// each slot the line's header (`hstx::HEADER_WORDS`) and its pixels.
pub const RING: usize = 0x9400;
pub const RING_MAX: usize = SIZE as usize - RING;

const _: () = assert!(VTOR.is_multiple_of(512) && VTOR >= SHARED as usize && VTOR + 4 * VTOR_WORDS <= LIST);
const _: () = assert!(LIST + 16 * LIST_MAX_BLOCKS <= BLANK);
const _: () = assert!(BLANK + 4 * crate::hstx::BLANK_WORDS * (BLANK_OFF_LINES + BLANK_ON_LINES) <= WRAP);

/// A slot's size in bytes for a mode `width` pixels wide.
#[inline(always)]
pub const fn slot_bytes(width: usize) -> usize {
    4 * crate::hstx::HEADER_WORDS + width
}

/// The ring's size in bytes.
#[inline(always)]
pub const fn ring_bytes(width: usize) -> usize {
    2 * crate::render::LINES_PER_BLOCK * slot_bytes(width)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode::MODES;

    #[test]
    fn every_mode_fits() {
        for m in &MODES {
            assert!(ring_bytes(m.width()) <= RING_MAX, "{}", m.name);
            assert!(usize::from(m.v.front.max(m.v.back)) <= BLANK_OFF_LINES, "{}", m.name);
            assert!(usize::from(m.v.sync) <= BLANK_ON_LINES, "{}", m.name);
            assert!(crate::list::blocks(m) <= LIST_MAX_BLOCKS, "{}", m.name);
        }
    }
}
