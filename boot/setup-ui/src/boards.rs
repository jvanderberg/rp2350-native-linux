// SPDX-License-Identifier: MIT
//! The boards setup knows by name (its "Board" line), for the boot stub and
//! Linux's `config` alike. Each sets the board config's pins in one go
//! (`Config::for_board`): its own wiring, which setup then won't change,
//! and defaults for what isn't on the board (an SD card or HDMI adapter
//! wired by the user). It also says what the board needs beyond them:
//! pins core 1 holds high, where Linux's I2C0, I2C1 and SPI0 go, the device
//! tree's `model`, and names for Linux of the board's other pins. One
//! kernel and one device tree serve every board: the stub rewrites the tree
//! for the one in the config (boot/src/fdt.rs).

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
    /// The board's CYW43439 Wi-Fi radio: WL_ON, DIO, CS, CLK. None: no
    /// radio the stub drives, so setup has no Wi-Fi and Linux's `eth0` is
    /// USB Ethernet.
    pub wifi: Option<[u8; 4]>,
    /// The board's own HSTX connector: the + pins of the HDMI CK, D0, D1
    /// and D2 pairs. None: an adapter wired by the user (the DVI Sock's
    /// pins at first).
    pub hdmi: Option<[u8; 4]>,
    /// The display mode a new config for the board starts with
    /// (`glass::mode::MODES` index + 1; 0: off).
    pub display: u8,
    /// The board's own audio, which setup turns on and off but doesn't
    /// move. None: an amplifier wired by the user, on the I2S pins typed in
    /// setup.
    pub audio: Option<Audio>,
    /// Pins core 1 drives high from the start of the boot and keeps from
    /// Linux: power switches, and resets held off (boot/src/boards.rs).
    pub power: &'static [(u8, &'static str)],
    /// Linux's I2C0: SDA, SCL.
    pub i2c0: [u8; 2],
    /// Linux's I2C1: SDA, SCL.
    pub i2c1: [u8; 2],
    /// Linux's SPI0: RX, CS (a GPIO), SCK, TX.
    pub spi0: [u8; 4],
    /// Names for Linux (gpio-line-names) of other pins, which Linux keeps.
    pub names: &'static [(u8, &'static str)],
}

/// A board's own I2S audio.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Audio {
    /// LRC, BCLK, DIN.
    pub i2s: [u8; 3],
    /// The DAC, if it has to be set up before it plays (a MAX98357A
    /// doesn't).
    pub codec: Option<Codec>,
}

/// A TI TLV320DAC3100, which the boot stub sets up over I2C before Linux
/// starts (boot/tlv320): an I2S slave, its clocks from MCLK.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Codec {
    /// Its I2C bus: SDA, SCL (one I2C block's, `pins::i2c_pair`), which
    /// Linux has afterwards as I2C0 or I2C1.
    pub i2c: [u8; 2],
    /// Its MCLK: a clock output pin (`pins::gpout`), which the stub drives
    /// with the 12 MHz crystal.
    pub mclk: u8,
}

pub const GENERIC: u8 = 0;

pub const METRO_RM2: u8 = 3;
pub const FRUIT_JAM: u8 = 4;

