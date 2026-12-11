//! The host against simulated devices: hubs, keyboards, mice and pads that answer the
//! requests as real ones do, plugged and unplugged while it runs.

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
    /// Stalls everything.
    Broken,
}

/// The pad's configuration: one HID interface (no boot protocol) with
/// its report descriptor's length (hid's DRAGONRISE), and an interrupt IN endpoint.
const PAD_CONFIG: [u8; 34] = [
    9, 2, 34, 0, 1, 1, 0, 0x80, 50, //
    9, 4, 0, 0, 1, 3, 0, 0, 0, //
    9, 0x21, 0x11, 1, 0, 1, 0x22, 101, 0, //
    7, 5, 0x81, 3, 8, 0, 10,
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
        let r = match (rt, rq, s.value >> 8) {
            (0x80, 6, 1) => {
                let class = if is_hub { 9 } else { 0 };
                Ok(vec![
                    18, 1, 0, 2, class, 0, 0, mps0, 0x34, 0x12, 0x78, 0x56, 0, 1, 0, 0, 0, 1,
                ])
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
}

#[derive(Default)]
struct Sink {
    reports: Vec<(u8, [u8; 8])>,
    moves: Vec<(u8, crate::hid::Motion)>,
    hellos: Vec<(u8, crate::hid::PadCaps)>,
    pads: Vec<(u8, crate::hid::PadState)>,
    gone: Vec<u8>,
    leds: u8,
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
    fn leds(&mut self) -> u8 {
        self.borrow().leds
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
}
