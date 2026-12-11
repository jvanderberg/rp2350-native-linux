//! HID reports in report protocol (HID 1.11, 6.2.2): what a mouse's and a
//! joystick's or gamepad's reports hold, read out of their report
//! descriptors (`walk` goes through a descriptor's items for both).
//!
//! **Mice.** In boot protocol a mouse sends only buttons, X and Y (3
//! bytes); many leave the wheel out then. In report protocol the reports
//! are what the descriptor says: often a report ID first, 12- or 16-bit
//! motion, and the wheel. Only what a mouse needs is read: the Input
//! items' variable fields for the buttons (Button page 1 to 8), X, Y and
//! the wheel (Generic Desktop 0x30, 0x31, 0x38), in the report that has X.
//!
//! **Pads** (joysticks and gamepads, which have no boot protocol): the
//! fields inside a Joystick, Gamepad or Multi-axis Controller application
//! collection: up to eight absolute axes (X, Y, Z, Rx, Ry, Rz, slider,
//! dial, wheel, and the simulation page's accelerator and brake, where
//! some put their triggers), a hat switch or D-pad buttons, and buttons 1
//! to 32. Each axis goes out scaled to -32768..32767 whatever its logical
//! range, the hat as x and y of -1, 0 or 1, the buttons as a bit mask:
//! Linux maps them as its hid-input does (rp2350-kbd.c).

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
const PAGE_SIMULATION: u16 = 0x02;
const PAGE_BUTTON: u16 = 0x09;
const USAGE_JOYSTICK: u16 = 0x04;
const USAGE_GAMEPAD: u16 = 0x05;
const USAGE_MULTI_AXIS: u16 = 0x08;
const USAGE_X: u16 = 0x30;
const USAGE_Y: u16 = 0x31;
const USAGE_WHEEL: u16 = 0x38;
const USAGE_HAT: u16 = 0x39;
const USAGE_DPAD_UP: u16 = 0x90;
const USAGE_DPAD_LEFT: u16 = 0x93;
const USAGE_ACCELERATOR: u16 = 0xc4;
const USAGE_BRAKE: u16 = 0xc5;

/// Reports with their own ID a descriptor may have, for the bit counts.
const REPORT_IDS: usize = 16;
/// Usages an item may list (more are taken as the last one's).
const USAGES: usize = 8;

/// One element of an Input item that carries data: a variable field
/// (not constant, not an array) with a usage, as `walk` finds it.
#[derive(Clone, Copy, Debug)]
struct Var {
    /// Its report's ID (0: the descriptor numbers none).
    id: u8,
    f: Field,
    /// Logical minimum and maximum.
    min: i64,
    max: i64,
    /// Its page and usage.
    page: u16,
    usage: u16,
    /// Relative (a mouse's motion), not absolute (a stick's position).
    relative: bool,
    /// The application collection it is in (Generic Desktop usage, 0:
    /// none or another page).
    app: u16,
}

