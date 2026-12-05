//! The boards setup knows by name (its "Board" line). Each sets the board
//! config's pins in one go (`Config::for_board`): its own wiring, which
//! setup then won't change, and defaults for what isn't on the board (an
//! SD card or HDMI adapter wired by the user). It also says what the board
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
    /// The board's own SD card slot: MISO, CS, SCK, MOSI. None: the card
    /// is wired by the user, on any pins (`Config::DEFAULT`'s at first).
    pub sd: Option<[u8; 4]>,
    /// WL_ON, DIO, CS, CLK
    pub wifi: [u8; 4],
    /// The board's own HSTX connector: the + pins of the HDMI CK, D0, D1
    /// and D2 pairs. None: an adapter wired by the user (the DVI Sock's
    /// pins at first).
    pub hdmi: Option<[u8; 4]>,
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

pub const BOARDS: [Board; 3] = [
    // the Pico 2 W's radio, the SD card on SPI1 at GP8-11, an HDMI DVI Sock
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
    // Pimoroni Pico LiPo 2 XL W (PIM776), from its schematic
    // (shop.pimoroni.com, Pimoroni_Pico_LiPo_2_XL_W_Schematic.pdf): the RM2
    // radio wired as on the Pico 2 W, PSRAM CS on GP47. No SD slot and no
    // HSTX connector: those are the user's. Qw/ST is GP4/5 (Linux's I2C0),
    // the SP/CE connector SPI0 on GP32-35 (MISO, CS, SCK, MOSI) and GP36
    // (PWRKEY/BL). I2C1 goes to GP2/3. GP43 reads the battery through a
    // 1.5M/750k divider (VBAT / 3, ADC3). GP40-42 (ADC0-2) are joined to
    // GP26-28 through 1k resistors, so the header's 26-28 are both.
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
