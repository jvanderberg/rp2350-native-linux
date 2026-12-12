//! The host against simulated devices: hubs, keyboards, mice, pads and an
//! Ethernet adapter that answer the requests as real ones do, plugged and
//! unplugged while it runs.

use super::*;
use crate::{Setup, Speed};
use std::boxed::Box;
use std::cell::RefCell;
use std::pin::Pin;
use std::rc::Rc;
use std::string::String;
use std::task::{Context, Poll, Waker};
use std::vec;
use std::vec::Vec;

const HUB_PORTS: usize = 4;

enum FakeKind {
    Hub {
        /// per port: what is plugged in, wPortStatus, wPortChange
        ports: [(Option<usize>, u16, u16); HUB_PORTS],
    },
    Keyboard {
        reports: Vec<[u8; 8]>,
        leds: Vec<u8>,
    },
    /// A receiver for a keyboard (endpoint 1) and a mouse (endpoint 2).
    Combo {
        reports: Vec<[u8; 8]>,
        moves: Vec<[u8; 4]>,
    },
    /// A joystick (hid's DragonRise): one HID interface, not boot.
    Pad { reports: Vec<[u8; 8]> },
    /// An Ethernet adapter as the AX88179B is: a vendor configuration, an
    /// NCM one and a CDC-ECM one (the third).
    Ecm(Box<FakeEcm>),
    /// An ASIX AX88772 family adapter (`crate::asix`).
    Asix(Box<FakeAsix>),
    /// A Realtek RTL8152 adapter in its driver-CD mode (0bda:8151, mass
    /// storage): what came to its bulk OUT endpoint.
    RealtekCd { out: Vec<Vec<u8>> },
    /// Stalls everything.
    Broken,
}

#[derive(Default)]
struct FakeEcm {
    /// The configuration set (its value), the data interface's alternate
    /// setting, the packet filter.
    config: u8,
    alt: u8,
    filter: u16,
    /// Packets to send in (frames cut up as the adapter does), and the
    /// DATA PID the host is to expect next.
    rx: std::collections::VecDeque<Vec<u8>>,
    in1: bool,
    /// The frame coming out so far, the frames out, and the next PID.
    tx: Vec<u8>,
    sent: Vec<Vec<u8>>,
    out1: bool,
    /// Notifications to send on its interrupt endpoint.
    notify: Vec<[u8; 8]>,
    /// Packets in so far, and the one to fail once (a transaction error:
    /// not taken, so sent again).
    ins: usize,
    fail_in: Option<usize>,
    /// Packets out taken so far, and the one to fail, how many times.
    outs: usize,
    fail_out: (usize, u32),
}

impl FakeEcm {
    /// A frame in: its packets, then a zero-length one if the last is full.
    fn frame(&mut self, f: &[u8]) {
        for c in f.chunks(64) {
            self.rx.push_back(c.to_vec());
        }
        if f.len().is_multiple_of(64) {
            self.rx.push_back(Vec::new());
        }
    }
    fn link(&mut self, up: bool) {
        self.notify.push([0xa1, 0, u8::from(up), 0, 0, 0, 0, 0]);
    }
}

/// An ASIX adapter: its commands, its PHY (over MDIO, while software has
/// the MII), its frames packed into transfers as the chip does.
#[derive(Default)]
struct FakeAsix {
    product: u16,
    /// Its chip code (`asix::AX88772*_CHIPCODE`).
    chip: u8,
    configured: bool,
    /// Software has the MII (`CMD_SET_SW_MII`).
    sw_mii: bool,
    phy: [u16; 32],
    node: [u8; 6],
    rx_ctl: u16,
    medium: Option<u16>,
    /// Every command written: (command, value, index).
    writes: Vec<(u8, u16, u16)>,
    rx: std::collections::VecDeque<Vec<u8>>,
    in1: bool,
    /// What has come out of the transfer under way, the frames out (their
    /// headers checked and taken off, and their padding), the next PID.
    tx: Vec<u8>,
    sent: Vec<Vec<u8>>,
    out1: bool,
    notify: Vec<[u8; 8]>,
}

/// Its MAC address, in its EEPROM and its node ID register.
const ASIX_MAC: [u8; 6] = [0x00, 0x0e, 0xc6, 0x88, 0x77, 0x2b];

/// Its configuration: one vendor interface, the interrupt endpoint and the
/// two bulk ones.
const ASIX_CONFIG: [u8; 39] = [
    9, 2, 39, 0, 1, 1, 0, 0xa0, 0x64, //
    9, 4, 0, 0, 3, 0xff, 0xff, 0, 7, //
    7, 5, 0x81, 3, 8, 0, 11, //
    7, 5, 0x82, 2, 64, 0, 0, //
    7, 5, 0x03, 2, 64, 0, 0,
];

impl FakeAsix {
    fn new(product: u16, chip: u8) -> FakeAsix {
        let mut a = FakeAsix {
            product,
            chip,
            node: ASIX_MAC,
            ..FakeAsix::default()
        };
        // the AX88772A's registers Linux puts back, one of them off
        a.phy[0x14] = 0x1234;
        a.phy[0x15] = 0x03c8;
        a.phy[0x16] = 0x4044;
        a
    }
    /// Frames in, as the chip packs them: each with its header, padded to
    /// an even length, run together and cut into packets (the transfers'
    /// ends don't matter to the host).
    fn frames(&mut self, frames: &[Vec<u8>]) {
        let mut stream = Vec::new();
        for f in frames {
            stream.extend(crate::asix::header(f.len()));
            stream.extend(f);
            if f.len() % 2 == 1 {
                stream.push(0);
            }
        }
        for c in stream.chunks(64) {
            self.rx.push_back(c.to_vec());
        }
        if stream.len().is_multiple_of(64) {
            self.rx.push_back(Vec::new());
        }
    }
    fn link(&mut self, up: bool) {
        self.notify.push([0xa1, 0, u8::from(up), 0, 0, 0, 0, 0]);
    }
    fn request(&mut self, s: Setup, data: &[u8], mps0: u8) -> Result<Vec<u8>, Error> {
        let (v, i) = (s.value, s.index);
        match (s.request_type, s.request) {
            (0x80, 6) => match s.value >> 8 {
                1 => {
                    let [p0, p1] = self.product.to_le_bytes();
                    Ok(vec![
                        18, 1, 0, 2, 0xff, 0xff, 0, mps0, 0x95, 0x0b, p0, p1, 0, 1, 1, 2, 3, 1,
                    ])
                }
                2 if v & 0xff == 0 => Ok(ASIX_CONFIG.to_vec()),
                _ => Err(Error::Stall),
            },
            (0x00, 9) => {
                self.configured = v == 1;
                Ok(vec![])
            }
            (0xc0, cmd) => {
                assert!(self.configured);
                match cmd {
                    crate::asix::CMD_READ_PHY_ID => Ok(vec![0xe0, 0x10]),
                    crate::asix::CMD_STATMNGSTS_REG => Ok(vec![self.chip | u8::from(self.sw_mii)]),
                    crate::asix::CMD_READ_EEPROM if (4..7).contains(&v) => {
                        let at = usize::from(v - 4) * 2;
                        Ok(ASIX_MAC[at..at + 2].to_vec())
                    }
                    crate::asix::CMD_READ_NODE_ID => Ok(self.node.to_vec()),
                    crate::asix::CMD_READ_MII_REG if self.sw_mii && v == 0x10 => {
                        Ok(self.phy[usize::from(i)].to_le_bytes().to_vec())
                    }
                    _ => Err(Error::Stall),
                }
            }
            (0x40, cmd) => {
                assert!(self.configured);
                self.writes.push((cmd, v, i));
                match cmd {
                    crate::asix::CMD_SET_SW_MII => self.sw_mii = true,
                    crate::asix::CMD_SET_HW_MII => self.sw_mii = false,
                    crate::asix::CMD_WRITE_MII_REG => {
                        assert!(
                            self.sw_mii && v == 0x10,
                            "MII written without software access"
                        );
                        self.phy[usize::from(i)] = u16::from_le_bytes([data[0], data[1]]);
                    }
                    crate::asix::CMD_WRITE_NODE_ID => self.node.copy_from_slice(data),
                    crate::asix::CMD_WRITE_RX_CTL => self.rx_ctl = v,
                    crate::asix::CMD_WRITE_MEDIUM_MODE => self.medium = Some(v),
                    _ => {}
                }
                Ok(vec![])
            }
            _ => Err(Error::Stall),
        }
    }
    /// A packet out: a short one ends the transfer, which must be whole
    /// frames, each its header, its bytes and the padding if they filled
    /// their last packet.
    fn out(&mut self, data: &[u8]) {
        self.tx.extend_from_slice(data);
        if data.len() == 64 {
            return;
        }
        let t = core::mem::take(&mut self.tx);
        let mut at = 0;
        while at < t.len() {
            let h: [u8; 4] = t[at..at + 4].try_into().unwrap();
            let len = crate::asix::rx_header(h).expect("frame header");
            let f = t[at + 4..at + 4 + len].to_vec();
            at += 4 + len;
            if (4 + len).is_multiple_of(64) {
                assert_eq!(t[at..at + 4], crate::asix::TX_PAD, "padding");
                at += 4;
            }
            self.sent.push(f);
        }
    }
}

