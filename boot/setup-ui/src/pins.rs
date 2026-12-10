// SPDX-License-Identifier: MIT
//! Pure RP2350 GPIO metadata (no hardware register access).

/// The pins the QMI's second chip select (PSRAM CS1n) can be on.
pub const CS1_PINS: [u8; 4] = [0, 8, 19, 47];

/// What an SPI F1 function pin is (RX, CSn, SCK, TX repeat every 4 pins).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpiRole {
    Rx = 0,
    Cs = 1,
    Sck = 2,
    Tx = 3,
}

/// Which SPI block (0 or 1) a pin's F1 function belongs to: they alternate
/// every 8 pins (GP0-7 SPI0, GP8-15 SPI1, ...).
pub const fn spi_block(pin: u8) -> u8 {
    (pin / 8) % 2
}

pub const fn spi_role(pin: u8) -> SpiRole {
    match pin % 4 {
        0 => SpiRole::Rx,
        1 => SpiRole::Cs,
        2 => SpiRole::Sck,
        _ => SpiRole::Tx,
    }
}

/// Whether `pin` exists on a chip with `gpio_count` GPIOs (30 for RP2350A, 48 for RP2350B).
pub const fn exists(pin: u8, gpio_count: u8) -> bool {
    pin < gpio_count
}

/// Next GPIO pin wrapping around `gpio_count`.
pub fn next_pin(from: u8, dir: i8, gpio_count: u8) -> u8 {
    let count = i16::from(gpio_count.max(1));
    (i16::from(from) + i16::from(dir)).rem_euclid(count) as u8
}
