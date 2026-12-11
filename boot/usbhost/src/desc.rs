//! The requests the host sends, and what it reads out of a configuration
//! descriptor (USB 2.0 chapters 9 and 11, HID 1.11).

use crate::Setup;

pub const DT_DEVICE: u8 = 1;
pub const DT_CONFIG: u8 = 2;
pub const DT_INTERFACE: u8 = 4;
pub const DT_ENDPOINT: u8 = 5;
pub const DT_HUB: u8 = 0x29;
pub const DT_HID: u8 = 0x21;
pub const DT_REPORT: u8 = 0x22;

pub const CLASS_HID: u8 = 3;
pub const CLASS_HUB: u8 = 9;
pub const HID_SUBCLASS_BOOT: u8 = 1;
pub const HID_PROTOCOL_KEYBOARD: u8 = 1;
pub const HID_PROTOCOL_MOUSE: u8 = 2;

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
    Setup {
        request_type: 0x80,
        request: 6,
        value: u16::from(kind) << 8 | u16::from(index),
        index: 0,
        length,
    }
}
pub fn set_address(addr: u8) -> Setup {
    Setup {
        request_type: 0x00,
        request: 5,
        value: u16::from(addr),
        index: 0,
        length: 0,
    }
}
pub fn set_configuration(value: u8) -> Setup {
    Setup {
        request_type: 0x00,
        request: 9,
        value: u16::from(value),
        index: 0,
        length: 0,
    }
}
pub fn hub_descriptor(length: u16) -> Setup {
    Setup {
        request_type: 0xa0,
        request: 6,
        value: u16::from(DT_HUB) << 8,
        index: 0,
        length,
    }
}
pub fn port_status(port: u8) -> Setup {
    Setup {
        request_type: 0xa3,
        request: 0,
        value: 0,
        index: u16::from(port),
        length: 4,
    }
}
pub fn set_port_feature(port: u8, feature: u16) -> Setup {
    Setup {
        request_type: 0x23,
        request: 3,
        value: feature,
        index: u16::from(port),
        length: 0,
    }
}
pub fn clear_port_feature(port: u8, feature: u16) -> Setup {
    Setup {
        request_type: 0x23,
        request: 1,
        value: feature,
        index: u16::from(port),
        length: 0,
    }
}
pub fn clear_hub_feature(feature: u16) -> Setup {
    Setup {
        request_type: 0x20,
        request: 1,
        value: feature,
        index: 0,
        length: 0,
    }
}
/// HID SET_PROTOCOL: 0 is the boot protocol.
pub fn set_protocol(iface: u8, protocol: u16) -> Setup {
    Setup {
        request_type: 0x21,
        request: 0x0b,
        value: protocol,
        index: u16::from(iface),
        length: 0,
    }
}
/// GET_DESCRIPTOR of an interface's HID report descriptor.
pub fn report_descriptor(iface: u8, length: u16) -> Setup {
    Setup {
        request_type: 0x81,
        request: 6,
        value: u16::from(DT_REPORT) << 8,
        index: u16::from(iface),
        length,
    }
}
/// HID SET_IDLE: 0 reports only on change.
pub fn set_idle(iface: u8) -> Setup {
    Setup {
        request_type: 0x21,
        request: 0x0a,
        value: 0,
        index: u16::from(iface),
        length: 0,
    }
}
/// HID SET_REPORT, output report 0: the keyboard's LEDs.
pub fn set_leds(iface: u8) -> Setup {
    Setup {
        request_type: 0x21,
        request: 0x09,
        value: 0x0200,
        index: u16::from(iface),
        length: 1,
    }
}

/// An interrupt IN endpoint.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct IntIn {
    pub ep: u8,
    pub mps: u16,
    pub interval: u8,
}

/// A boot interface: its number, its interrupt IN endpoint and its
/// report descriptor's length (from its HID descriptor; 0: none said).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Iface {
    pub iface: u8,
    pub ep: IntIn,
    pub report_len: u16,
}