/// Calls `f` for each data field of each Input item in `desc` (a report
/// descriptor), in order, up to the `REPORT_IDS + 1`th report ID's; None
/// if the descriptor is malformed past what a device could mean (counts
/// that overflow).
fn walk(desc: &[u8], mut f: impl FnMut(&Var)) -> Option<Sizes> {
    // globals
    let (mut page, mut lmin, mut size, mut count, mut id) = (0u16, 0i64, 0u32, 0u32, 0u8);
    // Logical Maximum, signed and unsigned: which it is depends on the
    // minimum (as Linux's hid-core reads it: 0xff in one byte is 255
    // after a minimum of 0, -1 after a negative one)
    let (mut lmax_s, mut lmax_u) = (0i64, 0i64);
    // locals, cleared after each main item: usages (page << 16 | usage)
    let mut usages = [0u32; USAGES];
    let mut nusages = 0;
    let (mut umin, mut umax): (Option<u32>, Option<u32>) = (None, None);
    // bits so far in each report: (ID, bits)
    let mut bits = [(0u8, 0u32); REPORT_IDS];
    let mut nbits = 1;
    // collections: how deep, and the outermost application's usage
    let (mut depth, mut app) = (0u32, 0u16);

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
            1 => i64::from(u as u8 as i8),
            2 => i64::from(u as u16 as i16),
            _ => i64::from(u as i32),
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
                    // more reports than are counted: stop, and what came
                    // before still counts (as when the descriptor is cut
                    // short)
                    None => break,
                };
                let (constant, variable, relative) = (u & 1 != 0, u & 2 != 0, u & 4 != 0);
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
                        f(&Var {
                            id,
                            f: Field {
                                bit: at as u16,
                                size: size as u8,
                                signed: lmin < 0,
                            },
                            min: lmin,
                            max: if lmin < 0 { lmax_s } else { lmax_u },
                            page: up,
                            usage: usage as u16,
                            relative,
                            app,
                        });
                    }
                }
                bits[slot].1 = next_bits;
            }
            // Collection: an application's usage is what the device is
            (0, 10) => {
                if depth == 0 && u == 1 {
                    let first = if nusages > 0 { Some(usages[0]) } else { umin };
                    app = match first {
                        Some(a) if a >> 16 == u32::from(PAGE_DESKTOP) => a as u16,
                        Some(a) if a >> 16 == 0 && page == PAGE_DESKTOP => a as u16,
                        _ => 0,
                    };
                }
                depth = depth.saturating_add(1);
            }
            // End Collection
            (0, 12) => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    app = 0;
                }
            }
            // Output, Feature: only the locals go
            (0, _) => {}
            (1, 0) => page = u as u16,
            (1, 1) => lmin = s,
            (1, 2) => (lmax_s, lmax_u) = (s, i64::from(u)),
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
    Some(Sizes { bits, n: nbits })
}

/// The Input reports' sizes `walk` counted.
struct Sizes {
    /// (ID, bits)
    bits: [(u8, u32); REPORT_IDS],
    n: usize,
}

impl Sizes {
    /// Report `id`'s length in bytes, its ID byte (if it has one) not
    /// counted.
    fn bytes(&self, id: u8) -> usize {
        self.bits[..self.n]
            .iter()
            .find(|b| b.0 == id)
            .map_or(0, |b| b.1.div_ceil(8) as usize)
    }
}

/// A field found, with its report's ID (0: none).
#[derive(Clone, Copy)]
struct Found {
    id: u8,
    f: Field,
}

/// Where the buttons, motion and wheel are in `desc` (a report
/// descriptor): those in the report that has X and Y, or None.
pub fn parse(desc: &[u8]) -> Option<Mouse> {
    let (mut x, mut y, mut wheel): (Option<Found>, Option<Found>, Option<Found>) =
        (None, None, None);
    let mut buttons: [Option<Found>; 5] = [None; 5];
    walk(desc, |v| {
        let f = Found { id: v.id, f: v.f };
        match (v.page, v.usage) {
            (PAGE_DESKTOP, USAGE_X) if x.is_none() => x = Some(f),
            (PAGE_DESKTOP, USAGE_Y) if y.is_none() => y = Some(f),
            (PAGE_DESKTOP, USAGE_WHEEL) if wheel.is_none() => wheel = Some(f),
            (PAGE_BUTTON, b @ 1..=5) if buttons[usize::from(b - 1)].is_none() => {
                buttons[usize::from(b - 1)] = Some(f)
            }
            _ => {}
        }
    })?;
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

// ---- joysticks and gamepads -----------------------------------------------------

/// Axes a pad's layout keeps (the first found of each kind, this many).
pub const PAD_AXES: usize = 8;
/// Buttons a pad's layout keeps (Button usages 1 to this).
pub const PAD_BUTTONS: u8 = 32;
/// Runs of buttons (consecutive usages in consecutive fields) it keeps.
const BUTTON_RUNS: usize = 4;

/// Linux's absolute axis codes (linux/input-event-codes.h), as hid-input
/// gives a joystick's: Generic Desktop X to Wheel are ABS_X to ABS_WHEEL
/// (the usage's low nibble), the simulation page's accelerator and brake
/// ABS_GAS and ABS_BRAKE (where some gamepads put their triggers).
pub const ABS_GAS: u8 = 0x09;
pub const ABS_BRAKE: u8 = 0x0a;

/// An absolute axis of a pad: its field, its logical range, and the Linux
/// axis it is (`ABS_*`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Axis {
    pub f: Field,
    pub min: i32,
    pub max: i32,
    pub code: u8,
}

