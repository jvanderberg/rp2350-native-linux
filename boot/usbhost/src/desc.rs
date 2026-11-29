//! The requests the host sends, and what it reads out of a configuration
//! descriptor (USB 2.0 chapters 9 and 11, HID 1.11).

use crate::Setup;

pub const DT_DEVICE: u8 = 1;
pub const DT_CONFIG: u8 = 2;
pub const DT_INTERFACE: u8 = 4;
pub const DT_ENDPOINT: u8 = 5;
pub const DT_HUB: u8 = 0x29;

pub const CLASS_HID: u8 = 3;
pub const CLASS_HUB: u8 = 9;
pub const HID_SUBCLASS_BOOT: u8 = 1;
pub const HID_PROTOCOL_KEYBOARD: u8 = 1;

// hub features (USB 2.0 11.24.2)
pub const PORT_ENABLE: u16 = 1;
pub const PORT_RESET: u16 = 4;
pub const PORT_POWER: u16 = 8;
pub const C_PORT_CONNECTION: u16 = 16;
pub const C_HUB_LOCAL_POWER: u16 = 0;
pub const C_HUB_OVER_CURRENT: u16 = 1;
// wPortStatus / wPortChange bits
pub const PS_CONNECTION: u16 = 1 << 0;
pub const PS_ENABLE: u16 = 1 << 1;
pub const PS_LOW_SPEED: u16 = 1 << 9;
pub const PC_CONNECTION: u16 = 1 << 0;
pub const PC_RESET: u16 = 1 << 4;
/// wPortChange bit n is cleared with feature C_PORT_CONNECTION + n.
pub const PC_BITS: u16 = 0x1f;

pub fn get_descriptor(kind: u8, index: u8, length: u16) -> Setup {
    Setup { request_type: 0x80, request: 6, value: u16::from(kind) << 8 | u16::from(index), index: 0, length }
}
pub fn set_address(addr: u8) -> Setup {
    Setup { request_type: 0x00, request: 5, value: u16::from(addr), index: 0, length: 0 }
}
pub fn set_configuration(value: u8) -> Setup {
    Setup { request_type: 0x00, request: 9, value: u16::from(value), index: 0, length: 0 }
}
pub fn hub_descriptor(length: u16) -> Setup {
    Setup { request_type: 0xa0, request: 6, value: u16::from(DT_HUB) << 8, index: 0, length }
}
pub fn port_status(port: u8) -> Setup {
    Setup { request_type: 0xa3, request: 0, value: 0, index: u16::from(port), length: 4 }
}
pub fn set_port_feature(port: u8, feature: u16) -> Setup {
    Setup { request_type: 0x23, request: 3, value: feature, index: u16::from(port), length: 0 }
}
pub fn clear_port_feature(port: u8, feature: u16) -> Setup {
    Setup { request_type: 0x23, request: 1, value: feature, index: u16::from(port), length: 0 }
}
pub fn clear_hub_feature(feature: u16) -> Setup {
    Setup { request_type: 0x20, request: 1, value: feature, index: 0, length: 0 }
}
/// HID SET_PROTOCOL: 0 is the boot protocol.
pub fn set_protocol(iface: u8, protocol: u16) -> Setup {
    Setup { request_type: 0x21, request: 0x0b, value: protocol, index: u16::from(iface), length: 0 }
}
/// HID SET_IDLE: 0 reports only on change.
pub fn set_idle(iface: u8) -> Setup {
    Setup { request_type: 0x21, request: 0x0a, value: 0, index: u16::from(iface), length: 0 }
}
/// HID SET_REPORT, output report 0: the keyboard's LEDs.
pub fn set_leds(iface: u8) -> Setup {
    Setup { request_type: 0x21, request: 0x09, value: 0x0200, index: u16::from(iface), length: 1 }
}

/// An interrupt IN endpoint.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct IntIn {
    pub ep: u8,
    pub mps: u16,
    pub interval: u8,
}

