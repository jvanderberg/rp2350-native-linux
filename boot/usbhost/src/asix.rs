//! ASIX AX88772, AX88772A and AX88772B (USB 2.0, 10/100 Ethernet): the
//! adapters that have only ASIX's own protocol, no CDC-ECM configuration.
//! Transcribed from Linux's asix driver (drivers/net/usb/asix.h,
//! asix_common.c, asix_devices.c: v6.12, and v4.19 for the PHY, from before
//! it went to phylib), which is the reference for every value here.
//!
//! - **Commands** are vendor requests to the device (`read`, `write`).
//! - **Frames** each have a 4-byte header, their length and its complement
//!   (`header`). Going out, a frame whose header and bytes would fill their
//!   last packet gets 4 bytes of padding instead of a zero-length packet
//!   (`TX_PAD`). Coming in, several frames are packed into one bulk
//!   transfer of up to 2 KiB, each padded to an even length.
//! - **The link** comes on the interrupt endpoint (byte 2, bit 0); its
//!   speed and duplex are read from the PHY over MDIO, for the medium mode
//!   (`medium`).

use crate::Setup;

/// The adapters Linux's driver runs as an AX88772 (`ax88772_info`, false)
/// or an AX88772B (`ax88772b_info`, true: its MAC address is read from the
/// EEPROM, `FLAG_EEPROM_MAC`).
const ADAPTERS: [(u16, u16, bool); 12] = [
    (0x0b95, 0x7720, false), // ASIX AX88772
    (0x13b1, 0x0018, false), // Linksys USB200M rev 2
    (0x1557, 0x7720, false), // 0Q0 cable ethernet
    (0x07d1, 0x3c05, false), // DLink DUB-E100 H/W Ver B1
    (0x2001, 0x3c05, false), // DLink DUB-E100 H/W Ver B1 Alternate
    (0x2001, 0x1a02, false), // DLink DUB-E100 H/W Ver C1
    (0x05ac, 0x1402, false), // Apple USB Ethernet Adapter
    (0x0b95, 0x772a, false), // ASIX AX88772A
    (0x0db0, 0xa877, false), // MSI ASIX AX88772A
    (0x17ef, 0x7203, true),  // Lenovo U2L100P 10/100
    (0x0b95, 0x772b, true),  // ASIX AX88772B
    (0x0b95, 0x7e2b, true),  // ASIX AX88772B
];

/// Whether `vendor:product` is one of them: Some(its MAC is in the EEPROM).
pub fn known(vendor: u16, product: u16) -> Option<bool> {
    ADAPTERS
        .iter()
        .find(|a| (a.0, a.1) == (vendor, product))
        .map(|a| a.2)
}

// asix.h
pub const CMD_SET_SW_MII: u8 = 0x06;
pub const CMD_READ_MII_REG: u8 = 0x07;
pub const CMD_WRITE_MII_REG: u8 = 0x08;
pub const CMD_STATMNGSTS_REG: u8 = 0x09;
pub const CMD_SET_HW_MII: u8 = 0x0a;
pub const CMD_READ_EEPROM: u8 = 0x0b;
pub const CMD_WRITE_RX_CTL: u8 = 0x10;
pub const CMD_WRITE_IPG0: u8 = 0x12;
pub const CMD_READ_NODE_ID: u8 = 0x13;
pub const CMD_WRITE_NODE_ID: u8 = 0x14;
pub const CMD_READ_PHY_ID: u8 = 0x19;
pub const CMD_WRITE_MEDIUM_MODE: u8 = 0x1b;
pub const CMD_WRITE_GPIOS: u8 = 0x1f;
pub const CMD_SW_RESET: u8 = 0x20;
pub const CMD_SW_PHY_SELECT: u8 = 0x22;
pub const QCTCTRL: u8 = 0x2a;

pub const CHIPCODE_MASK: u8 = 0x70;
pub const AX88772_CHIPCODE: u8 = 0x00;
pub const AX88772A_CHIPCODE: u8 = 0x10;
pub const AX88772B_CHIPCODE: u8 = 0x20;
pub const HOST_EN: u8 = 0x01;
pub const PHYSEL_SSEN: u16 = 0x10;
/// The embedded PHY's address.
pub const EMBD_PHY_ADDR: u8 = 0x10;

pub const SWRESET_CLEAR: u16 = 0x00;
pub const SWRESET_PRL: u16 = 0x08;
pub const SWRESET_IPRL: u16 = 0x20;
pub const SWRESET_IPPD: u16 = 0x40;

pub const GPIO_GPO2EN: u16 = 0x10;
pub const GPIO_GPO_2: u16 = 0x20;
pub const GPIO_RSE: u16 = 0x80;

pub const IPG0_DEFAULT: u16 = 0x15;
pub const IPG1_DEFAULT: u16 = 0x0c;
pub const IPG2_DEFAULT: u16 = 0x12;

pub const MEDIUM_RFC: u16 = 0x0010;
pub const MEDIUM_TFC: u16 = 0x0020;
pub const MEDIUM_AC: u16 = 0x0004;
pub const MEDIUM_FD: u16 = 0x0002;
pub const MEDIUM_PS: u16 = 0x0200;
pub const MEDIUM_RE: u16 = 0x0100;
pub const MEDIUM_DEFAULT: u16 = MEDIUM_FD | MEDIUM_PS | MEDIUM_AC | MEDIUM_RE;