pub const BOARDS: [Board; 5] = [
    // the Pico 2 W's radio, the SD card on SPI1 at GP8-11, an HDMI DVI Sock
    Board {
        name: "Pico 2 W wiring (generic)",
        model: None,
        psram_cs: crate::config::CS_AUTO,
        sd: None,
        wifi: Some([23, 24, 25, 29]),
        hdmi: None,
        display: 0,
        audio: None,
        power: &[],
        i2c0: [4, 5],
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
        wifi: Some([24, 38, 36, 37]),
        hdmi: Some(ADAFRUIT_HSTX),
        display: 0,
        audio: None,
        power: &[(7, "PERI_POWER")],
        i2c0: [4, 5],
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
        wifi: Some([23, 24, 25, 29]),
        hdmi: None,
        display: 0,
        audio: None,
        power: &[],
        i2c0: [4, 5],
        i2c1: [2, 3],
        spi0: [32, 33, 34, 35],
        names: &[(30, "USER_SW"), (36, "SPCE_BL"), (43, "VBAT_SENSE")],
    },
    // Adafruit Metro RP2350 (#6003) with the Rev D through-hole RM2 shield.
    // GP4/5 belong to the radio. Route I2C0 to the Metro's SDA/SCL header.
    Board {
        name: "Adafruit Metro RP2350 + RM2 Rev D",
        model: Some("Adafruit Metro RP2350 + RM2 Rev D (RP2350B, Cortex-M33), native nommu Linux"),
        psram_cs: 47,
        sd: Some([36, 39, 34, 35]),
        wifi: Some([4, 6, 5, 7]),
        hdmi: Some(ADAFRUIT_HSTX),
        display: 0,
        audio: None,
        power: &[],
        i2c0: [20, 21],
        i2c1: [2, 3],
        spi0: [36, 39, 34, 35],
        names: &[
            (23, "LED"),
            (24, "BUTTON"),
            (25, "NEOPIXEL"),
            (40, "SD_DET"),
        ],
    },
    // Adafruit Fruit Jam (PID 6200), from CircuitPython's board definition
    // (github.com/adafruit/circuitpython, ports/raspberrypi/boards/
    // adafruit_fruit_jam: pins.c, mpconfigboard.h, board.c). Its DVI
    // connector is on the HSTX pins, each pair's + on the odd pin, so the
    // display is on from the start. The SD slot is on SPI0's pins (GP37/38,
    // its 4-bit bus's DAT1/2, are left alone). The TLV320DAC3100 (the
    // headphone jack and the speaker) is on I2C0, GP20/21, with the STEMMA
    // QT port; its MCLK is GP25, and GP22 resets it and the ESP32-C6
    // together. The ESP32-C6 (Wi-Fi, on SPI1 at GP28-31 with CS GP46) has no
    // driver, so `eth0` is USB Ethernet; nor do the USB-A ports (PIO-USB on
    // GP1/2, their 5 V switched by GP11). I2C1 goes to the header's D6/D7,
    // A0-A5 (GP40-45) to the ADC.
    Board {
        name: "Adafruit Fruit Jam",
        model: Some("Adafruit Fruit Jam (RP2350B, Cortex-M33), native nommu Linux"),
        psram_cs: 47,
        sd: Some([36, 39, 34, 35]),
        wifi: None,
        hdmi: Some([13, 15, 17, 19]),
        display: 1,
        audio: Some(Audio {
            i2s: [27, 26, 24],
            codec: Some(Codec {
                i2c: [20, 21],
                mclk: 25,
            }),
        }),
        power: &[(22, "PERIPH_RESET")],
        i2c0: [20, 21],
        i2c1: [6, 7],
        // the SD card's: Linux has no SPI0 while the card has it
        spi0: [36, 39, 34, 35],
        names: &[
            (0, "BUTTON1"),
            (1, "USB_HOST_DP"),
            (2, "USB_HOST_DM"),
            (3, "ESP_BUSY"),
            (4, "BUTTON2"),
            (5, "BUTTON3"),
            (8, "ESP_TX"),
            (9, "ESP_RX"),
            (11, "USB_HOST_5V"),
            (23, "ESP_IRQ"),
            (28, "ESP_MISO"),
            (29, "LED"),
            (30, "ESP_SCK"),
            (31, "ESP_MOSI"),
            (32, "NEOPIXEL"),
            (33, "SD_DETECT"),
            (37, "SD_DAT1"),
            (38, "SD_DAT2"),
            (46, "ESP_CS"),
        ],
    },
];

/// The board numbered `b` in the config, or the generic one.
pub fn get(b: u8) -> &'static Board {
    BOARDS.get(usize::from(b)).unwrap_or(&BOARDS[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pins;

    #[test]
    fn codecs_are_wired_as_they_must_be() {
        for b in &BOARDS {
            if let Some(Audio { codec: Some(c), .. }) = b.audio {
                assert!(pins::i2c_pair(c.i2c[0], c.i2c[1]).is_some(), "{}", b.name);
                assert!(pins::gpout(c.mclk).is_some(), "{}", b.name);
                // Linux has the codec's bus afterwards, as one of its I2C
                assert!(c.i2c == b.i2c0 || c.i2c == b.i2c1, "{}", b.name);
            }
        }
    }

    #[test]
    fn linux_i2c_pins_are_their_blocks() {
        for b in &BOARDS {
            assert_eq!(pins::i2c_pair(b.i2c0[0], b.i2c0[1]), Some(0), "{}", b.name);
            assert_eq!(pins::i2c_pair(b.i2c1[0], b.i2c1[1]), Some(1), "{}", b.name);
        }
    }
}