/// What a configuration offers this host.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Function {
    Hub(IntIn),
    /// A boot keyboard on interface `iface`.
    Keyboard { iface: u8, ep: IntIn },
    None,
}

/// The configuration's value and what in it the host uses: a hub's
/// interface, else the first boot keyboard interface.
pub fn parse_config(c: &[u8]) -> Option<(u8, Function)> {
    if c.len() < 9 || c[1] != DT_CONFIG {
        return None;
    }
    let value = c[5];
    let mut found = Function::None;
    // the interface being read: (number, is hub, is boot keyboard)
    let mut cur: Option<(u8, bool, bool)> = None;
    let mut i = 0;
    while i + 2 <= c.len() {
        let len = usize::from(c[i]);
        if len < 2 || i + len > c.len() {
            break;
        }
        let d = &c[i..i + len];
        match d[1] {
            DT_INTERFACE if len >= 9 => {
                let (class, sub, proto) = (d[5], d[6], d[7]);
                cur = Some((d[2], class == CLASS_HUB, class == CLASS_HID && sub == HID_SUBCLASS_BOOT && proto == HID_PROTOCOL_KEYBOARD));
            }
            DT_ENDPOINT if len >= 7 => {
                let (addr, attr) = (d[2], d[3]);
                let ep = IntIn { ep: addr & 0x0f, mps: u16::from_le_bytes([d[4], d[5]]) & 0x7ff, interval: d[6] };
                let int_in = addr & 0x80 != 0 && attr & 3 == 3;
                match cur {
                    Some((_, true, _)) if int_in => return Some((value, Function::Hub(ep))),
                    Some((iface, _, true)) if int_in && found == Function::None => {
                        found = Function::Keyboard { iface, ep };
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        i += len;
    }
    Some((value, found))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A keyboard with a boot interface and a second (consumer keys) one.
    pub const KEYBOARD_CONFIG: [u8; 59] = [
        9, 2, 59, 0, 2, 1, 0, 0xa0, 50, //
        9, 4, 0, 0, 1, 3, 1, 1, 0, //
        9, 0x21, 0x11, 1, 0, 1, 0x22, 65, 0, //
        7, 5, 0x81, 3, 8, 0, 10, //
        9, 4, 1, 0, 1, 3, 0, 0, 0, //
        9, 0x21, 0x11, 1, 0, 1, 0x22, 50, 0, //
        7, 5, 0x82, 3, 4, 0, 10,
    ];

    pub const HUB_CONFIG: [u8; 25] = [
        9, 2, 25, 0, 1, 1, 0, 0xe0, 50, //
        9, 4, 0, 0, 1, 9, 0, 0, 0, //
        7, 5, 0x81, 3, 1, 0, 12,
    ];

    #[test]
    fn keyboard() {
        assert_eq!(
            parse_config(&KEYBOARD_CONFIG),
            Some((1, Function::Keyboard { iface: 0, ep: IntIn { ep: 1, mps: 8, interval: 10 } }))
        );
    }

    #[test]
    fn hub() {
        assert_eq!(parse_config(&HUB_CONFIG), Some((1, Function::Hub(IntIn { ep: 1, mps: 1, interval: 12 }))));
    }

    #[test]
    fn mouse_only_and_garbage() {
        let mut c = KEYBOARD_CONFIG;
        c[16] = 2; // protocol: mouse
        assert_eq!(parse_config(&c[..34]), Some((1, Function::None)));
        assert_eq!(parse_config(&[9, 4, 0]), None);
        // a descriptor that claims to run past the end
        let mut c = KEYBOARD_CONFIG;
        c[9] = 200;
        assert_eq!(parse_config(&c), Some((1, Function::None)));
    }

    #[test]
    fn setup_bytes() {
        let s = get_descriptor(DT_CONFIG, 0, 9);
        assert_eq!(s.bytes(), [0x80, 6, 0, 2, 0, 0, 9, 0]);
        assert_eq!(Setup::from_bytes(&s.bytes()), s);
    }
}
