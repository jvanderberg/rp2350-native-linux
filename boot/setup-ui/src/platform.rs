// SPDX-License-Identifier: MIT
//! Platform abstraction shared between pre-boot config (`boot/`), RP2350 Linux,
//! and host prototyping terminals.

use crate::config::{self, Config};

/// Why the setup screen was opened.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// Opened manually from Linux (`config`).
    Linux,
    /// No config in flash yet.
    Empty,
    /// Legacy `tools/wifi.sh` sector only.
    Legacy,
    /// Invalid or corrupt config sector.
    Invalid,
    /// Opened automatically after repeated failed boots.
    FailedBoots(u32),
    /// Requested via `reboot config`.
    Requested,
    /// User pressed a key during the boot countdown.
    Key,
    /// No PSRAM answered during boot.
    NoPsram,
}

/// Status of the `/home` JFFS2 flash region.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HomeStatus {
    Jffs2,
    Empty,
    Other,
    Unknown,
}

/// Environment capabilities passed to the UI.
#[derive(Clone, Copy, Debug)]
pub struct EnvInfo {
    pub chip_name: &'static str,
    pub gpio_count: u8,
    /// Currently running CPU speed in kHz (0 if unknown, e.g. mock host).
    pub cur_cpu_khz: u32,
    /// `true` in pre-boot setup (enables Tools tab & raw hardware probes).
    /// `false` in Linux (hides pre-boot-only hardware tests).
    pub preboot: bool,
    pub home_status: HomeStatus,
    /// Short label shown in top-right badge, e.g. "PRE-BOOT" or "LINUX".
    pub mode_tag: &'static str,
}

/// Platform actions invoked from the Tools or Exit pages.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    FindPsram,
    TestSd,
    TestRadio,
    TestI2s,
    InitHome,
    Reboot,
    RebootSetup,
}

/// Result of a platform action.
pub enum ActionResult {
    /// Succeeded with a static status message.
    Message(&'static str),
    /// Succeeded with a dynamic message written into `msg[..msg_len]`.
    Ok,
    /// Failed with a static error message (rendered in red).
    Err(&'static str),
    /// Failed with a dynamic error message written into `msg[..msg_len]` (rendered in red).
    ErrMsg,
    /// Updated PSRAM CS pin discovered by `FindPsram` (uses `msg[..msg_len]` if non-empty).
    FoundPsram { cs: u8, mb: u8 },
    /// Updated `/home` status after successful `InitHome`.
    HomeFormatted(HomeStatus),
    /// Failed `InitHome` with refreshed `/home` status and static error message.
    HomeFailed(HomeStatus, &'static str),
    /// Platform performed a reboot or requested UI exit.
    Exit,
}

/// Platform interface: terminal I/O, config persistence, randomness, and actions.
pub trait Platform {
    /// Write UTF-8 / ANSI bytes to the terminal.
    fn write(&mut self, bytes: &[u8]);

    /// Flush any buffered terminal output (called once after drawing each frame).
    fn flush(&mut self) {}

    /// Read one byte from the terminal (blocking until a byte arrives; `None` = EOF).
    fn read_byte(&mut self) -> Option<u8>;

    /// Wait up to `timeout_ms` for the next byte (used to distinguish bare `Esc`
    /// from CSI/SS3 escape sequences like arrow keys and `F10`).
    fn wait_byte(&mut self, timeout_ms: u32) -> Option<u8>;

    /// Current terminal dimensions `(cols, rows)`.
    fn term_size(&mut self) -> (u16, u16);

    /// Fill `dst` with high-entropy random bytes (hardware TRNG on RP2350 pre-boot,
    /// `/dev/urandom` on Linux/host) for root password salts.
    fn fill_random(&mut self, dst: &mut [u8]);

    /// Persist a validated 1024-byte config image.
    /// Returns a short confirmation message on success, or an error string.
    fn save_config(&mut self, img: &[u8; config::LEN]) -> Result<&'static str, &'static str>;

    /// Run a platform-specific action (hardware test in pre-boot, or reboot).
    fn run_action(
        &mut self,
        act: Action,
        cfg: &Config,
        msg: &mut [u8],
        msg_len: &mut usize,
    ) -> ActionResult;
}
