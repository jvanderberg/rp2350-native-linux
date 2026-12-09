//! A mouse's reports in report protocol (HID 1.11, 6.2.2): where its
//! buttons, motion and wheel are, read out of its report descriptor.
//!
//! In boot protocol a mouse sends only buttons, X and Y (3 bytes); many
//! leave the wheel out then. In report protocol the reports are what the
//! descriptor says: often a report ID first, 12- or 16-bit motion, and
//! the wheel. Only what a mouse needs is read: the Input items' variable
//! fields for the buttons (Button page 1 to 8), X, Y and the wheel
//! (Generic Desktop 0x30, 0x31, 0x38), in the report that has X.

/// A field of a report: where it is, in bits after the report ID.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Field {
    pub bit: u16,
    pub size: u8,
    pub signed: bool,
}

impl Field {
    /// The field's value in `data` (the report without its ID); 0 if the
    /// report is too short.
    pub fn get(&self, data: &[u8]) -> i32 {
        if self.size == 0 || self.size > 32 {
            return 0;
        }
        let mut v: u32 = 0;
        for i in 0..u16::from(self.size) {
            let Some(b) = self.bit.checked_add(i) else {
                return 0;
            };
            let Some(&byte) = data.get(usize::from(b / 8)) else {
                return 0;
            };
            v |= u32::from(byte >> (b % 8) & 1) << i;
        }
        let s = u32::from(self.size);
        if self.signed && s < 32 && v & 1 << (s - 1) != 0 {
            (v | !0 << s) as i32
        } else {
            v as i32
        }
    }
}

/// Where a mouse's report has what the host reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mouse {
    /// The report's ID (its first byte), if the device numbers its reports.
    pub id: Option<u8>,
    /// Buttons 1 to 5 (left, right, middle, back, forward).
    pub buttons: [Option<Field>; 5],
    pub x: Field,
    pub y: Field,
    pub wheel: Option<Field>,
}

/// A mouse report as the host passes it on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Motion {
    /// Bit n: button n + 1.
    pub buttons: u8,
    pub dx: i32,
    pub dy: i32,
    /// Up (away from you) is positive.
    pub wheel: i32,
}

impl Mouse {
    /// What `report` says, or None if it is another report.
    pub fn read(&self, report: &[u8]) -> Option<Motion> {
        let data = match self.id {
            Some(id) => {
                if report.first() != Some(&id) {
                    return None;
                }
                &report[1..]
            }
            None => report,
        };
        let mut buttons = 0;
        for (i, b) in self.buttons.iter().enumerate() {
            if b.is_some_and(|b| b.get(data) != 0) {
                buttons |= 1 << i;
            }
        }
        Some(Motion {
            buttons,
            dx: self.x.get(data),
            dy: self.y.get(data),
            wheel: self.wheel.map_or(0, |w| w.get(data)),
        })
    }
}

/// A boot protocol report: buttons, X, Y, and the wheel if there is a
/// fourth byte.
pub fn boot(report: &[u8]) -> Option<Motion> {
    if report.len() < 3 {
        return None;
    }
    Some(Motion {
        buttons: report[0] & 0x1f,
        dx: i32::from(report[1] as i8),
        dy: i32::from(report[2] as i8),
        wheel: report.get(3).map_or(0, |&w| i32::from(w as i8)),
    })
}

const PAGE_DESKTOP: u16 = 0x01;
const PAGE_BUTTON: u16 = 0x09;
const USAGE_X: u16 = 0x30;
const USAGE_Y: u16 = 0x31;
const USAGE_WHEEL: u16 = 0x38;

/// Reports with their own ID a descriptor may have, for the bit counts.
const REPORT_IDS: usize = 16;
/// Usages an item may list (more are taken as the last one's).
const USAGES: usize = 8;

/// A field found, with its report's ID (0: none).
#[derive(Clone, Copy)]
struct Found {
    id: u8,
    f: Field,
}