/// The adapter's first configuration: one vendor-specific interface.
const VENDOR_CONFIG: [u8; 25] = [
    9, 2, 25, 0, 1, 1, 0, 0xa0, 0x17, //
    9, 4, 0, 0, 1, 0xff, 0xff, 0, 0, //
    7, 5, 0x81, 3, 8, 0, 11,
];

/// Its MAC address's string: "8C:AE:4C:12:34:56" written as 12 hex digits.
fn mac_string() -> Vec<u8> {
    let mut v = vec![26, 3];
    for c in "8CAE4C123456".bytes() {
        v.extend([c, 0]);
    }
    v
}

fn frame(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| (i as u8).wrapping_mul(7) ^ seed).collect()
}

/// The pad's configuration: one HID interface (no boot protocol) with
/// its report descriptor's length (hid's DRAGONRISE), and an interrupt IN endpoint.
const PAD_CONFIG: [u8; 34] = [
    9, 2, 34, 0, 1, 1, 0, 0x80, 50, //
    9, 4, 0, 0, 1, 3, 0, 0, 0, //
    9, 0x21, 0x11, 1, 0, 1, 0x22, 101, 0, //
    7, 5, 0x81, 3, 8, 0, 10,
];

/// A Realtek adapter's driver CD: one mass-storage interface (SCSI, bulk
/// only), its bulk IN and OUT endpoints.
const REALTEK_CD_CONFIG: [u8; 32] = [
    9, 2, 32, 0, 1, 1, 0, 0x80, 50, //
    9, 4, 0, 0, 2, 8, 6, 0x50, 0, //
    7, 5, 0x81, 2, 64, 0, 0, //
    7, 5, 0x02, 2, 64, 0, 0,
];

struct FakeDev {
    addr: u8,
    speed: Speed,
    kind: FakeKind,
    configured: bool,
}

#[derive(Default)]
struct State {
    devs: Vec<FakeDev>,
    root: Option<usize>,
    now: u64,
    pipes: [Option<(u8, u8)>; 16],
    log: Vec<String>,
    /// The hubs' change pipes never deliver (as seen on the board).
    hub_pipes_dead: bool,
}

