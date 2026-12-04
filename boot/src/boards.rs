//! The boards setup knows by name (its "Board" line). Each sets the board
//! config's pins in one go (`Config::for_board`), and says what the board
//! needs beyond them: power switches core 1 holds on, where Linux's I2C1
//! and SPI0 go, the device tree's `model`, and names for Linux of the
//! board's other pins. One kernel and one device tree serve every board:
//! the stub rewrites the tree for the one in the config (`fdt`).

use glass::hstx::ADAFRUIT_HSTX;

pub struct Board {
    /// What setup shows.
    pub name: &'static str,
    /// The device tree's `model`; None leaves the tree's own.
    pub model: Option<&'static str>,
    /// PSRAM chip select (`config::CS_AUTO`: find it at boot).
    pub psram_cs: u8,
    /// MISO, CS, SCK, MOSI
    pub sd: [u8; 4],
    /// WL_ON, DIO, CS, CLK
    pub wifi: [u8; 4],
    /// The + pins of the HDMI CK, D0, D1 and D2 pairs.
    pub hdmi: [u8; 4],
    /// Pins core 1 drives high from the start of the boot and keeps from
    /// Linux: power switches (`power_up`).
    pub power: &'static [(u8, &'static str)],
    /// Linux's I2C1: SDA, SCL.
    pub i2c1: [u8; 2],
    /// Linux's SPI0: RX, CS (a GPIO), SCK, TX.
    pub spi0: [u8; 4],
    /// Names for Linux (gpio-line-names) of other pins, which Linux keeps.
    pub names: &'static [(u8, &'static str)],
}

pub const GENERIC: u8 = 0;

pub const BOARDS: [Board; 2] = [
    // the Pico 2 W's radio, the SD card on SPI1 at GP8-11, an HDMI DVI Sock
    Board {
        name: "Pico 2 W wiring (generic)",
        model: None,
        psram_cs: crate::config::CS_AUTO,
        sd: [8, 9, 10, 11],
        wifi: [23, 24, 25, 29],
        // all 0: the DVI Sock's (`Config::hdmi_pins`)
        hdmi: [0; 4],
        power: &[],
        i2c1: [6, 7],
        spi0: [16, 17, 18, 19],
        names: &[],
    },
    // SparkFun IoT RedBoard - RP2350 (WRL-27708), from its schematic
    // (github.com/sparkfun/SparkFun_IoT_RedBoard-RP2350, Hardware/). GP7
    // enables the 3.3V_P regulator: the SD card, the Qwiic port and the I2C
    // pull-ups, the RGB LED. Its HSTX port is a 22-pin FPC with Adafruit's
    // pinout; I2C1 goes to GP30/31 (header D4/D5) and SPI0 to the header's
    // SPI pins (D10-D13).
    Board {
        name: "SparkFun IoT RedBoard RP2350",
        model: Some("SparkFun IoT RedBoard RP2350 (RP2350B, Cortex-M33), native nommu Linux"),
        psram_cs: 47,
        sd: [8, 9, 10, 11],
        wifi: [24, 38, 36, 37],
        hdmi: ADAFRUIT_HSTX,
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
];

/// The board numbered `b` in the config, or the generic one.
pub fn get(b: u8) -> &'static Board {
    BOARDS.get(usize::from(b)).unwrap_or(&BOARDS[0])
}

impl Board {
    /// Drive the board's power switches on (SIO outputs, high).
    pub fn power_up(&self) {
        for &(p, _) in self.power {
            if crate::pins::exists(p) {
                crate::pins::output(p, true);
            }
        }
    }
}
