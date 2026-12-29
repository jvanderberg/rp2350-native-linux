//! The board config: setup-ui's `config` (its format, its checks and what
//! each board sets, shared with Linux's `config`), read here from its
//! flash sector at `ADDR`.

pub use setup_ui::config::*;

use crate::pins;

/// The config in flash, or why there is none.
pub fn load() -> Result<Config, Missing> {
    with_sector(|s| Config::decode(s, pins::count()))
}

/// The defaults, with the network tools/wifi.sh stored, if it did.
pub fn defaults_from_flash() -> Config {
    let network = with_sector(Config::defaults_from_legacy);
    if cfg!(feature = "metro-rm2") {
        Config {
            ssid: network.ssid,
            ssid_len: network.ssid_len,
            pass: network.pass,
            pass_len: network.pass_len,
            ..Config::for_board(crate::boards::METRO_RM2)
        }
    } else {
        network
    }
}

/// `f` on the config's `LEN` bytes of the sector.
fn with_sector<R>(f: impl FnOnce(&[u8]) -> R) -> R {
    // SAFETY: flash is mapped (XIP) at `ADDR` and not written while `f` runs.
    f(unsafe { core::slice::from_raw_parts(ADDR as usize as *const u8, LEN) })
}