impl State {
    fn add(&mut self, speed: Speed, kind: FakeKind) -> usize {
        self.devs.push(FakeDev {
            addr: 0,
            speed,
            kind,
            configured: false,
        });
        self.devs.len() - 1
    }
    fn hub() -> FakeKind {
        FakeKind::Hub {
            ports: [(None, 0, 0); HUB_PORTS],
        }
    }
    fn kbd() -> FakeKind {
        FakeKind::Keyboard {
            reports: Vec::new(),
            leds: Vec::new(),
        }
    }
    /// Plug `dev` into `hub`'s `port` (1-based).
    fn plug(&mut self, hub: usize, port: usize, dev: usize) {
        let FakeKind::Hub { ports } = &mut self.devs[hub].kind else {
            panic!()
        };
        ports[port - 1] = (Some(dev), desc::PS_CONNECTION | 1 << 8, desc::PC_CONNECTION);
    }
    fn unplug(&mut self, hub: usize, port: usize) {
        let FakeKind::Hub { ports } = &mut self.devs[hub].kind else {
            panic!()
        };
        ports[port - 1] = (None, 1 << 8, desc::PC_CONNECTION);
    }
    /// Devices the host can reach: the root's, and what is on enabled hub ports.
    fn reachable(&self) -> Vec<usize> {
        let mut out = Vec::new();
        let mut todo: Vec<usize> = self.root.into_iter().collect();
        while let Some(d) = todo.pop() {
            out.push(d);
            if let FakeKind::Hub { ports } = &self.devs[d].kind {
                for &(child, status, _) in ports {
                    if let Some(c) = child
                        && status & desc::PS_ENABLE != 0
                    {
                        todo.push(c);
                    }
                }
            }
        }
        out
    }
    fn behind_hub(&self, d: usize) -> bool {
        self.root != Some(d)
    }
    /// The device at `t.addr`: exactly one must answer.
    fn target(&self, t: &Target) -> usize {
        let at: Vec<usize> = self
            .reachable()
            .into_iter()
            .filter(|&d| self.devs[d].addr == t.addr)
            .collect();
        assert_eq!(at.len(), 1, "address {} answered by {:?}", t.addr, at);
        let d = at[0];
        let low_behind_hub = self.devs[d].speed == Speed::Low && self.behind_hub(d);
        assert_eq!(t.preamble, low_behind_hub, "preamble for device {d}");
        assert_eq!(t.speed, self.devs[d].speed);
        d
    }
    fn request(&mut self, t: Target, s: Setup, data: &[u8]) -> Result<Vec<u8>, Error> {
        let d = self.target(&t);
        if matches!(self.devs[d].kind, FakeKind::Broken) {
            return Err(Error::Stall);
        }
        let is_hub = matches!(self.devs[d].kind, FakeKind::Hub { .. });
        let mps0 = if self.devs[d].speed == Speed::Low {
            8
        } else {
            64
        };
        let (rt, rq) = (s.request_type, s.request);
        if let FakeKind::Asix(a) = &mut self.devs[d].kind
            && (rt, rq) != (0, 5)
        {
            let r = a.request(s, data, mps0);
            if (rt, rq) == (0, 9) {
                self.devs[d].configured = true;
            }
            self.log.push(std::format!(
                "dev{d} {rt:02x} {rq:02x} {:04x} {:04x} -> {}",
                s.value,
                s.index,
                r.is_ok()
            ));
            return r;
        }
        let r = match (rt, rq, s.value >> 8) {
            (0x80, 6, 1) => {
                let class = if is_hub { 9 } else { 0 };
                let configs = if let FakeKind::Ecm(_) = self.devs[d].kind {
                    3
                } else {
                    1
                };
                let [v0, v1, p0, p1] = if let FakeKind::RealtekCd { .. } = self.devs[d].kind {
                    [0xda, 0x0b, 0x51, 0x81]
                } else {
                    [0x34, 0x12, 0x78, 0x56]
                };
                Ok(vec![
                    18, 1, 0, 2, class, 0, 0, mps0, v0, v1, p0, p1, 0, 1, 0, 0, 0, configs,
                ])
            }
            (0x80, 6, 2) if matches!(self.devs[d].kind, FakeKind::Ecm(_)) => {
                Ok(match s.value & 0xff {
                    0 => VENDOR_CONFIG.to_vec(),
                    1 => desc::tests::AX88179B_NCM.to_vec(),
                    2 => desc::tests::AX88179B_ECM.to_vec(),
                    _ => return Err(Error::Stall),
                })
            }
            (0x80, 6, 3)
                if matches!(self.devs[d].kind, FakeKind::Ecm(_)) && s.value & 0xff == 5 =>
            {
                Ok(mac_string())
            }
            (0x00, 9, _) if matches!(self.devs[d].kind, FakeKind::Ecm(_)) => {
                let FakeKind::Ecm(e) = &mut self.devs[d].kind else {
                    unreachable!()
                };
                e.config = s.value as u8;
                self.devs[d].configured = true;
                Ok(vec![])
            }
            (0x01, 11, _) => {
                if let FakeKind::Ecm(e) = &mut self.devs[d].kind
                    && e.config == 3
                    && s.index == 1
                {
                    e.alt = s.value as u8;
                    Ok(vec![])
                } else {
                    Err(Error::Stall)
                }
            }
            (0x21, 0x43, _) => {
                if let FakeKind::Ecm(e) = &mut self.devs[d].kind
                    && e.config == 3
                    && s.index == 0
                {
                    e.filter = s.value;
                    Ok(vec![])
                } else {
                    Err(Error::Stall)
                }
            }
            // a receiver's mouse interface: hid's plain wheel mouse
            (0x81, 6, 0x22)
                if matches!(self.devs[d].kind, FakeKind::Combo { .. }) && s.index == 1 =>
            {
                Ok(crate::hid::tests::PLAIN.to_vec())
            }
            (0x81, 6, 0x22) if matches!(self.devs[d].kind, FakeKind::Pad { .. }) => {
                Ok(crate::hid::tests::DRAGONRISE.to_vec())
            }
            (0x80, 6, 2) => Ok(match self.devs[d].kind {
                FakeKind::Hub { .. } => desc::tests::HUB_CONFIG.to_vec(),
                FakeKind::Pad { .. } => PAD_CONFIG.to_vec(),
                FakeKind::Combo { .. } => desc::tests::COMBO_CONFIG.to_vec(),
                FakeKind::RealtekCd { .. } => REALTEK_CD_CONFIG.to_vec(),
                _ => desc::tests::KEYBOARD_CONFIG.to_vec(),
            }),
            (0x00, 5, _) => {
                self.devs[d].addr = s.value as u8;
                Ok(vec![])
            }
            (0x00, 9, _) => {
                self.devs[d].configured = true;
                Ok(vec![])
            }
            (0xa0, 6, 0x29) if is_hub => Ok(vec![9, 0x29, HUB_PORTS as u8, 0, 0, 50, 100, 0, 0xff]),
            (0x20, 1, _) if is_hub => Ok(vec![]),
            (0xa3, 0, _) | (0x23, _, _) if is_hub => {
                let FakeKind::Hub { ports } = &self.devs[d].kind else {
                    unreachable!()
                };
                let child = ports[usize::from(s.index) - 1].0;
                if let (0x23, 3, desc::PORT_RESET, Some(c)) = (rt, rq, s.value, child) {
                    self.devs[c].addr = 0;
                }
                let child_low = child.is_some_and(|c| self.devs[c].speed == Speed::Low);
                let FakeKind::Hub { ports } = &mut self.devs[d].kind else {
                    unreachable!()
                };
                let p = &mut ports[usize::from(s.index) - 1];
                match (rt, rq, s.value) {
                    (0xa3, 0, _) => Ok([p.1.to_le_bytes(), p.2.to_le_bytes()].concat()),
                    (0x23, 3, desc::PORT_POWER) => {
                        p.1 |= 1 << 8;
                        Ok(vec![])
                    }
                    (0x23, 3, desc::PORT_RESET) => {
                        if p.0.is_some() {
                            p.1 |= desc::PS_ENABLE;
                            p.2 |= desc::PC_RESET;
                            if child_low {
                                p.1 |= desc::PS_LOW_SPEED;
                            }
                        }
                        Ok(vec![])
                    }
                    (0x23, 1, desc::PORT_ENABLE) => {
                        p.1 &= !desc::PS_ENABLE;
                        Ok(vec![])
                    }
                    (0x23, 1, f) if (16..21).contains(&f) => {
                        p.2 &= !(1 << (f - 16));
                        Ok(vec![])
                    }
                    _ => Err(Error::Stall),
                }
            }
            (0x21, 0x0b | 0x0a, _) => Ok(vec![]),
            (0x21, 0x09, _) => {
                if let FakeKind::Keyboard { leds, .. } = &mut self.devs[d].kind {
                    leds.push(data[0]);
                }
                Ok(vec![])
            }
            _ => Err(Error::Stall),
        };
        self.log.push(std::format!(
            "dev{d} {rt:02x} {rq:02x} {:04x} {:04x} -> {}",
            s.value,
            s.index,
            r.is_ok()
        ));
        r
    }
}

struct FakeBus(Rc<RefCell<State>>);

/// Ready on its second poll: the test gets control between steps.
struct YieldOnce(bool);
impl Future for YieldOnce {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            Poll::Ready(())
        } else {
            self.0 = true;
            Poll::Pending
        }
    }
}