/// Where the buttons, motion and wheel are in `desc` (a report
/// descriptor): those in the report that has X and Y, or None.
pub fn parse(desc: &[u8]) -> Option<Mouse> {
    // globals
    let (mut page, mut lmin, mut size, mut count, mut id) = (0u16, 0i32, 0u32, 0u32, 0u8);
    // locals, cleared after each main item: usages (page << 16 | usage)
    let mut usages = [0u32; USAGES];
    let mut nusages = 0;
    let (mut umin, mut umax): (Option<u32>, Option<u32>) = (None, None);
    // bits so far in each report: (ID, bits)
    let mut bits = [(0u8, 0u32); REPORT_IDS];
    let mut nbits = 1;
    let (mut x, mut y, mut wheel): (Option<Found>, Option<Found>, Option<Found>) =
        (None, None, None);
    let mut buttons: [Option<Found>; 5] = [None; 5];

    let mut i = 0;
    while i < desc.len() {
        let p = desc[i];
        if p == 0xfe {
            // a long item: its size is the next byte
            let Some(&n) = desc.get(i + 1) else { break };
            i += 3 + usize::from(n);
            continue;
        }
        let n = [0, 1, 2, 4][usize::from(p & 3)];
        // cut short (the host reads only so much of a long descriptor):
        // what came before still counts
        let Some(d) = desc.get(i + 1..i + 1 + n) else {
            break;
        };
        i += 1 + n;
        let mut u = 0u32;
        for (k, &b) in d.iter().enumerate() {
            u |= u32::from(b) << (8 * k);
        }
        // the same, signed
        let s = match n {
            1 => i32::from(u as u8 as i8),
            2 => i32::from(u as u16 as i16),
            _ => u as i32,
        };
        let (kind, tag) = (p >> 2 & 3, p >> 4);
        match (kind, tag) {
            // Input
            (0, 8) => {
                let slot = match bits[..nbits].iter().position(|b| b.0 == id) {
                    Some(k) => k,
                    None if nbits < REPORT_IDS => {
                        bits[nbits] = (id, 0);
                        nbits += 1;
                        nbits - 1
                    }
                    None => return None,
                };
                let (constant, variable) = (u & 1 != 0, u & 2 != 0);
                // Cap per-item field count and use checked arithmetic so a
                // crafted USB descriptor cannot hang core 1 or overflow u32.
                let total_bits = count.checked_mul(size)?;
                let next_bits = bits[slot].1.checked_add(total_bits)?;
                if next_bits > u32::from(u16::MAX) {
                    return None;
                }
                if !constant && variable && size > 0 && size <= 32 {
                    let iter_count = count.min(256);
                    for k in 0..iter_count {
                        let Some(at) = k
                            .checked_mul(size)
                            .and_then(|o| bits[slot].1.checked_add(o))
                        else {
                            break;
                        };
                        let usage = if nusages > 0 {
                            Some(usages[(k as usize).min(nusages - 1)])
                        } else {
                            match (umin, umax) {
                                (Some(a), Some(b)) => Some(a.saturating_add(k).min(b)),
                                _ => None,
                            }
                        };
                        let Some(usage) = usage else { continue };
                        if at > u32::from(u16::MAX) {
                            break;
                        }
                        let up = if usage >> 16 != 0 {
                            (usage >> 16) as u16
                        } else {
                            page
                        };
                        let f = Found {
                            id,
                            f: Field {
                                bit: at as u16,
                                size: size as u8,
                                signed: lmin < 0,
                            },
                        };
                        match (up, usage as u16) {
                            (PAGE_DESKTOP, USAGE_X) if x.is_none() => x = Some(f),
                            (PAGE_DESKTOP, USAGE_Y) if y.is_none() => y = Some(f),
                            (PAGE_DESKTOP, USAGE_WHEEL) if wheel.is_none() => wheel = Some(f),
                            (PAGE_BUTTON, b @ 1..=5) if buttons[usize::from(b - 1)].is_none() => {
                                buttons[usize::from(b - 1)] = Some(f)
                            }
                            _ => {}
                        }
                    }
                }
                bits[slot].1 = next_bits;
            }
            // Output, Feature, Collection, End Collection: only the locals go
            (0, _) => {}
            (1, 0) => page = u as u16,
            (1, 1) => lmin = s,
            (1, 7) => size = u,
            (1, 8) => id = u as u8,
            (1, 9) => count = u,
            (2, 0) => {
                // a 4-byte usage carries its page
                let full = if n == 4 { u } else { u32::from(page) << 16 | u };
                if nusages < USAGES {
                    usages[nusages] = full;
                    nusages += 1;
                }
            }
            (2, 1) => umin = Some(u),
            (2, 2) => umax = Some(u),
            _ => {}
        }
        if kind == 0 {
            nusages = 0;
            umin = None;
            umax = None;
        }
    }
    // the usages' pages are folded in where they were set: compare the
    // usage alone
    let (x, y) = (x?, y?);
    if x.id != y.id {
        return None;
    }
    let same = |f: Option<Found>| f.filter(|f| f.id == x.id).map(|f| f.f);
    Some(Mouse {
        id: (x.id != 0).then_some(x.id),
        buttons: buttons.map(same),
        x: x.f,
        y: y.f,
        wheel: same(wheel),
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// The common wheel mouse: 3 buttons and padding, then X, Y and the
    /// wheel a byte each; no report ID.
    pub const PLAIN: [u8; 52] = [
        0x05, 0x01, 0x09, 0x02, 0xa1, 0x01, 0x09, 0x01, 0xa1, 0x00, 0x05, 0x09, 0x19, 0x01, 0x29,
        0x03, //
        0x15, 0x00, 0x25, 0x01, 0x95, 0x03, 0x75, 0x01, 0x81, 0x02, 0x95, 0x01, 0x75, 0x05, 0x81,
        0x01, //
        0x05, 0x01, 0x09, 0x30, 0x09, 0x31, 0x09, 0x38, 0x15, 0x81, 0x25, 0x7f, 0x75, 0x08, 0x95,
        0x03, //
        0x81, 0x06, 0xc0, 0xc0,
    ];

    /// A receiver's mouse: report ID 2, 16 buttons, 12-bit X and Y, the
    /// wheel, then AC Pan (a 2-byte usage on the consumer page).
    const RECEIVER: [u8; 71] = [
        0x05, 0x01, 0x09, 0x02, 0xa1, 0x01, 0x85, 0x02, 0x09, 0x01, 0xa1, 0x00, 0x05, 0x09, 0x19,
        0x01, //
        0x29, 0x10, 0x15, 0x00, 0x25, 0x01, 0x95, 0x10, 0x75, 0x01, 0x81, 0x02, 0x05, 0x01, 0x16,
        0x01, //
        0xf8, 0x26, 0xff, 0x07, 0x75, 0x0c, 0x95, 0x02, 0x09, 0x30, 0x09, 0x31, 0x81, 0x06, 0x15,
        0x81, //
        0x25, 0x7f, 0x75, 0x08, 0x95, 0x01, 0x09, 0x38, 0x81, 0x06, 0x05, 0x0c, 0x0a, 0x38, 0x02,
        0x95, //
        0x01, 0x81, 0x06, 0xc0, 0xc0, 0xc0, 0xc0,
    ];

    #[test]
    fn plain_mouse() {
        let m = parse(&PLAIN).unwrap();
        assert_eq!(m.id, None);
        assert_eq!(
            m.x,
            Field {
                bit: 8,
                size: 8,
                signed: true
            }
        );
        assert!(m.buttons[3].is_none());
        // right button, 3 left, 2 up, one notch down
        let r = m.read(&[0b010, 0xfd, 0x02, 0xff]).unwrap();
        assert_eq!(
            r,
            Motion {
                buttons: 0b010,
                dx: -3,
                dy: 2,
                wheel: -1
            }
        );
    }

    #[test]
    fn receiver_mouse() {
        let m = parse(&RECEIVER).unwrap();
        assert_eq!(m.id, Some(2));
        assert_eq!(
            m.x,
            Field {
                bit: 16,
                size: 12,
                signed: true
            }
        );
        assert_eq!(
            m.y,
            Field {
                bit: 28,
                size: 12,
                signed: true
            }
        );
        assert_eq!(
            m.wheel,
            Some(Field {
                bit: 40,
                size: 8,
                signed: true
            })
        );
        // left and button 5; X -300 (0xed4), Y 200 (0x0c8), the wheel up
        let r = m.read(&[2, 0b1_0001, 0, 0xd4, 0x8e, 0x0c, 1, 0]).unwrap();
        assert_eq!(
            r,
            Motion {
                buttons: 0b1_0001,
                dx: -300,
                dy: 200,
                wheel: 1
            }
        );
        // another report ID: not this one
        assert_eq!(m.read(&[3, 0, 0, 0, 0, 0, 0, 0]), None);
    }

    #[test]
    fn not_a_mouse() {
        // a keyboard's: no X
        let kbd = [
            0x05, 0x01, 0x09, 0x06, 0xa1, 0x01, 0x05, 0x07, 0x19, 0xe0, 0x29, 0xe7, 0x95, 0x08,
            0x75, 0x01, 0x81, 0x02, 0xc0,
        ];
        assert_eq!(parse(&kbd), None);
        // cut short before X: nothing; after the motion: all of it
        assert_eq!(parse(&PLAIN[..41]), None);
        assert_eq!(parse(&PLAIN[..51]), parse(&PLAIN));
    }

    #[test]
    fn boot_reports() {
        assert_eq!(
            boot(&[1, 5, 0xfb]),
            Some(Motion {
                buttons: 1,
                dx: 5,
                dy: -5,
                wheel: 0
            })
        );
        assert_eq!(boot(&[0, 0, 0, 1]).map(|m| m.wheel), Some(1));
        assert_eq!(boot(&[0, 0]), None);
    }

    #[test]
    fn malicious_huge_report_count_and_overflow() {
        // Report Size = 8, Report Count = 0xFFFF_FFFF, Input (Data, Var)
        let bad_count = [
            0x05, 0x01, // Usage Page (Generic Desktop)
            0x09, 0x30, // Usage (X)
            0x75, 0x08, // Report Size (8)
            0x97, 0xff, 0xff, 0xff, 0xff, // Report Count (4294967295)
            0x81, 0x02, // Input (Data, Var, Abs)
        ];
        assert_eq!(parse(&bad_count), None);

        // Field::get near u16::MAX must not panic on bit + i overflow
        let f = Field {
            bit: u16::MAX - 2,
            size: 8,
            signed: false,
        };
        assert_eq!(f.get(&[0xff; 4]), 0);
    }
}
