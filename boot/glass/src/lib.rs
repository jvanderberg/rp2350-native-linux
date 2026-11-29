//! The HDMI glass terminal, without the hardware. Core 1 (../src/video.rs)
//! sends a text screen to an HDMI (DVI) display through the RP2350's HSTX:
//!
//! - **Text, not a framebuffer.** Linux's console driver
//!   (linux/drivers/rp2350/rp2350-glass.c) keeps a grid of character cells
//!   and a font in a shared SRAM area (`area`). Core 1 draws the cells into
//!   a ring of scanline buffers eight lines ahead of the display
//!   (`render`), and DMA sends the ring to the HSTX, which encodes TMDS.
//! - **Modes.** Each mode (`mode`) fixes the CPU speed: the pixel clock is
//!   clk_sys divided by a whole number and by 5, so the setup screen sets
//!   the speed from the mode.
//! - **Command lists.** The HSTX's command expander takes the sync and
//!   blanking as run-length commands and the active pixels as TMDS data
//!   (`hstx`), one RGB332 byte per pixel.

#![no_std]

#[cfg(test)]
extern crate std;

pub mod area;
pub mod hstx;
pub mod list;
pub mod mode;
pub mod render;