impl Bus for FakeBus {
    fn root(&mut self) -> Option<Speed> {
        let s = self.0.borrow();
        s.root.map(|d| s.devs[d].speed)
    }
    async fn reset_root(&mut self) -> Option<Speed> {
        self.root()
    }
    async fn control_in(&mut self, t: Target, s: Setup, buf: &mut [u8]) -> Result<usize, Error> {
        assert!(s.request_type & 0x80 != 0);
        let r = self.0.borrow_mut().request(t, s, &[])?;
        let n = r.len().min(buf.len()).min(usize::from(s.length));
        buf[..n].copy_from_slice(&r[..n]);
        Ok(n)
    }
    async fn control_out(&mut self, t: Target, s: Setup, data: &[u8]) -> Result<(), Error> {
        assert!(s.request_type & 0x80 == 0);
        assert_eq!(usize::from(s.length), data.len());
        self.0.borrow_mut().request(t, s, data).map(|_| ())
    }
    async fn delay_ms(&mut self, ms: u32) {
        self.0.borrow_mut().now += u64::from(ms);
        YieldOnce(false).await
    }
    fn pipes(&self) -> u8 {
        15
    }
    fn pipe_open(&mut self, pipe: u8, t: Target, ep: u8, _mps: u16, _interval_ms: u8) {
        let mut s = self.0.borrow_mut();
        assert!(
            s.pipes[usize::from(pipe)].is_none(),
            "pipe {pipe} opened twice"
        );
        s.pipes[usize::from(pipe)] = Some((t.addr, ep));
    }
    fn pipe_close(&mut self, pipe: u8) {
        self.0.borrow_mut().pipes[usize::from(pipe)] = None;
    }
    fn pipe_take(&mut self, pipe: u8, buf: &mut [u8]) -> Option<usize> {
        let mut s = self.0.borrow_mut();
        let dead = s.hub_pipes_dead;
        let (addr, ep) = s.pipes[usize::from(pipe)]?;
        let reach = s.reachable();
        let d = *reach.iter().find(|&&d| s.devs[d].addr == addr)?;
        match &mut s.devs[d].kind {
            FakeKind::Keyboard { reports, .. } if !reports.is_empty() => {
                buf[..8].copy_from_slice(&reports.remove(0));
                Some(8)
            }
            FakeKind::Pad { reports } if !reports.is_empty() => {
                buf[..8].copy_from_slice(&reports.remove(0));
                Some(8)
            }
            FakeKind::Combo { reports, .. } if ep == 1 && !reports.is_empty() => {
                buf[..8].copy_from_slice(&reports.remove(0));
                Some(8)
            }
            // in report protocol: buttons, X, Y, the wheel
            FakeKind::Combo { moves, .. } if ep == 2 && !moves.is_empty() => {
                buf[..4].copy_from_slice(&moves.remove(0));
                Some(4)
            }
            FakeKind::Ecm(e) if ep == 1 && !e.notify.is_empty() => {
                buf[..8].copy_from_slice(&e.notify.remove(0));
                Some(8)
            }
            FakeKind::Asix(a) if ep == 1 && !a.notify.is_empty() => {
                buf[..8].copy_from_slice(&a.notify.remove(0));
                Some(8)
            }
            FakeKind::Hub { .. } if dead => None,
            FakeKind::Hub { ports } => {
                let mut bits = 0u8;
                for (i, p) in ports.iter().enumerate() {
                    if p.2 != 0 {
                        bits |= 1 << (i + 1);
                    }
                }
                (bits != 0).then(|| {
                    buf[0] = bits;
                    1
                })
            }
            _ => None,
        }
    }
    async fn bulk_in(
        &mut self,
        t: Target,
        ep: u8,
        data1: bool,
        buf: &mut [u8],
    ) -> Result<Option<usize>, Error> {
        let mut s = self.0.borrow_mut();
        let d = s.target(&t);
        if let FakeKind::Asix(a) = &mut s.devs[d].kind {
            assert!(a.configured && ep == 2, "bulk IN");
            let Some(p) = a.rx.pop_front() else {
                return Ok(None);
            };
            assert_eq!(data1, a.in1, "bulk IN toggle");
            a.in1 = !a.in1;
            buf[..p.len()].copy_from_slice(&p);
            return Ok(Some(p.len()));
        }
        let FakeKind::Ecm(e) = &mut s.devs[d].kind else {
            return Err(Error::Stall);
        };
        assert_eq!((e.config, e.alt, ep), (3, 1, 2), "bulk IN");
        if e.rx.is_empty() {
            return Ok(None);
        }
        if e.fail_in == Some(e.ins) {
            e.fail_in = None;
            return Err(Error::Timeout);
        }
        e.ins += 1;
        let p = e.rx.pop_front().unwrap();
        assert_eq!(data1, e.in1, "bulk IN toggle");
        e.in1 = !e.in1;
        assert!(buf.len() >= p.len());
        buf[..p.len()].copy_from_slice(&p);
        Ok(Some(p.len()))
    }
    async fn bulk_out(&mut self, t: Target, ep: u8, data1: bool, data: &[u8]) -> Result<(), Error> {
        let mut s = self.0.borrow_mut();
        let d = s.target(&t);
        if let FakeKind::Asix(a) = &mut s.devs[d].kind {
            assert!(a.configured && ep == 3 && data.len() <= 64, "bulk OUT");
            assert_eq!(data1, a.out1, "bulk OUT toggle");
            a.out1 = !a.out1;
            a.out(data);
            return Ok(());
        }
        if let FakeKind::RealtekCd { out } = &mut s.devs[d].kind {
            assert!(ep == 2 && !data1, "bulk OUT");
            out.push(data.to_vec());
            assert!(s.devs[d].configured);
            return Ok(());
        }
        let FakeKind::Ecm(e) = &mut s.devs[d].kind else {
            return Err(Error::Stall);
        };
        assert_eq!((e.config, e.alt, ep), (3, 1, 3), "bulk OUT");
        assert!(data.len() <= 64);
        if e.fail_out.0 == e.outs && e.fail_out.1 > 0 {
            e.fail_out.1 -= 1;
            return Err(Error::Timeout);
        }
        e.outs += 1;
        assert_eq!(data1, e.out1, "bulk OUT toggle");
        e.out1 = !e.out1;
        e.tx.extend_from_slice(data);
        if data.len() < 64 {
            let f = core::mem::take(&mut e.tx);
            e.sent.push(f);
        }
        Ok(())
    }
}

/// What Linux would see of the Ethernet adapter.
#[derive(Default)]
struct NetSink {
    mac: Option<[u8; 6]>,
    /// eth0's address, if Linux has one yet.
    linux_mac: Option<[u8; 6]>,
    link: Vec<bool>,
    gone: usize,
    /// Linux has no room for a frame.
    full: bool,
    rx: Vec<u8>,
    frames: Vec<Vec<u8>>,
    /// Frames to send, and the one being sent's bytes handed out so far.
    tx: std::collections::VecDeque<Vec<u8>>,
}

