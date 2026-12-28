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

/// Which I2C block (0 or 1) a pin's F3 function belongs to: SDA on even
/// pins, SCL on odd, the blocks alternating every 2 pins (GP0/1 I2C0,
/// GP2/3 I2C1, GP4/5 I2C0, ...).
pub const fn i2c_block(pin: u8) -> u8 {
    (pin / 2) % 2
}

/// The I2C block whose SDA and SCL `sda` and `scl` are, if they are one's.
pub const fn i2c_pair(sda: u8, scl: u8) -> Option<u8> {
    if sda.is_multiple_of(2) && !scl.is_multiple_of(2) && i2c_block(sda) == i2c_block(scl) {
        Some(i2c_block(sda))
    } else {
        None
    }
}

/// The clock generator (CLK_GPOUT0-3) a pin's clock output function (F9)
/// sends out, if it has one.
pub const fn gpout(pin: u8) -> Option<u8> {
    match pin {
        13 | 21 => Some(0),
        15 | 23 => Some(1),
        24 => Some(2),
        25 => Some(3),
        _ => None,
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