pub const RX_CTL_SO: u16 = 0x0080;
pub const RX_CTL_AB: u16 = 0x0008;
pub const RX_CTL_AMALL: u16 = 0x0002;
pub const RX_CTL_PRO: u16 = 0x0001;
pub const DEFAULT_RX_CTL: u16 = RX_CTL_SO | RX_CTL_AB;

// the AX88772A's PHY registers Linux puts back to their defaults
pub const PHY_DEFAULTS: [(u16, u16); 3] = [(0x14, 0x442c), (0x15, 0x03c8), (0x16, 0x4044)];

// MII (include/uapi/linux/mii.h)
pub const MII_BMCR: u16 = 0x00;
pub const MII_ADVERTISE: u16 = 0x04;
pub const MII_LPA: u16 = 0x05;
pub const BMCR_ANRESTART: u16 = 0x0200;
pub const BMCR_ANENABLE: u16 = 0x1000;
pub const ADVERTISE_CSMA: u16 = 0x0001;
pub const ADVERTISE_10HALF: u16 = 0x0020;
pub const ADVERTISE_10FULL: u16 = 0x0040;
pub const ADVERTISE_100HALF: u16 = 0x0080;
pub const ADVERTISE_100FULL: u16 = 0x0100;
pub const ADVERTISE_PAUSE_CAP: u16 = 0x0400;
pub const ADVERTISE_ALL: u16 =
    ADVERTISE_10HALF | ADVERTISE_10FULL | ADVERTISE_100HALF | ADVERTISE_100FULL;

/// A command reading `length` bytes.
pub fn read(cmd: u8, value: u16, index: u16, length: u16) -> Setup {
    Setup {
        request_type: 0xc0,
        request: cmd,
        value,
        index,
        length,
    }
}

/// A command writing `length` bytes (0: none).
pub fn write(cmd: u8, value: u16, index: u16, length: u16) -> Setup {
    Setup {
        request_type: 0x40,
        request: cmd,
        value,
        index,
        length,
    }
}

/// A frame's header: its length, and that complemented (`asix_tx_fixup`).
pub fn header(len: usize) -> [u8; 4] {
    let len = len as u32 & 0xffff;
    (((len ^ 0xffff) << 16) + len).to_le_bytes()
}

/// The padding after a frame whose header and bytes fill their last packet
/// (`asix_tx_fixup`'s 0xffff0000).
pub const TX_PAD: [u8; 4] = 0xffff_0000u32.to_le_bytes();

/// What goes out for a frame of `len` bytes, with packets of `mps`: its
/// header, its bytes and the padding if they fill their last packet. Its
/// last packet is always short.
pub fn tx_total(len: usize, mps: usize) -> usize {
    let n = 4 + len;
    if n.is_multiple_of(mps) { n + 4 } else { n }
}

/// A received frame's header: its length (Linux takes up to 1518: an
/// Ethernet header and a VLAN tag on its MTU), or None if it is no header
/// (the length and its complement disagree).
pub fn rx_header(h: [u8; 4]) -> Option<usize> {
    let v = u32::from_le_bytes(h);
    let size = v & 0x7ff;
    (size == !v >> 16 & 0x7ff && size > 0 && size <= 1518).then_some(size as usize)
}

/// The medium mode for what autonegotiation settled on: what both ends
/// advertise (`ax88772_link_reset` in v4.19: the default, less 100 Mb/s
/// and full duplex if they aren't the outcome).
pub fn medium(advertise: u16, lpa: u16) -> u16 {
    let both = advertise & lpa;
    let mut m = MEDIUM_DEFAULT;
    let fast = both & (ADVERTISE_100FULL | ADVERTISE_100HALF) != 0;
    if !fast {
        m &= !MEDIUM_PS;
    }
    let full = if fast {
        both & ADVERTISE_100FULL != 0
    } else {
        both & ADVERTISE_10FULL != 0
    };
    if !full {
        m &= !MEDIUM_FD;
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers() {
        // a 60-byte frame: 0x003c and 0xffc3
        assert_eq!(header(60), [0x3c, 0, 0xc3, 0xff]);
        assert_eq!(rx_header(header(60)), Some(60));
        assert_eq!(rx_header(header(1514)), Some(1514));
        assert_eq!(rx_header([0x3c, 0, 0xc4, 0xff]), None);
        assert_eq!(rx_header([0; 4]), None);
        assert_eq!(rx_header(header(1600)), None);
    }

    #[test]
    fn padding() {
        assert_eq!(tx_total(60, 64), 64 + 4);
        assert_eq!(tx_total(61, 64), 65);
        assert_eq!(tx_total(1514, 64), 1518);
        assert_eq!(TX_PAD, [0, 0, 0xff, 0xff]);
    }

    #[test]
    fn media() {
        let adv = ADVERTISE_ALL | ADVERTISE_CSMA;
        assert_eq!(medium(adv, adv), MEDIUM_DEFAULT);
        assert_eq!(
            medium(adv, ADVERTISE_100HALF | ADVERTISE_10FULL),
            MEDIUM_DEFAULT & !MEDIUM_FD
        );
        assert_eq!(medium(adv, ADVERTISE_10FULL), MEDIUM_DEFAULT & !MEDIUM_PS);
        assert_eq!(
            medium(adv, ADVERTISE_10HALF),
            MEDIUM_DEFAULT & !MEDIUM_PS & !MEDIUM_FD
        );
    }

    #[test]
    fn table() {
        assert_eq!(known(0x0b95, 0x7720), Some(false));
        assert_eq!(known(0x0b95, 0x772b), Some(true));
        assert_eq!(known(0x0b95, 0x1790), None);
    }
}