/// What a configuration offers this host.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Function {
    Hub(IntIn),
    /// A boot keyboard, a boot mouse, or both (a wireless receiver for a
    /// keyboard and a mouse is one device with an interface for each),
    /// and the first other HID interfaces, which may be a joystick or
    /// gamepad (their report descriptors say: `hid::parse_pad`).
    Hid {
        kbd: Option<Iface>,
        mouse: Option<Iface>,
        others: [Option<Iface>; OTHERS],
    },
    None,
}

/// HID interfaces besides the boot ones `parse_config` passes on.
pub const OTHERS: usize = 2;

/// The configuration's value and what in it the host uses: a hub's
/// interface, else the first boot keyboard and the first boot mouse
/// interfaces, and the first `OTHERS` other HID ones.
pub fn parse_config(c: &[u8]) -> Option<(u8, Function)> {
    if c.len() < 9 || c[1] != DT_CONFIG {
        return None;
    }
    let value = c[5];
    let (mut kbd, mut mouse) = (None, None);
    let mut others = [None; OTHERS];
    // the interface being read: its number, whether it is a hub
    // (Some(0)), a boot keyboard (Some(1)), a boot mouse (Some(2)) or
    // another HID interface (Some(3)), and its report descriptor's length
    let mut cur: Option<(u8, Option<u8>, u16)> = None;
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
                let what = match (class, sub, proto) {
                    (CLASS_HUB, _, _) => Some(0),
                    (CLASS_HID, HID_SUBCLASS_BOOT, HID_PROTOCOL_KEYBOARD) => Some(1),
                    (CLASS_HID, HID_SUBCLASS_BOOT, HID_PROTOCOL_MOUSE) => Some(2),
                    (CLASS_HID, _, _) => Some(3),
                    _ => None,
                };
                cur = Some((d[2], what, 0));
            }
            // the HID descriptor, between the interface and its endpoint
            DT_HID if len >= 9 && d[6] == DT_REPORT => {
                if let Some(c) = cur.as_mut() {
                    c.2 = u16::from_le_bytes([d[7], d[8]]);
                }
            }
            DT_ENDPOINT if len >= 7 => {
                let (addr, attr) = (d[2], d[3]);
                let ep = IntIn {
                    ep: addr & 0x0f,
                    mps: u16::from_le_bytes([d[4], d[5]]) & 0x7ff,
                    interval: d[6],
                };
                // an interface's first interrupt IN endpoint (a pad may
                // list an OUT one, for rumble or its LEDs, before it)
                if addr & 0x80 == 0 || attr & 3 != 3 {
                    i += len;
                    continue;
                }
                match cur {
                    Some((_, Some(0), _)) => return Some((value, Function::Hub(ep))),
                    Some((iface, Some(1), report_len)) if kbd.is_none() => {
                        kbd = Some(Iface {
                            iface,
                            ep,
                            report_len,
                        })
                    }
                    Some((iface, Some(2), report_len)) if mouse.is_none() => {
                        mouse = Some(Iface {
                            iface,
                            ep,
                            report_len,
                        })
                    }
                    Some((iface, Some(3), report_len)) => {
                        if let Some(free) = others.iter_mut().find(|o| o.is_none()) {
                            *free = Some(Iface {
                                iface,
                                ep,
                                report_len,
                            });
                        }
                    }
                    _ => {}
                }
                // one endpoint an interface
                cur = None;
            }
            _ => {}
        }
        i += len;
    }
    if kbd.is_none() && mouse.is_none() && others[0].is_none() {
        return Some((value, Function::None));
    }
    Some((value, Function::Hid { kbd, mouse, others }))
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

    /// A receiver for a keyboard and a mouse: a boot keyboard interface
    /// and a boot mouse one.
    pub const COMBO_CONFIG: [u8; 59] = {
        let mut c = KEYBOARD_CONFIG;
        c[34 + 6] = HID_SUBCLASS_BOOT;
        c[34 + 7] = HID_PROTOCOL_MOUSE;
        // its report descriptor: hid's plain wheel mouse
        c[34 + 9 + 7] = crate::hid::tests::PLAIN.len() as u8;
        c
    };

    pub const MOUSE_CONFIG: [u8; 34] = {
        let mut c = [0u8; 34];
        let mut i = 0;
        while i < 34 {
            c[i] = KEYBOARD_CONFIG[i];
            i += 1;
        }
        c[2] = 34;
        c[4] = 1;
        c[16] = HID_PROTOCOL_MOUSE;
        c[31] = 4;
        c
    };

    const KBD: Iface = Iface {
        iface: 0,
        ep: IntIn {
            ep: 1,
            mps: 8,
            interval: 10,
        },
        report_len: 65,
    };

    #[test]
    fn keyboard() {
        assert_eq!(
            parse_config(&KEYBOARD_CONFIG),
            Some((
                1,
                Function::Hid {
                    kbd: Some(KBD),
                    mouse: None,
                    // the consumer keys' interface: a pad if its report
                    // descriptor says so
                    others: [
                        Some(Iface {
                            iface: 1,
                            ep: IntIn {
                                ep: 2,
                                mps: 4,
                                interval: 10
                            },
                            report_len: 50
                        }),
                        None
                    ]
                }
            ))
        );
    }

    #[test]
    fn mouse_and_combo() {
        let mouse = Iface {
            iface: 0,
            ep: IntIn {
                ep: 1,
                mps: 4,
                interval: 10,
            },
            report_len: 65,
        };
        assert_eq!(
            parse_config(&MOUSE_CONFIG),
            Some((
                1,
                Function::Hid {
                    kbd: None,
                    mouse: Some(mouse),
                    others: [None; OTHERS]
                }
            ))
        );
        let mouse = Iface {
            iface: 1,
            ep: IntIn {
                ep: 2,
                mps: 4,
                interval: 10,
            },
            report_len: 52,
        };
        assert_eq!(
            parse_config(&COMBO_CONFIG),
            Some((
                1,
                Function::Hid {
                    kbd: Some(KBD),
                    mouse: Some(mouse),
                    others: [None; OTHERS]
                }
            ))
        );
    }

    #[test]
    fn hub() {
        assert_eq!(
            parse_config(&HUB_CONFIG),
            Some((
                1,
                Function::Hub(IntIn {
                    ep: 1,
                    mps: 1,
                    interval: 12
                })
            ))
        );
    }

    #[test]
    fn other_and_garbage() {
        let mut c = KEYBOARD_CONFIG;
        c[16] = 0; // no boot protocol: another HID interface
        assert_eq!(
            parse_config(&c[..34]),
            Some((
                1,
                Function::Hid {
                    kbd: None,
                    mouse: None,
                    others: [Some(KBD), None]
                }
            ))
        );
        c[14] = 0xff; // not HID at all
        assert_eq!(parse_config(&c[..34]), Some((1, Function::None)));
        assert_eq!(parse_config(&[9, 4, 0]), None);
        // a descriptor that claims to run past the end
        let mut c = KEYBOARD_CONFIG;
        c[9] = 200;
        assert_eq!(parse_config(&c), Some((1, Function::None)));
    }

    #[test]
    fn out_endpoint_first() {
        // a gamepad whose interface lists its interrupt OUT endpoint (for
        // rumble) before its IN one
        let c: [u8; 41] = [
            9, 2, 41, 0, 1, 1, 0, 0x80, 50, //
            9, 4, 0, 0, 2, 3, 0, 0, 0, //
            9, 0x21, 0x11, 1, 0, 1, 0x22, 90, 0, //
            7, 5, 0x02, 3, 32, 0, 4, //
            7, 5, 0x81, 3, 32, 0, 4,
        ];
        assert_eq!(
            parse_config(&c),
            Some((
                1,
                Function::Hid {
                    kbd: None,
                    mouse: None,
                    others: [
                        Some(Iface {
                            iface: 0,
                            ep: IntIn {
                                ep: 1,
                                mps: 32,
                                interval: 4
                            },
                            report_len: 90
                        }),
                        None
                    ]
                }
            ))
        );
    }

    #[test]
    fn setup_bytes() {
        let s = get_descriptor(DT_CONFIG, 0, 9);
        assert_eq!(s.bytes(), [0x80, 6, 0, 2, 0, 0, 9, 0]);
        assert_eq!(Setup::from_bytes(&s.bytes()), s);
    }
}