impl Axis {
    /// The axis's position in `data`, from -32768 (its minimum) to 32767
    /// (its maximum).
    fn get(&self, data: &[u8]) -> i16 {
        let (min, max) = (i64::from(self.min), i64::from(self.max));
        if max <= min {
            return 0;
        }
        let v = i64::from(self.f.get(data)).clamp(min, max);
        ((v - min) * 65535 / (max - min) - 32768) as i16
    }
}

/// Buttons `first` to `first + count - 1` (from 1), in `count` fields
/// `size` bits apart from bit `bit`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Buttons {
    pub bit: u16,
    pub size: u8,
    pub first: u8,
    pub count: u8,
}

/// Where a joystick's or gamepad's report (HID 1.11 application
/// collection Joystick, Gamepad or Multi-axis Controller) has its axes,
/// its hat switch or D-pad, and its buttons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pad {
    /// The report's ID (its first byte), if the device numbers its reports.
    pub id: Option<u8>,
    /// A Gamepad's collection (Linux's BTN_GAMEPAD buttons), not a
    /// Joystick's (BTN_JOYSTICK).
    pub gamepad: bool,
    pub axes: [Option<Axis>; PAD_AXES],
    /// The hat switch: its logical range is its directions, from north
    /// clockwise (8 of them, or 4); a value outside it is centred.
    pub hat: Option<Axis>,
    /// D-pad up, down, right, left as buttons (Generic Desktop 0x90-0x93).
    pub dpad: [Option<Field>; 4],
    pub buttons: [Option<Buttons>; BUTTON_RUNS],
    /// The highest button number (from 1) in `buttons`.
    pub nbuttons: u8,
    /// The report's length in bytes, its ID included.
    pub len: u16,
}

/// What a pad is, for Linux to make its input device: `codes[i]` is the
/// Linux axis of `PadState::axes[i]` (0xff: none).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PadCaps {
    pub codes: [u8; PAD_AXES],
    pub nbuttons: u8,
    pub gamepad: bool,
    /// It has a hat switch or a D-pad (`PadState::hat`).
    pub hat: bool,
    pub vendor: u16,
    pub product: u16,
}

/// A pad's report as the host passes it on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PadState {
    /// Each axis from -32768 to 32767, in the order of `PadCaps::codes`.
    pub axes: [i16; PAD_AXES],
    /// The hat or D-pad: -1 left (up), 0, 1 right (down).
    pub hat_x: i8,
    pub hat_y: i8,
    /// Bit n: button n + 1.
    pub buttons: u32,
}

/// The hat's eight directions from north, clockwise, as (x, y).
const HAT: [(i8, i8); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];

impl Pad {
    pub fn caps(&self, vendor: u16, product: u16) -> PadCaps {
        let mut codes = [0xff; PAD_AXES];
        for (c, a) in codes.iter_mut().zip(self.axes.iter()) {
            if let Some(a) = a {
                *c = a.code;
            }
        }
        PadCaps {
            codes,
            nbuttons: self.nbuttons,
            gamepad: self.gamepad,
            hat: self.hat.is_some() || self.dpad.iter().any(Option::is_some),
            vendor,
            product,
        }
    }