#[derive(Default)]
struct Sink {
    reports: Vec<(u8, [u8; 8])>,
    moves: Vec<(u8, crate::hid::Motion)>,
    hellos: Vec<(u8, crate::hid::PadCaps)>,
    pads: Vec<(u8, crate::hid::PadState)>,
    gone: Vec<u8>,
    leds: u8,
    devices: [Option<super::DevInfo>; super::MAX_DEVICES],
    net: NetSink,
    idles: usize,
}
impl Keys for Rc<RefCell<Sink>> {
    fn report(&mut self, kbd: u8, r: &[u8; 8]) {
        self.borrow_mut().reports.push((kbd, *r));
    }
    fn mouse(&mut self, id: u8, m: &crate::hid::Motion) {
        self.borrow_mut().moves.push((id, *m));
    }
    fn pad_hello(&mut self, id: u8, caps: &crate::hid::PadCaps) {
        self.borrow_mut().hellos.push((id, *caps));
    }
    fn pad(&mut self, id: u8, s: &crate::hid::PadState) {
        self.borrow_mut().pads.push((id, *s));
    }
    fn gone(&mut self, kbd: u8) {
        self.borrow_mut().gone.push(kbd);
    }
    fn device(&mut self, slot: usize, info: Option<&super::DevInfo>) {
        self.borrow_mut().devices[slot] = info.copied();
    }
    fn leds(&mut self) -> u8 {
        self.borrow().leds
    }
    fn idle(&mut self) {
        self.borrow_mut().idles += 1;
    }
    fn net_up(&mut self, mac: [u8; 6]) {
        self.borrow_mut().net.mac = Some(mac);
    }
    fn net_mac(&mut self) -> Option<[u8; 6]> {
        self.borrow().net.linux_mac
    }
    fn net_link(&mut self, up: bool) {
        self.borrow_mut().net.link.push(up);
    }
    fn net_gone(&mut self) {
        self.borrow_mut().net.gone += 1;
    }
    fn net_rx_room(&mut self) -> bool {
        !self.borrow().net.full
    }
    fn net_rx(&mut self, off: usize, data: &[u8]) -> bool {
        let n = &mut self.borrow_mut().net;
        // a frame dropped part way is overwritten by the next, as in the ring
        if off == 0 {
            n.rx.clear();
        }
        assert_eq!(off, n.rx.len());
        n.rx.extend_from_slice(data);
        true
    }
    fn net_rx_done(&mut self, len: usize) {
        let n = &mut self.borrow_mut().net;
        assert_eq!(len, n.rx.len());
        let f = core::mem::take(&mut n.rx);
        n.frames.push(f);
    }
    fn net_tx(&mut self, off: usize, buf: &mut [u8]) -> Option<(usize, usize)> {
        let n = &self.borrow().net;
        let f = n.tx.front()?;
        let k = f.len().saturating_sub(off).min(buf.len());
        buf[..k].copy_from_slice(&f[off..off + k]);
        Some((f.len(), k))
    }
    fn net_tx_done(&mut self) {
        self.borrow_mut().net.tx.pop_front();
    }
}

/// The host running against `st`, stepped by hand.
struct Rig {
    st: Rc<RefCell<State>>,
    sink: Rc<RefCell<Sink>>,
    host: Rc<RefCell<Host>>,
    fut: Pin<Box<dyn Future<Output = ()>>>,
}

impl Rig {
    fn new(st: State) -> Rig {
        let st = Rc::new(RefCell::new(st));
        let sink = Rc::new(RefCell::new(Sink::default()));
        let host = Rc::new(RefCell::new(Host::new()));
        let (b, k, h) = (st.clone(), sink.clone(), host.clone());
        let fut = Box::pin(async move {
            let mut bus = FakeBus(b);
            let mut keys = k;
            // SAFETY (test): the host is borrowed only by this future while it runs
            let h = unsafe { &mut *h.as_ptr() };
            h.run(&mut bus, &mut keys).await
        });
        Rig {
            st,
            sink,
            host,
            fut,
        }
    }
    fn step(&mut self, n: usize) {
        let mut cx = Context::from_waker(Waker::noop());
        for _ in 0..n {
            assert!(self.fut.as_mut().poll(&mut cx).is_pending());
        }
    }
    fn keyboards(&self) -> usize {
        // SAFETY (test): read between polls
        unsafe { &*self.host.as_ptr() }.keyboards()
    }
    fn mice(&self) -> usize {
        // SAFETY (test): read between polls
        unsafe { &*self.host.as_ptr() }.mice()
    }
    fn pads(&self) -> usize {
        // SAFETY (test): read between polls
        unsafe { &*self.host.as_ptr() }.pads()
    }
    fn net(&self) -> bool {
        // SAFETY (test): read between polls
        unsafe { &*self.host.as_ptr() }.net()
    }
    /// The ASIX adapter `d`'s state.
    fn asix<R>(&self, d: usize, f: impl FnOnce(&mut FakeAsix) -> R) -> R {
        let mut s = self.st.borrow_mut();
        let FakeKind::Asix(a) = &mut s.devs[d].kind else {
            panic!()
        };
        f(a)
    }
    /// The adapter `d`'s state.
    fn ecm<R>(&self, d: usize, f: impl FnOnce(&mut FakeEcm) -> R) -> R {
        let mut s = self.st.borrow_mut();
        let FakeKind::Ecm(e) = &mut s.devs[d].kind else {
            panic!()
        };
        f(e)
    }
}

/// A keyboard already on a powered hub's port when the host starts (a warm
/// reboot): connected, but no connection change to say so.
#[test]
fn keyboard_already_on_hub() {
    let mut st = State::default();
    let hub = st.add(Speed::Full, State::hub());
    let kbd = st.add(Speed::Full, State::kbd());
    st.plug(hub, 1, kbd);
    let FakeKind::Hub { ports } = &mut st.devs[hub].kind else {
        panic!()
    };
    ports[0].2 = 0;
    st.root = Some(hub);
    let mut rig = Rig::new(st);
    rig.step(2000);
    assert_eq!(rig.keyboards(), 1);
}

#[test]
fn hub_with_two_keyboards() {
    let mut st = State::default();
    let hub = st.add(Speed::Full, State::hub());
    let ls = st.add(Speed::Low, State::kbd());
    let fs = st.add(Speed::Full, State::kbd());
    st.plug(hub, 2, ls);
    st.plug(hub, 3, fs);
    st.root = Some(hub);
    let mut rig = Rig::new(st);
    rig.step(2000);
    assert_eq!(rig.keyboards(), 2);
    {
        let s = rig.st.borrow();
        assert!(s.devs.iter().all(|d| d.configured));
        let addrs: Vec<u8> = s.devs.iter().map(|d| d.addr).collect();
        assert!(addrs.iter().all(|&a| a != 0));
    }
    // a key on each
    for (d, k) in [(ls, 4u8), (fs, 5u8)] {
        if let FakeKind::Keyboard { reports, .. } = &mut rig.st.borrow_mut().devs[d].kind {
            reports.push([0, 0, k, 0, 0, 0, 0, 0]);
        }
    }
    rig.step(10);
    let got: Vec<u8> = rig.sink.borrow().reports.iter().map(|r| r.1[2]).collect();
    assert_eq!(got.len(), 2);
    assert!(got.contains(&4) && got.contains(&5));
    // Caps Lock on: both keyboards hear it
    rig.sink.borrow_mut().leds = 2;
    rig.step(5);
    for d in [ls, fs] {
        let FakeKind::Keyboard { leds, .. } = &rig.st.borrow().devs[d].kind else {
            panic!()
        };
        assert_eq!(leds.last(), Some(&2));
    }
    // the low-speed one unplugged
    rig.st.borrow_mut().unplug(hub, 2);
    rig.step(50);
    assert_eq!(rig.keyboards(), 1);
    assert_eq!(rig.sink.borrow().gone.len(), 1);
    // and back
    let ls2 = rig.st.borrow_mut().add(Speed::Low, State::kbd());
    rig.st.borrow_mut().plug(hub, 1, ls2);
    rig.step(500);
    assert_eq!(rig.keyboards(), 2);
    // the hub unplugged: both keyboards gone
    rig.st.borrow_mut().root = None;
    rig.step(10);
    assert_eq!(rig.keyboards(), 0);
    assert_eq!(rig.sink.borrow().gone.len(), 3);
}

