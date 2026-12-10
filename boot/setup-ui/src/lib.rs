// SPDX-License-Identifier: MIT
//! Shared `no_std` BIOS configuration model, validation, and paged setup TUI.
//!
//! Designed to compile cleanly for:
//! - the bare-metal RP2350 boot stub (`thumbv8m.main-none-eabihf`),
//! - RP2350 Linux userspace (`thumbv7em-atrans-linux-musleabi`), and
//! - host terminals (macOS / Linux) for fast UI prototyping and tests.

#![no_std]
#[cfg(test)]
extern crate std;

pub mod boards;
pub mod config;
pub mod cpu;
pub mod pins;
pub mod platform;
pub mod ui;

pub use config::{Config, Missing};
pub use platform::{Action, ActionResult, EnvInfo, HomeStatus, Platform, Why};
pub use ui::{ExitReason, run};