    /// What `report` says, or None if it is another report.
    pub fn read(&self, report: &[u8]) -> Option<PadState> {
        let data = match self.id {
            Some(id) => {
                if report.first() != Some(&id) {
                    return None;
                }
                &report[1..]
            }
            None => report,
        };
        let mut s = PadState::default();
        for (v, a) in s.axes.iter_mut().zip(self.axes.iter()) {
            if let Some(a) = a {
                *v = a.get(data);
            }
        }
        if let Some(h) = self.hat {
            let d = i64::from(h.f.get(data)) - i64::from(h.min);
            let n = i64::from(h.max) - i64::from(h.min) + 1;
            let dir = match n {
                8 if (0..8).contains(&d) => Some(d),
                4 if (0..4).contains(&d) => Some(d * 2),
                _ => None,
            };
            if let Some(dir) = dir {
                (s.hat_x, s.hat_y) = HAT[dir as usize];
            }
        }
        let on = |f: &Option<Field>| f.is_some_and(|f| f.get(data) != 0);
        let [up, down, right, left] = &self.dpad;
        if self.dpad.iter().any(Option::is_some) {
            s.hat_x = (s.hat_x + i8::from(on(right)) - i8::from(on(left))).clamp(-1, 1);
            s.hat_y = (s.hat_y + i8::from(on(down)) - i8::from(on(up))).clamp(-1, 1);
        }
        for b in self.buttons.iter().flatten() {
            for k in 0..b.count {
                let bit = u16::from(k) * u16::from(b.size) + b.bit;
                let f = Field {
                    bit,
                    size: b.size,
                    signed: false,
                };
                let n = b.first + k;
                if f.get(data) != 0 && (1..=PAD_BUTTONS).contains(&n) {
                    s.buttons |= 1 << (n - 1);
                }
            }
        }
        Some(s)
    }
}

/// The Linux axis a usage is, if a pad's axis.
fn pad_axis(page: u16, usage: u16) -> Option<u8> {
    match (page, usage) {
        (PAGE_DESKTOP, 0x30..=0x38) => Some((usage - 0x30) as u8),
        (PAGE_SIMULATION, USAGE_ACCELERATOR) => Some(ABS_GAS),
        (PAGE_SIMULATION, USAGE_BRAKE) => Some(ABS_BRAKE),
        _ => None,
    }
}