#[test]
fn keyboard_on_the_root_port() {
    let mut st = State::default();
    let k = st.add(Speed::Low, State::kbd());
    st.root = Some(k);
    let mut rig = Rig::new(st);
    rig.step(300);
    assert_eq!(rig.keyboards(), 1);
    assert!(rig.st.borrow().devs[k].configured);
}

#[test]
fn nested_hubs_and_a_broken_device() {
    let mut st = State::default();
    let top = st.add(Speed::Full, State::hub());
    let inner = st.add(Speed::Full, State::hub());
    let k = st.add(Speed::Low, State::kbd());
    let bad = st.add(Speed::Full, FakeKind::Broken);
    let k2 = st.add(Speed::Full, State::kbd());
    st.plug(top, 1, bad);
    st.plug(top, 2, inner);
    st.plug(inner, 4, k);
    st.plug(top, 4, k2);
    st.root = Some(top);
    let mut rig = Rig::new(st);
    rig.step(5000);
    assert_eq!(rig.keyboards(), 2);
    // the broken one never got an address, and its port was turned off
    let s = rig.st.borrow();
    let FakeKind::Hub { ports } = &s.devs[top].kind else {
        panic!()
    };
    assert_eq!(ports[0].1 & desc::PS_ENABLE, 0);
    assert!(s.devs[k].configured && s.devs[k2].configured);
}

#[test]
fn unplugging_a_hub_drops_whats_behind_it() {
    let mut st = State::default();
    let top = st.add(Speed::Full, State::hub());
    let inner = st.add(Speed::Full, State::hub());
    let k = st.add(Speed::Full, State::kbd());
    st.plug(top, 3, inner);
    st.plug(inner, 1, k);
    st.root = Some(top);
    let mut rig = Rig::new(st);
    rig.step(3000);
    assert_eq!(rig.keyboards(), 1);
    rig.st.borrow_mut().unplug(top, 3);
    rig.step(20);
    assert_eq!(rig.keyboards(), 0);
    assert_eq!(rig.sink.borrow().gone.len(), 1);
    // its pipes are closed: only the top hub's is left
    assert_eq!(rig.st.borrow().pipes.iter().flatten().count(), 1);
}

/// A keyboard-and-mouse receiver behind a hub: both its interfaces, each
/// on its own pipe, and both gone with it.
#[test]
fn keyboard_and_mouse_receiver() {
    let mut st = State::default();
    let hub = st.add(Speed::Full, State::hub());
    let rx = st.add(
        Speed::Full,
        FakeKind::Combo {
            reports: Vec::new(),
            moves: Vec::new(),
        },
    );
    st.plug(hub, 2, rx);
    st.root = Some(hub);
    let mut rig = Rig::new(st);
    rig.step(2000);
    assert_eq!((rig.keyboards(), rig.mice()), (1, 1));
    // the hub's pipe, the keyboard's and the mouse's
    assert_eq!(rig.st.borrow().pipes.iter().flatten().count(), 3);
    if let FakeKind::Combo { reports, moves } = &mut rig.st.borrow_mut().devs[rx].kind {
        reports.push([0, 0, 4, 0, 0, 0, 0, 0]);
        moves.push([1, 5, 0xfd, 0xff]);
    }
    rig.step(10);
    assert_eq!(rig.sink.borrow().reports.len(), 1);
    let id = rig.sink.borrow().reports[0].0;
    // read as its report descriptor says, the wheel too (a notch down)
    let m = crate::hid::Motion {
        buttons: 1,
        dx: 5,
        dy: -3,
        wheel: -1,
    };
    assert_eq!(rig.sink.borrow().moves, [(id, m)]);
    // the mouse was left in report protocol, the keyboard put in boot
    let log = rig.st.borrow().log.join("\n");
    assert!(
        log.contains("21 0b 0001 0001 -> true") && log.contains("21 0b 0000 0000 -> true"),
        "{log}"
    );
    rig.st.borrow_mut().unplug(hub, 2);
    rig.step(20);
    assert_eq!((rig.keyboards(), rig.mice()), (0, 0));
    assert_eq!(rig.sink.borrow().gone, [id]);
    assert_eq!(rig.st.borrow().pipes.iter().flatten().count(), 1);
}

/// A hub whose change pipe never reports: a device plugged in and out
/// after the host started is still seen, by reading the ports.
#[test]
fn hub_whose_pipe_never_reports() {
    let mut st = State {
        hub_pipes_dead: true,
        ..State::default()
    };
    let hub = st.add(Speed::Full, State::hub());
    st.root = Some(hub);
    let mut rig = Rig::new(st);
    rig.step(1000);
    assert_eq!(rig.mice(), 0);
    let rx = rig.st.borrow_mut().add(
        Speed::Low,
        FakeKind::Combo {
            reports: Vec::new(),
            moves: Vec::new(),
        },
    );
    rig.st.borrow_mut().plug(hub, 3, rx);
    rig.step(2000);
    assert_eq!((rig.keyboards(), rig.mice()), (1, 1));
    rig.st.borrow_mut().unplug(hub, 3);
    rig.step(2000);
    assert_eq!((rig.keyboards(), rig.mice()), (0, 0));
    assert_eq!(rig.sink.borrow().gone.len(), 1);
}

