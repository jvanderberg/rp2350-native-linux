// SPDX-License-Identifier: MIT
//! Known RP2350 board wiring presets (pure data, mirrors boot/src/boards.rs).

use glass::hstx::ADAFRUIT_HSTX;

pub struct Board {
    /// Name shown in setup.
    pub name: &'static str,
    /// Device tree `model`; None leaves the default.
    pub model: Option<&'static str>,
    /// PSRAM chip select (`config::CS_AUTO`: find at boot).
    pub psram_cs: u8,
    /// Board's own SD card slot: MISO, CS, SCK, MOSI. None: user-wired.
    pub sd: Option<[u8; 4]>,
    /// WL_ON, DIO, CS, CLK.
    pub wifi: [u8; 4],
    /// Board's own HSTX connector: + pins of CK, D0, D1, D2. None: user-wired.
    pub hdmi: Option<[u8; 4]>,
    /// Power switch pins driven high at boot.
    pub power: &'static [(u8, &'static str)],
    /// Linux I2C1: SDA, SCL.
    pub i2c1: [u8; 2],
    /// Linux SPI0: RX, CS, SCK, TX.
    pub spi0: [u8; 4],
    /// Additional gpio-line-names.
    pub names: &'static [(u8, &'static str)],
}

pub const GENERIC: u8 = 0;

pub const BOARDS: [Board; 3] = [
    Board {
        name: "Pico 2 W wiring (generic)",
        model: None,
        psram_cs: crate::config::CS_AUTO,
        sd: None,
        wifi: [23, 24, 25, 29],
        hdmi: None,
        power: &[],
        i2c1: [6, 7],
        spi0: [16, 17, 18, 19],
        names: &[],
    },
    Board {
        name: "SparkFun IoT RedBoard RP2350",
        model: Some("SparkFun IoT RedBoard RP2350 (RP2350B, Cortex-M33), native nommu Linux"),
        psram_cs: 47,
        sd: Some([8, 9, 10, 11]),
        wifi: [24, 38, 36, 37],
        hdmi: Some(ADAFRUIT_HSTX),
        power: &[(7, "PERI_POWER")],
        i2c1: [30, 31],
        spi0: [20, 21, 22, 23],
        names: &[
            (2, "SD_DET"),
            (3, "RGB_LED"),
            (6, "BATT_ALERT"),
            (25, "STAT_LED"),
            (26, "5V_SRC"),
            (27, "BATT_PWR"),
            (39, "USER_BTN"),
            (46, "VIN_MEAS"),
        ],
    },
    Board {
        name: "Pimoroni Pico LiPo 2 XL W",
        model: Some("Pimoroni Pico LiPo 2 XL W (RP2350B, Cortex-M33), native nommu Linux"),
        psram_cs: 47,
        sd: None,
        wifi: [23, 24, 25, 29],
        hdmi: None,
        power: &[],
        i2c1: [2, 3],
        spi0: [32, 33, 34, 35],
        names: &[(30, "USER_SW"), (36, "SPCE_BL"), (43, "VBAT_SENSE")],
    },
];

pub fn get(b: u8) -> &'static Board {
    BOARDS.get(usize::from(b)).unwrap_or(&BOARDS[0])
}
