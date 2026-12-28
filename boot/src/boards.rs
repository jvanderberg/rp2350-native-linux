//! The boards setup knows by name: setup-ui's `boards`, which Linux's
//! `config` shares, and what the stub does for them here: holding their
//! power switches on.

pub use setup_ui::boards::*;

/// Drive board `b`'s power switches on (SIO outputs, high).
pub fn power_up(b: &Board) {
    for &(p, _) in b.power {
        if crate::pins::exists(p) {
            crate::pins::output(p, true);
        }
    }
}