/// A joystick and a keyboard on a hub: the joystick is told of once, with
/// what it has, then its reports; the keyboard's second (consumer keys)
/// interface is not taken for a pad.
#[test]
fn joystick_beside_a_keyboard() {
    let mut st = State::default();
    let hub = st.add(Speed::Full, State::hub());
    let pad = st.add(
        Speed::Low,
        FakeKind::Pad {
            reports: Vec::new(),
        },
    );
    let kbd = st.add(Speed::Full, State::kbd());
    st.plug(hub, 1, pad);
    st.plug(hub, 2, kbd);
    st.root = Some(hub);
    let mut rig = Rig::new(st);
    rig.step(2000);
    assert_eq!((rig.keyboards(), rig.pads()), (1, 1));
    // the hub's pipe, the keyboard's and the pad's
    assert_eq!(rig.st.borrow().pipes.iter().flatten().count(), 3);
    let hellos = rig.sink.borrow().hellos.clone();
    assert_eq!(hellos.len(), 1);
    let (id, caps) = hellos[0];
    assert_eq!((caps.vendor, caps.product), (0x1234, 0x5678));
    assert_eq!(caps.codes[..4], [0, 1, 2, 5]);
    assert_eq!((caps.nbuttons, caps.gamepad, caps.hat), (12, false, true));
    // every device in the list: the hub, the pad (low speed, one HID
    // interface) and the keyboard
    let devices = rig.sink.borrow().devices;
    let listed: Vec<_> = devices.iter().flatten().collect();
    assert_eq!(listed.len(), 3);
    let p = listed.iter().find(|d| d.low_speed).unwrap();
    assert_eq!(
        (p.vendor, p.product, p.ifaces, p.iface[0][0]),
        (0x1234, 0x5678, 1, 3)
    );
    assert!(listed.iter().any(|d| d.iface[0][0] == 9 && !d.low_speed));
    // the stick full right, the hat east, button 3
    if let FakeKind::Pad { reports } = &mut rig.st.borrow_mut().devs[pad].kind {
        reports.push([0xff, 0x80, 0x80, 0x80, 0x80, 0x42, 0, 0]);
    }
    rig.step(10);
    let pads = rig.sink.borrow().pads.clone();
    assert_eq!(pads.len(), 1);
    assert_eq!(pads[0].0, id);
    let s = pads[0].1;
    assert_eq!(
        (s.axes[0], s.hat_x, s.hat_y, s.buttons),
        (32767, 1, 0, 1 << 2)
    );
    rig.st.borrow_mut().unplug(hub, 1);
    rig.step(20);
    assert_eq!(rig.pads(), 0);
    assert_eq!(rig.sink.borrow().gone, [id]);
    assert_eq!(rig.st.borrow().pipes.iter().flatten().count(), 2);
    // gone from the list too
    assert_eq!(rig.sink.borrow().devices.iter().flatten().count(), 2);
}

/// An Ethernet adapter beside a keyboard on a hub: its CDC-ECM
/// configuration (its third) is set up, its link followed, frames passed
/// both ways, whole and in order, a zero-length packet after a frame that
/// fills its last packet; held back while Linux has no room; gone with it.
#[test]
fn ethernet_adapter() {
    let mut st = State::default();
    let hub = st.add(Speed::Full, State::hub());
    let kbd = st.add(Speed::Full, State::kbd());
    let eth = st.add(Speed::Full, FakeKind::Ecm(Box::default()));
    st.plug(hub, 1, kbd);
    st.plug(hub, 3, eth);
    st.root = Some(hub);
    let mut rig = Rig::new(st);
    rig.step(3000);
    assert_eq!(rig.keyboards(), 1);
    assert!(rig.net());
    let all =
        desc::PF_PROMISCUOUS | desc::PF_ALL_MULTICAST | desc::PF_DIRECTED | desc::PF_BROADCAST;
    assert_eq!(rig.ecm(eth, |e| (e.config, e.alt, e.filter)), (3, 1, all));
    assert_eq!(
        rig.sink.borrow().net.mac,
        Some([0x8c, 0xae, 0x4c, 0x12, 0x34, 0x56])
    );
    // the hub's pipe, the keyboard's and the adapter's notifications
    assert_eq!(rig.st.borrow().pipes.iter().flatten().count(), 3);
    // down until it says it is up
    assert!(rig.sink.borrow().net.link.is_empty());
    rig.ecm(eth, |e| e.link(true));
    rig.step(10);
    assert_eq!(rig.sink.borrow().net.link, [true]);

    let ins = [frame(60, 1), frame(128, 2), frame(1514, 3), frame(64, 4)];
    rig.ecm(eth, |e| {
        for f in &ins {
            e.frame(f);
        }
    });
    let outs = [frame(1514, 9), frame(42, 8), frame(192, 7)];
    rig.sink.borrow_mut().net.tx.extend(outs.iter().cloned());
    rig.step(50);
    assert_eq!(rig.sink.borrow().net.frames, ins);
    assert!(rig.sink.borrow().net.tx.is_empty());
    assert_eq!(rig.ecm(eth, |e| e.sent.clone()), outs);

    // Linux full: the adapter keeps its frames until there is room
    rig.sink.borrow_mut().net.full = true;
    rig.ecm(eth, |e| e.frame(&frame(100, 5)));
    rig.step(20);
    assert_eq!(rig.sink.borrow().net.frames.len(), 4);
    assert_eq!(rig.ecm(eth, |e| e.rx.len()), 2);
    rig.sink.borrow_mut().net.full = false;
    rig.step(10);
    assert_eq!(rig.sink.borrow().net.frames.len(), 5);
    assert_eq!(rig.sink.borrow().net.frames[4], frame(100, 5));

    // the cable out: what Linux sends is dropped, not held
    rig.ecm(eth, |e| e.link(false));
    rig.step(10);
    assert_eq!(rig.sink.borrow().net.link, [true, false]);
    rig.sink.borrow_mut().net.tx.push_back(frame(60, 6));
    rig.step(10);
    assert!(rig.sink.borrow().net.tx.is_empty());
    assert_eq!(rig.ecm(eth, |e| e.sent.len()), 3);

    rig.st.borrow_mut().unplug(hub, 3);
    rig.step(20);
    assert!(!rig.net());
    assert_eq!(rig.sink.borrow().net.gone, 1);
    assert_eq!(rig.keyboards(), 1);
    assert_eq!(rig.st.borrow().pipes.iter().flatten().count(), 2);
}

/// A Realtek adapter plugged in as its driver CD: configured and told to
/// be an adapter, once; when it comes back as one (a CDC-ECM adapter on the
/// same port), it carries eth0.
#[test]
fn realtek_adapter_in_cd_mode() {
    let mut st = State::default();
    let hub = st.add(Speed::Full, State::hub());
    let kbd = st.add(Speed::Full, State::kbd());
    let cd = st.add(Speed::Full, FakeKind::RealtekCd { out: Vec::new() });
    st.plug(hub, 1, kbd);
    st.plug(hub, 3, cd);
    st.root = Some(hub);
    let mut rig = Rig::new(st);
    rig.step(3000);
    assert_eq!(rig.keyboards(), 1);
    assert!(!rig.net());
    {
        let s = rig.st.borrow();
        let FakeKind::RealtekCd { out } = &s.devs[cd].kind else {
            panic!()
        };
        assert_eq!(out, &[net::REALTEK_CD_SWITCH.to_vec()]);
        assert_eq!(&out[0][..4], b"USBC");
        assert_eq!(out[0][15], 0xe0);
    }
    // it leaves, and comes back as the adapter
    rig.st.borrow_mut().unplug(hub, 3);
    rig.step(20);
    let eth = rig
        .st
        .borrow_mut()
        .add(Speed::Full, FakeKind::Ecm(Box::default()));
    rig.st.borrow_mut().plug(hub, 3, eth);
    rig.step(3000);
    assert!(rig.net());
    assert_eq!(rig.keyboards(), 1);
}