/// A joystick's or gamepad's layout in `desc` (a report descriptor): the
/// fields in a Joystick, Gamepad or Multi-axis Controller application
/// collection, in the report of the first of them; None if it has none.
pub fn parse_pad(desc: &[u8]) -> Option<Pad> {
    let mut pad = Pad {
        id: None,
        gamepad: false,
        axes: [None; PAD_AXES],
        hat: None,
        dpad: [None; 4],
        buttons: [None; BUTTON_RUNS],
        nbuttons: 0,
        len: 0,
    };
    // the report the pad's fields are in, once one is found
    let mut report: Option<u8> = None;
    let clamp = |v: i64| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let sizes = walk(desc, |v| {
        if !matches!(v.app, USAGE_JOYSTICK | USAGE_GAMEPAD | USAGE_MULTI_AXIS) {
            return;
        }
        let axis = pad_axis(v.page, v.usage).filter(|_| !v.relative);
        let hat = v.page == PAGE_DESKTOP && v.usage == USAGE_HAT;
        let dpad = v.page == PAGE_DESKTOP && (USAGE_DPAD_UP..=USAGE_DPAD_LEFT).contains(&v.usage);
        let button = v.page == PAGE_BUTTON && (1..=u16::from(PAD_BUTTONS)).contains(&v.usage);
        if axis.is_none() && !hat && !dpad && !button {
            return;
        }
        match report {
            Some(id) if id != v.id => return,
            Some(_) => {}
            None => {
                report = Some(v.id);
                pad.id = (v.id != 0).then_some(v.id);
                pad.gamepad = v.app == USAGE_GAMEPAD;
            }
        }
        let a = Axis {
            f: v.f,
            min: clamp(v.min),
            max: clamp(v.max),
            code: axis.unwrap_or(0),
        };
        if let Some(code) = axis {
            if !pad.axes.iter().flatten().any(|x| x.code == code)
                && let Some(free) = pad.axes.iter_mut().find(|x| x.is_none())
            {
                *free = Some(a);
            }
        } else if hat {
            if pad.hat.is_none() {
                pad.hat = Some(a);
            }
        } else if dpad {
            let k = usize::from(v.usage - USAGE_DPAD_UP);
            if pad.dpad[k].is_none() {
                pad.dpad[k] = Some(v.f);
            }
        } else {
            let n = v.usage as u8;
            // the run this one carries on, or a new one
            let next = pad.buttons.iter_mut().flatten().find(|b| {
                b.size == v.f.size
                    && u16::from(b.first) + u16::from(b.count) == u16::from(n)
                    && u32::from(b.bit) + u32::from(b.count) * u32::from(b.size)
                        == u32::from(v.f.bit)
            });
            match next {
                Some(b) => b.count += 1,
                None => {
                    let Some(free) = pad.buttons.iter_mut().find(|b| b.is_none()) else {
                        return;
                    };
                    *free = Some(Buttons {
                        bit: v.f.bit,
                        size: v.f.size,
                        first: n,
                        count: 1,
                    });
                }
            }
            pad.nbuttons = pad.nbuttons.max(n);
        }
    })?;
    let id = report?;
    pad.len = u16::try_from(sizes.bytes(id) + usize::from(id != 0)).unwrap_or(u16::MAX);
    Some(pad)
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

    /// The common cheap USB joystick (DragonRise 0079:0006, as in
    /// SNES-style pads): X, Y, Z twice and Rz a byte each, a 4-bit hat
    /// with a null state, 12 buttons, a vendor byte.
    pub const DRAGONRISE: [u8; 101] = [
        0x05, 0x01, 0x09, 0x04, 0xa1, 0x01, 0xa1, 0x02, 0x75, 0x08, 0x95, 0x05, 0x15, 0x00, 0x26,
        0xff, 0x00, 0x35, 0x00, 0x46, 0xff, 0x00, 0x09, 0x30, 0x09, 0x31, 0x09, 0x32, 0x09, 0x32,
        0x09, 0x35, 0x81, 0x02, 0x75, 0x04, 0x95, 0x01, 0x25, 0x07, 0x46, 0x3b, 0x01, 0x65, 0x14,
        0x09, 0x39, 0x81, 0x42, 0x65, 0x00, 0x75, 0x01, 0x95, 0x0c, 0x25, 0x01, 0x45, 0x01, 0x05,
        0x09, 0x19, 0x01, 0x29, 0x0c, 0x81, 0x02, 0x06, 0x00, 0xff, 0x75, 0x01, 0x95, 0x08, 0x25,
        0x01, 0x45, 0x01, 0x09, 0x01, 0x81, 0x02, 0xc0, 0xa1, 0x02, 0x75, 0x08, 0x95, 0x04, 0x46,
        0xff, 0x00, 0x26, 0xff, 0x00, 0x09, 0x02, 0x91, 0x02, 0xc0, 0xc0,
    ];

    /// A gamepad laid out as a DualShock 4's first report: report ID 1,
    /// the sticks (X, Y, Z, Rz), the hat, 14 buttons, a 6-bit counter,
    /// then the triggers as Rx and Ry.
    pub const GAMEPAD: [u8; 93] = [
        0x05, 0x01, 0x09, 0x05, 0xa1, 0x01, 0x85, 0x01, //
        0x09, 0x30, 0x09, 0x31, 0x09, 0x32, 0x09, 0x35, 0x15, 0x00, 0x26, 0xff, 0x00, 0x75, 0x08,
        0x95, 0x04, 0x81, 0x02, //
        0x09, 0x39, 0x15, 0x00, 0x25, 0x07, 0x35, 0x00, 0x46, 0x3b, 0x01, 0x65, 0x14, 0x75, 0x04,
        0x95, 0x01, 0x81, 0x42, //
        0x65, 0x00, 0x05, 0x09, 0x19, 0x01, 0x29, 0x0e, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95,
        0x0e, 0x81, 0x02, //
        0x06, 0x00, 0xff, 0x09, 0x20, 0x75, 0x06, 0x95, 0x01, 0x81, 0x02, //
        0x05, 0x01, 0x09, 0x33, 0x09, 0x34, 0x15, 0x00, 0x26, 0xff, 0x00, 0x75, 0x08, 0x95, 0x02,
        0x81, 0x02, //
        0xc0,
    ];

    #[test]
    fn dragonrise_joystick() {
        let p = parse_pad(&DRAGONRISE).unwrap();
        assert_eq!((p.id, p.gamepad, p.nbuttons), (None, false, 12));
        // 8 bytes, a low-speed packet's
        assert_eq!(p.len, 8);
        let caps = p.caps(0x0079, 0x0006);
        // X, Y, Z, Rz: the second Z is left out
        assert_eq!(caps.codes, [0, 1, 2, 5, 0xff, 0xff, 0xff, 0xff]);
        assert!(caps.hat);
        assert_eq!(p.axes[3].unwrap().f.bit, 32);
        // stick left and down, Z centred, hat south-west, buttons 1 and 12
        let s = p
            .read(&[0x00, 0xff, 0x80, 0x80, 0x7f, 0x15, 0x80, 0x00])
            .unwrap();
        assert_eq!(&s.axes[..4], &[-32768, 32767, 128, -129]);
        assert_eq!((s.hat_x, s.hat_y), (-1, 1));
        assert_eq!(s.buttons, 1 | 1 << 11);
        // the hat's null state: centred
        let s = p.read(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x0f, 0, 0]).unwrap();
        assert_eq!((s.hat_x, s.hat_y, s.buttons), (0, 0, 0));
    }

    #[test]
    fn gamepad_with_report_id() {
        let p = parse_pad(&GAMEPAD).unwrap();
        assert_eq!((p.id, p.gamepad, p.nbuttons), (Some(1), true, 14));
        // its ID, then 9 bytes
        assert_eq!(p.len, 10);
        assert_eq!(p.caps(1, 2).codes, [0, 1, 2, 5, 3, 4, 0xff, 0xff]);
        // one run of 14 buttons after the hat
        assert_eq!(
            p.buttons[0],
            Some(Buttons {
                bit: 36,
                size: 1,
                first: 1,
                count: 14
            })
        );
        assert_eq!(p.buttons[1], None);
        // hat north, button 13 (bit 48), right trigger full
        let s = p
            .read(&[1, 0x80, 0x80, 0x80, 0x80, 0x00, 0x00, 0x01 | 0xfc, 0, 0xff])
            .unwrap();
        assert_eq!((s.hat_x, s.hat_y), (0, -1));
        assert_eq!(s.buttons, 1 << 12);
        assert_eq!((s.axes[4], s.axes[5]), (-32768, 32767));
        // another report
        assert_eq!(p.read(&[0x11, 0, 0, 0, 0, 0, 0, 0, 0, 0]), None);
    }

    /// Triggers on the simulation page (with a one-byte Logical Maximum
    /// of 0xff, which is 255 after a minimum of 0) and the D-pad as buttons.
    #[test]
    fn simulation_triggers_and_dpad_buttons() {
        let d = [
            0x05, 0x01, 0x09, 0x05, 0xa1, 0x01, //
            0x05, 0x02, 0x09, 0xc4, 0x09, 0xc5, 0x15, 0x00, 0x25, 0xff, 0x75, 0x08, 0x95, 0x02,
            0x81, 0x02, //
            0x05, 0x01, 0x09, 0x90, 0x09, 0x91, 0x09, 0x92, 0x09, 0x93, 0x15, 0x00, 0x25, 0x01,
            0x75, 0x01, 0x95, 0x04, 0x81, 0x02, //
            0x75, 0x04, 0x95, 0x01, 0x81, 0x03, 0xc0,
        ];
        let p = parse_pad(&d).unwrap();
        let caps = p.caps(0, 0);
        assert_eq!(&caps.codes[..3], &[ABS_GAS, ABS_BRAKE, 0xff]);
        assert!(caps.hat);
        assert_eq!(caps.nbuttons, 0);
        // gas full, brake off, D-pad up and right
        let s = p.read(&[0xff, 0x00, 0b0101]).unwrap();
        assert_eq!(&s.axes[..2], &[32767, -32768]);
        assert_eq!((s.hat_x, s.hat_y), (1, -1));
    }

    #[test]
    fn mice_are_not_pads() {
        assert_eq!(parse_pad(&PLAIN), None);
        assert_eq!(parse_pad(&RECEIVER), None);
    }
}
