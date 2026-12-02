//! The HDMI glass terminal, without the hardware. Core 1 (../src/video.rs)
//! sends a text screen to an HDMI (DVI) display through the RP2350's HSTX:
//!
//! - **Text, not a framebuffer.** Linux's console driver
//!   (linux/drivers/rp2350/rp2350-glass.c), or a terminal program that
//!   maps the area, keeps a grid of character cells, a font and 256
//!   colour pairs in a shared SRAM area (`area`, `render`). Core 1 turns
//!   each line into a few stream words eight lines ahead of the display,
//!   PIO0 makes the line's pixels from them (`pio`), and DMA sends them to
//!   the HSTX, which encodes TMDS.
//! - **Or a framebuffer.** A program that has the screen (an X server)
//!   can show 640x480 or 320x200 pixels of 2 or 4 bits instead, in the
//!   same SRAM (`fb`): core 1 makes each line's RGB565 from a table.
//! - **Modes.** Each mode (`mode`) fixes the CPU speed: the pixel clock is
//!   clk_sys divided by a whole number and by 5, so the setup screen sets
//!   the speed from the mode.
//! - **Command lists.** The HSTX's command expander takes the sync and
//!   blanking as run-length commands and the active pixels as TMDS data
//!   (`hstx`), RGB565.

#![no_std]

#[cfg(test)]
extern crate std;

pub mod area;
pub mod fb;
pub mod hstx;
pub mod list;
pub mod mode;
pub mod pio;
pub mod render;