/// Transaction errors on the bulk endpoints. One coming in, part way
/// through a frame: that frame is dropped (the packet comes again, and is
/// not taken as the start of one), the next comes whole. Going out: the
/// packet is sent again with the same DATA PID, the last of a frame that
/// fills its packets among them (its zero-length packet still follows).
#[test]
fn ethernet_adapter_errors() {
    let mut st = State::default();
    let hub = st.add(Speed::Full, State::hub());
    let eth = st.add(Speed::Full, FakeKind::Ecm(Box::default()));
    st.plug(hub, 3, eth);
    st.root = Some(hub);
    let mut rig = Rig::new(st);
    rig.step(3000);
    assert!(rig.net());
    rig.ecm(eth, |e| e.link(true));
    rig.step(10);

    let (a, b) = (frame(200, 1), frame(100, 2));
    rig.ecm(eth, |e| {
        e.fail_in = Some(e.ins + 1);
        e.frame(&a);
        e.frame(&b);
    });
    rig.step(20);
    assert_eq!(rig.sink.borrow().net.frames, [b]);

    let outs = [frame(200, 9), frame(128, 8), frame(60, 7)];
    rig.ecm(eth, |e| e.fail_out = (e.outs + 1, 2));
    rig.sink.borrow_mut().net.tx.extend(outs.iter().cloned());
    rig.step(50);
    assert!(rig.sink.borrow().net.tx.is_empty());
    assert_eq!(rig.ecm(eth, |e| e.sent.clone()), outs);
    // the 128-byte frame's last full packet fails once, then its ZLP
    rig.ecm(eth, |e| e.fail_out = (e.outs + 1, 1));
    rig.sink.borrow_mut().net.tx.push_back(frame(128, 6));
    rig.step(20);
    assert_eq!(rig.ecm(eth, |e| e.sent.len()), 4);
    assert_eq!(rig.ecm(eth, |e| e.sent[3].clone()), frame(128, 6));
}

/// The root port's device unplugged: what waits on its going (eth0's
/// handover, in `Keys::idle`) still runs while the port is empty.
#[test]
fn idle_while_root_port_empty() {
    let mut st = State::default();
    let eth = st.add(Speed::Full, FakeKind::Ecm(Box::default()));
    st.root = Some(eth);
    let mut rig = Rig::new(st);
    rig.step(3000);
    assert!(rig.net());
    rig.st.borrow_mut().root = None;
    rig.step(10);
    assert!(!rig.net());
    let before = rig.sink.borrow().idles;
    rig.step(10);
    assert!(rig.sink.borrow().idles > before);
}

/// An AX88772B (its MAC address in its EEPROM) on a hub, with Linux's
/// address known: reset as Linux's driver does it, given Linux's address,
/// its PHY told to negotiate; its link and the medium mode that follows;
/// frames both ways, packed and padded as the chip has them, odd lengths
/// and headers across packets among them; a bad header got past.
#[test]
fn asix_adapter() {
    use crate::asix;
    let linux = [0x28, 0xcd, 0xc1, 1, 2, 3];
    let mut st = State::default();
    let hub = st.add(Speed::Full, State::hub());
    let eth = st.add(
        Speed::Full,
        FakeKind::Asix(Box::new(FakeAsix::new(0x772b, asix::AX88772B_CHIPCODE))),
    );
    st.plug(hub, 2, eth);
    st.root = Some(hub);
    let mut rig = Rig::new(st);
    rig.sink.borrow_mut().net.linux_mac = Some(linux);
    rig.step(3000);
    assert!(rig.net());
    assert_eq!(rig.sink.borrow().net.mac, Some(ASIX_MAC));
    rig.asix(eth, |a| {
        assert_eq!(a.node, linux);
        assert_eq!(a.rx_ctl, asix::DEFAULT_RX_CTL | asix::RX_CTL_AMALL);
        assert_eq!(a.medium, Some(asix::MEDIUM_DEFAULT));
        assert!(a.writes.contains(&(asix::QCTCTRL, 0x8000, 0x8001)));
        assert!(a.writes.contains(&(asix::CMD_SW_PHY_SELECT, 1 | 0x10, 0)));
        assert_eq!(a.phy[4], 0x05e1);
        assert_eq!(a.phy[0], 0x1200);
        assert!(!a.sw_mii);
    });
    assert!(rig.sink.borrow().net.link.is_empty());
    // up at 100 Mb/s, half duplex: the medium mode says so
    rig.asix(eth, |a| {
        a.phy[5] = asix::ADVERTISE_100HALF | asix::ADVERTISE_10FULL | 1;
        a.link(true);
    });
    rig.step(200);
    assert_eq!(rig.sink.borrow().net.link, [true]);
    assert_eq!(
        rig.asix(eth, |a| a.medium),
        Some(asix::MEDIUM_DEFAULT & !asix::MEDIUM_FD)
    );

    // the second header straddles the first two packets
    let ins = vec![
        frame(58, 0),
        frame(60, 1),
        frame(61, 2),
        frame(1514, 3),
        frame(59, 4),
        frame(124, 5),
    ];
    rig.asix(eth, |a| a.frames(&ins));
    let outs = vec![
        frame(60, 9),
        frame(61, 8),
        frame(1514, 7),
        frame(124, 6),
        frame(42, 5),
    ];
    rig.sink.borrow_mut().net.tx.extend(outs.iter().cloned());
    rig.step(100);
    assert_eq!(rig.sink.borrow().net.frames, ins);
    assert!(rig.sink.borrow().net.tx.is_empty());
    assert_eq!(rig.asix(eth, |a| a.sent.clone()), outs);

    // a header that isn't one: the rest of its transfer is passed over, and
    // the next transfer's frames come through
    rig.asix(eth, |a| {
        a.rx.push_back(vec![0x3c, 0, 0x12, 0x34, 9, 9, 9, 9]);
        a.frames(&[frame(70, 6)]);
    });
    rig.step(20);
    assert_eq!(rig.sink.borrow().net.frames.len(), 7);
    assert_eq!(rig.sink.borrow().net.frames[6], frame(70, 6));

    // down: the medium mode off
    rig.asix(eth, |a| a.link(false));
    rig.step(100);
    assert_eq!(rig.sink.borrow().net.link, [true, false]);
    assert_eq!(rig.asix(eth, |a| a.medium), Some(0));

    rig.st.borrow_mut().unplug(hub, 2);
    rig.step(20);
    assert!(!rig.net());
    assert_eq!(rig.sink.borrow().net.gone, 1);
}

/// An AX88772A, Linux's address not known yet: its own address kept, every
/// frame passed; its PHY's registers put back to their defaults.
#[test]
fn asix_ax88772a_without_linux_address() {
    use crate::asix;
    let mut st = State::default();
    let eth = st.add(
        Speed::Full,
        FakeKind::Asix(Box::new(FakeAsix::new(0x772a, asix::AX88772A_CHIPCODE))),
    );
    st.root = Some(eth);
    let mut rig = Rig::new(st);
    rig.step(3000);
    assert!(rig.net());
    rig.asix(eth, |a| {
        assert_eq!(a.node, ASIX_MAC);
        assert_eq!(
            a.rx_ctl,
            asix::DEFAULT_RX_CTL | asix::RX_CTL_AMALL | asix::RX_CTL_PRO
        );
        assert_eq!(a.phy[0x14], 0x442c);
        // the ones already right weren't written
        let mii: Vec<u16> = a
            .writes
            .iter()
            .filter(|w| w.0 == asix::CMD_WRITE_MII_REG)
            .map(|w| w.2)
            .collect();
        assert_eq!(mii, [0x14, 4, 0]);
    });
}
