//! Enumeration, hubs, keyboards, mice, pads and a USB Ethernet adapter (see
//! the crate docs).
//!
//! Devices are enumerated one at a time, so only one is ever at address 0:
//! the root port's, or a hub port's right after its reset. A device that
//! fails part way keeps its place (and its hub port is disabled if it never
//! got an address), so a broken device doesn't stop the others.

use crate::asix;
use crate::desc::{self, Function, Iface, IntIn};
use crate::hid;
use crate::{Bus, Error, Speed, Target};

/// Devices at once (hubs included).
pub const MAX_DEVICES: usize = 8;
/// Joysticks and gamepads at once (their layouts are big, and core 1's
/// stack small).
pub const MAX_PADS: usize = 4;
/// How many times a request that timed out is sent again.
const TRIES: usize = 3;
/// Every this many passes of `serve` (each at least a millisecond apart)
/// every hub port's status is read, change or no change on the hub's
/// pipe: on the board the RP2350's controller has been seen to get none
/// of a hub's change reports, so without this a device plugged in after
/// boot was never seen.
const PORT_POLL_PASSES: u16 = 250;
/// At most this many bulk packets each way per pass of `serve` for the
/// Ethernet adapter (a full frame is 24): core 1 has other work.
const NET_PACKETS: usize = 32;
/// The longest frame taken from the adapter (no FCS, a VLAN tag allowed).
const NET_FRAME_MAX: usize = 1518;
/// The shortest (a header).
const NET_FRAME_MIN: usize = 14;

/// `$e` (a future of a Result) up to `TRIES` times while it times out.
macro_rules! retry {
    ($e:expr) => {{
        let mut r = Err(Error::Timeout);
        for _ in 0..TRIES {
            r = $e.await;
            if r != Err(Error::Timeout) {
                break;
            }
        }
        r
    }};
}

/// What a device is, for a list of them (`Keys::device`): from its device
/// descriptor and its first configuration.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct DevInfo {
    pub addr: u8,
    pub vendor: u16,
    pub product: u16,
    /// The device's class, subclass and protocol (0: each interface says).
    pub class: [u8; 3],
    pub configs: u8,
    pub low_speed: bool,
    /// Its first configuration's interfaces (alternate setting 0): how
    /// many, and the first `IFACES`' class, subclass and protocol.
    pub ifaces: u8,
    pub iface: [[u8; 3]; desc::IFACES],
}

/// Where the keys (and the mice's reports) go.
pub trait Keys {
    /// A boot report (modifiers, reserved, six key codes) from keyboard `kbd`.
    fn report(&mut self, kbd: u8, report: &[u8; 8]);
    /// A report from mouse `id`: its buttons, its motion right and down
    /// and its wheel (0 if the mouse doesn't report one).
    fn mouse(&mut self, id: u8, m: &hid::Motion);
    /// Device `id` is a joystick or gamepad: what it has. Before any of
    /// its `pad` reports.
    fn pad_hello(&mut self, id: u8, caps: &hid::PadCaps);
    /// A report from pad `id` (every one it sends: the same state again
    /// is for the implementation to drop).
    fn pad(&mut self, id: u8, s: &hid::PadState);
    /// Device `id` went away (its keys and buttons are all up now).
    fn gone(&mut self, id: u8);
    /// Called on every pass over the pipes (what was held back can go).
    fn idle(&mut self) {}
    /// Device slot `slot` (0..MAX_DEVICES) holds this device now, or (None)
    /// nothing: every device enumerated, whatever it is, for a list of them.
    fn device(&mut self, _slot: usize, _info: Option<&DevInfo>) {}
    /// Something was plugged in on port `port` of the hub at `hub`: its
    /// port status after the reset, and how far it got (`Outcome`).
    fn port(&mut self, _hub: u8, _port: u8, _status: u16, _outcome: u8) {}
    /// The LEDs as Linux wants them: bit 0 Num Lock, 1 Caps Lock, 2 Scroll
    /// Lock, 3 Compose, 4 Kana (the boot output report).
    fn leds(&mut self) -> u8;
    /// A USB Ethernet adapter is up: its MAC address. Its link is down
    /// until `net_link` says otherwise.
    fn net_up(&mut self, _mac: [u8; 6]) {}
    /// The adapter's link (its cable) went up or down.
    fn net_link(&mut self, _up: bool) {}
    /// The adapter went away.
    fn net_gone(&mut self) {}
    /// The MAC address Linux's eth0 has, if it is known: an adapter that
    /// can take it does (else it passes every frame).
    fn net_mac(&mut self) -> Option<[u8; 6]> {
        None
    }
    /// Whether a frame can be taken now (asked before each; no: the adapter
    /// keeps it).
    fn net_rx_room(&mut self) -> bool {
        false
    }
    /// Bytes of the frame coming in, at byte `off` of it; false: the frame
    /// is not wanted (the rest of it is thrown away).
    fn net_rx(&mut self, _off: usize, _data: &[u8]) -> bool {
        false
    }
    /// The frame coming in is whole: `len` bytes.
    fn net_rx_done(&mut self, _len: usize) {}
    /// The frame to send: its length, and its bytes from `off` copied into
    /// `buf` (how many); None: nothing to send.
    fn net_tx(&mut self, _off: usize, _buf: &mut [u8]) -> Option<(usize, usize)> {
        None
    }
    /// The frame being sent is done with (sent, or dropped).
    fn net_tx_done(&mut self) {}
}

/// `Keys::port`'s outcome: 0 attached; `NOT_ENABLED` the hub didn't enable
/// the port after its reset; else the step of `attach` it failed at (low
/// nibble: 1 the first 8 bytes of its device descriptor, 2 its address, 3
/// its device descriptor, 4 its configuration's first 9 bytes, 5 its
/// configuration, 6 parsing that, 7 setting it, 8 setting up what it is, 9
/// reading its other configurations for a CDC-ECM one, 10 telling a Realtek
/// adapter in its driver-CD mode to be an adapter)
/// and the error (high nibble: 1 stall, 2 timeout, 3 gone, 4 protocol).
pub mod outcome {
    pub const NOT_ENABLED: u8 = 0xff;
    /// Nothing there (looked at on a change, or on a new hub's first look).
    pub const EMPTY: u8 = 0xfe;
    /// A new hub (port 0), its number of ports in place of the status.
    pub const HUB: u8 = 0xfd;
}

fn error_code(e: Error) -> u8 {
    match e {
        Error::Stall => 1,
        Error::Timeout => 2,
        Error::Gone => 3,
        Error::Protocol => 4,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// `scan`: its ports not looked at yet (`serve` does, once).
    Hub {
        ports: u8,
        scan: bool,
    },
    /// A keyboard (`kbd`: its interface and the LEDs it shows), a mouse
    /// (`mouse`: its pipe, and its reports' layout in report protocol;
    /// None: boot protocol), a joystick or gamepad (`pad`: its pipe; its
    /// layout is `Host::pads`' for its slot), or several.
    Hid {
        kbd: Option<(u8, u8)>,
        mouse: Option<(u8, Option<hid::Mouse>)>,
        pad: Option<u8>,
    },
    /// The Ethernet adapter (`Host::net`).
    Net,
    Other,
}

#[derive(Clone, Copy, Debug)]
struct Device {
    t: Target,
    /// The hub it is on (an index into `devs`), and the port; None: the root.
    parent: Option<(usize, u8)>,
    kind: Kind,
    /// Its interrupt pipe, if it has one open: a hub's, or a keyboard's.
    pipe: Option<u8>,
}

pub struct Host {
    devs: [Option<Device>; MAX_DEVICES],
    /// Each pad's report layout, with its slot in `devs` (apart: it is
    /// big, and `Device`s are copied about).
    pads: [Option<(usize, hid::Pad)>; MAX_PADS],
    net: Option<net::Net>,
    /// How far the last `attach` got (`outcome`).
    step: u8,
    root: Speed,
    /// Passes of `serve` since the hub ports were last read.
    passes: u16,
}

impl Default for Host {
    fn default() -> Self {
        Self::new()
    }
}

impl Host {
    pub const fn new() -> Host {
        Host {
            devs: [None; MAX_DEVICES],
            pads: [None; MAX_PADS],
            net: None,
            step: 0,
            root: Speed::Full,
            passes: 0,
        }
    }

    /// Keyboards attached now.
    pub fn keyboards(&self) -> usize {
        self.devs
            .iter()
            .flatten()
            .filter(|d| matches!(d.kind, Kind::Hid { kbd: Some(_), .. }))
            .count()
    }

    /// Mice attached now.
    pub fn mice(&self) -> usize {
        self.devs
            .iter()
            .flatten()
            .filter(|d| matches!(d.kind, Kind::Hid { mouse: Some(_), .. }))
            .count()
    }

    /// Joysticks and gamepads attached now.
    pub fn pads(&self) -> usize {
        self.devs
            .iter()
            .flatten()
            .filter(|d| matches!(d.kind, Kind::Hid { pad: Some(_), .. }))
            .count()
    }

    /// Runs for ever: waits for a device on the root port, enumerates it
    /// (and, through hubs, what is behind it), then serves the pipes until
    /// the port is empty again.
    pub async fn run<B: Bus, K: Keys>(&mut self, bus: &mut B, keys: &mut K) -> ! {
        loop {
            while bus.root().is_none() {
                // what waits on a device's going (eth0's handover) goes on
                keys.idle();
                bus.delay_ms(10).await;
            }
            // the connection settles (USB 2.0 7.1.7.3: 100 ms), then a reset
            bus.delay_ms(100).await;
            let Some(speed) = bus.reset_root().await else {
                continue;
            };
            self.root = speed;
            let _ = self.attach(bus, keys, None, speed).await;
            while bus.root().is_some() {
                self.serve(bus, keys).await;
                bus.delay_ms(1).await;
            }
            for i in 0..MAX_DEVICES {
                if self.devs[i].is_some() {
                    self.remove(bus, keys, i);
                }
            }
        }
    }

    /// One pass over the pipes, and the LEDs.
    pub async fn serve<B: Bus, K: Keys>(&mut self, bus: &mut B, keys: &mut K) {
        // A new hub's ports, each once, whatever their change bits say: a
        // hub that kept its ports powered (a powered hub through a warm
        // reboot) may report a keyboard already on a port as connected but
        // never as a change, as Linux's hub_activate allows for.
        for i in 0..MAX_DEVICES {
            let Some(Device {
                kind: Kind::Hub { ports, scan: true },
                ..
            }) = self.devs[i]
            else {
                continue;
            };
            self.set_kind(i, Kind::Hub { ports, scan: false });
            if let Some(h) = self.devs[i] {
                keys.port(h.t.addr, 0, u16::from(ports), outcome::HUB);
            }
            for port in 1..=ports {
                self.port_changed(bus, keys, i, port, true).await;
            }
        }
        // every hub's ports, now and then, for the changes its pipe didn't
        // report (`PORT_POLL_PASSES`)
        self.passes += 1;
        if self.passes >= PORT_POLL_PASSES {
            self.passes = 0;
            for i in 0..MAX_DEVICES {
                let Some(Device {
                    kind: Kind::Hub { ports, .. },
                    ..
                }) = self.devs[i]
                else {
                    continue;
                };
                for port in 1..=ports {
                    self.port_changed(bus, keys, i, port, false).await;
                }
            }
        }
        for i in 0..MAX_DEVICES {
            let Some(d) = self.devs[i] else { continue };
            let mut buf = [0u8; 64];
            if let Kind::Hid {
                mouse: Some((pipe, layout)),
                ..
            } = d.kind
                && let Some(n) = bus.pipe_take(pipe, &mut buf)
                && let Some(m) = match layout {
                    Some(l) => l.read(&buf[..n]),
                    None => hid::boot(&buf[..n]),
                }
            {
                keys.mouse(kbd_id(i), &m);
            }
            if let Kind::Hid {
                pad: Some(pipe), ..
            } = d.kind
                && let Some((_, layout)) = self.pads.iter().flatten().find(|p| p.0 == i)
                && let Some(n) = bus.pipe_take(pipe, &mut buf)
                && let Some(s) = layout.read(&buf[..n])
            {
                keys.pad(kbd_id(i), &s);
            }
            let Some(pipe) = d.pipe else { continue };
            let Some(n) = bus.pipe_take(pipe, &mut buf) else {
                continue;
            };
            match d.kind {
                Kind::Hid { .. } => {
                    let mut r = [0u8; 8];
                    r[..n.min(8)].copy_from_slice(&buf[..n.min(8)]);
                    keys.report(kbd_id(i), &r);
                }
                Kind::Hub { ports, .. } => {
                    let bits = u16::from_le_bytes([buf[0], if n > 1 { buf[1] } else { 0 }]);
                    if bits & 1 != 0 {
                        for f in [desc::C_HUB_LOCAL_POWER, desc::C_HUB_OVER_CURRENT] {
                            let _ = bus.control_out(d.t, desc::clear_hub_feature(f), &[]).await;
                        }
                    }
                    for port in 1..=ports.min(15) {
                        if bits & 1 << port != 0 {
                            self.port_changed(bus, keys, i, port, false).await;
                        }
                    }
                }
                Kind::Net | Kind::Other => {}
            }
        }
        self.serve_net(bus, keys).await;
        keys.idle();
        let want = keys.leds();
        for i in 0..MAX_DEVICES {
            let Some(d) = self.devs[i] else { continue };
            if let Kind::Hid {
                kbd: Some((iface, leds)),
                mouse,
                pad,
            } = d.kind
                && leds != want
            {
                // a keyboard without LEDs may refuse; it isn't asked again
                let _ = bus.control_out(d.t, desc::set_leds(iface), &[want]).await;
                self.set_kind(
                    i,
                    Kind::Hid {
                        kbd: Some((iface, want)),
                        mouse,
                        pad,
                    },
                );
            }
        }
    }

    /// Enumerates the device at address 0, on `parent`'s port (or the root).
    async fn attach<B: Bus, K: Keys>(
        &mut self,
        bus: &mut B,
        keys: &mut K,
        parent: Option<(usize, u8)>,
        speed: Speed,
    ) -> Result<(), Error> {
        let Some(slot) = self.devs.iter().position(|d| d.is_none()) else {
            return Err(Error::Protocol);
        };
        let preamble = speed == Speed::Low && self.root == Speed::Full && parent.is_some();
        let mut t = Target {
            addr: 0,
            mps0: 8,
            speed,
            preamble,
        };
        // the first 8 bytes tell endpoint 0's packet size
        self.step = 1;
        let mut dd = [0u8; 18];
        retry!(bus_in(
            bus,
            t,
            desc::get_descriptor(desc::DT_DEVICE, 0, 8),
            &mut dd[..8]
        ))?;
        t.mps0 = match dd[7] {
            8 | 16 | 32 | 64 => dd[7],
            _ => return Err(Error::Protocol),
        };
        let addr = self.free_address();
        self.step = 2;
        retry!(bus_out(bus, t, desc::set_address(addr), &[]))?;
        // the device takes the address (USB 2.0 9.2.6.3: 2 ms)
        bus.delay_ms(10).await;
        t.addr = addr;
        // from here the device has an address: it keeps its place even if
        // what follows fails
        self.devs[slot] = Some(Device {
            t,
            parent,
            kind: Kind::Other,
            pipe: None,
        });
        self.step = 3;
        let n = retry!(bus_in(
            bus,
            t,
            desc::get_descriptor(desc::DT_DEVICE, 0, 18),
            &mut dd
        ))?;
        if n < 18 {
            return Err(Error::Protocol);
        }
        // in the list already, with its interfaces once they are read: a
        // device that fails from here shows what it is
        let mut info = DevInfo {
            addr,
            vendor: u16::from_le_bytes([dd[8], dd[9]]),
            product: u16::from_le_bytes([dd[10], dd[11]]),
            class: [dd[4], dd[5], dd[6]],
            configs: dd[17],
            low_speed: speed == Speed::Low,
            ..DevInfo::default()
        };
        keys.device(slot, Some(&info));
        // also a report descriptor's, as much as fits (what is cut off is
        // lost, `hid::walk`: a pad's report is the first in most)
        let mut cfg = [0u8; 256];
        self.step = 4;
        retry!(bus_in(
            bus,
            t,
            desc::get_descriptor(desc::DT_CONFIG, 0, 9),
            &mut cfg[..9]
        ))?;
        let total = usize::from(u16::from_le_bytes([cfg[2], cfg[3]])).clamp(9, cfg.len());
        self.step = 5;
        let n = retry!(bus_in(
            bus,
            t,
            desc::get_descriptor(desc::DT_CONFIG, 0, total as u16),
            &mut cfg[..total]
        ))?;
        (info.ifaces, info.iface) = desc::interfaces(&cfg[..n]);
        keys.device(slot, Some(&info));
        self.step = 6;
        let Some((value, function)) = desc::parse_config(&cfg[..n]) else {
            return Err(Error::Protocol);
        };
        if function == Function::None {
            // an Ethernet adapter: a Realtek one still a CD of drivers, an
            // ASIX one with its own protocol, or one with a CDC-ECM
            // configuration
            if net::realtek_cd(info.vendor, info.product, info.iface[0])
                && let Some(b) = desc::parse_bulk(&cfg[..n])
            {
                return self.realtek_switch(bus, slot, value, b).await;
            }
            if let Some(eeprom_mac) = asix::known(info.vendor, info.product)
                && let Some(b) = desc::parse_bulk(&cfg[..n])
            {
                return self.asix_up(bus, keys, slot, value, b, eeprom_mac).await;
            }
            self.step = 9;
            for index in 0..info.configs {
                let n = if index == 0 {
                    n
                } else {
                    retry!(bus_in(
                        bus,
                        t,
                        desc::get_descriptor(desc::DT_CONFIG, index, 9),
                        &mut cfg[..9]
                    ))?;
                    let total =
                        usize::from(u16::from_le_bytes([cfg[2], cfg[3]])).clamp(9, cfg.len());
                    retry!(bus_in(
                        bus,
                        t,
                        desc::get_descriptor(desc::DT_CONFIG, index, total as u16),
                        &mut cfg[..total]
                    ))?
                };
                if let Some((value, e)) = desc::parse_ecm(&cfg[..n]) {
                    return self.ecm_up(bus, keys, slot, value, e).await;
                }
            }
            return Ok(());
        }
        self.step = 7;
        retry!(bus_out(bus, t, desc::set_configuration(value), &[]))?;
        self.step = 8;
        match function {
            Function::Hub(ep) => self.hub_up(bus, slot, ep).await,
            Function::Hid { kbd, mouse, others } => {
                // A mouse stays in report protocol if its report descriptor
                // says where its X and Y are (the wheel too, which many
                // leave out of the boot report); else boot protocol. The
                // descriptor goes in `cfg`, as much as fits.
                let mut layout = None;
                if let Some(m) = mouse
                    && m.report_len > 0
                {
                    let len = usize::from(m.report_len).min(cfg.len());
                    if let Ok(n) = retry!(bus_in(
                        bus,
                        t,
                        desc::report_descriptor(m.iface, len as u16),
                        &mut cfg[..len]
                    )) {
                        layout = hid::parse(&cfg[..n]);
                    }
                }
                // some devices refuse these; boot protocol is a keyboard's
                // default anyway (a mouse that refuses may send its own
                // reports, which most lay out as the boot one)
                if let Some(k) = kbd {
                    let _ = bus
                        .control_out(t, desc::set_protocol(k.iface, 0), &[])
                        .await;
                    let _ = bus.control_out(t, desc::set_idle(k.iface), &[]).await;
                }
                if let Some(m) = mouse {
                    let protocol = if layout.is_some() { 1 } else { 0 };
                    let _ = bus
                        .control_out(t, desc::set_protocol(m.iface, protocol), &[])
                        .await;
                    let _ = bus.control_out(t, desc::set_idle(m.iface), &[]).await;
                }
                let kbd = match kbd {
                    Some(Iface { iface, ep, .. }) => {
                        let leds = keys.leds();
                        let _ = bus.control_out(t, desc::set_leds(iface), &[leds]).await;
                        self.devs[slot].as_mut().ok_or(Error::Protocol)?.pipe =
                            self.open(bus, t, ep);
                        Some((iface, leds))
                    }
                    None => None,
                };
                let mouse = mouse
                    .and_then(|m| self.open(bus, t, m.ep))
                    .map(|p| (p, layout));
                self.set_kind(
                    slot,
                    Kind::Hid {
                        kbd,
                        mouse,
                        pad: None,
                    },
                );
                // the first other interface whose report descriptor is a
                // joystick's or gamepad's (no boot protocol, nothing to set)
                for o in others.iter().flatten() {
                    let Some(free) = self.pads.iter().position(Option::is_none) else {
                        break;
                    };
                    let len = usize::from(o.report_len).min(cfg.len());
                    if len == 0 {
                        continue;
                    }
                    let Ok(n) = retry!(bus_in(
                        bus,
                        t,
                        desc::report_descriptor(o.iface, len as u16),
                        &mut cfg[..len]
                    )) else {
                        continue;
                    };
                    let Some(layout) = hid::parse_pad(&cfg[..n]) else {
                        continue;
                    };
                    // a report longer than a packet comes in pieces, and
                    // each is read as a report: not taken (no such pad
                    // has been seen; low-speed ones send 8 bytes at most)
                    if layout.len > o.ep.mps.min(64) {
                        continue;
                    }
                    let Some(pipe) = self.open(bus, t, o.ep) else {
                        break;
                    };
                    self.pads[free] = Some((slot, layout));
                    let (vendor, product) = (
                        u16::from_le_bytes([dd[8], dd[9]]),
                        u16::from_le_bytes([dd[10], dd[11]]),
                    );
                    keys.pad_hello(kbd_id(slot), &layout.caps(vendor, product));
                    self.set_kind(
                        slot,
                        Kind::Hid {
                            kbd,
                            mouse,
                            pad: Some(pipe),
                        },
                    );
                    break;
                }
                Ok(())
            }
            Function::None => Ok(()),
        }
    }

    /// A hub: its ports powered, and its status-change pipe opened.
    async fn hub_up<B: Bus>(&mut self, bus: &mut B, slot: usize, ep: IntIn) -> Result<(), Error> {
        let Some(d) = self.devs[slot] else {
            return Err(Error::Protocol);
        };
        let mut hd = [0u8; 9];
        let n = retry!(bus_in(bus, d.t, desc::hub_descriptor(9), &mut hd))?;
        if n < 7 {
            return Err(Error::Protocol);
        }
        let ports = hd[2].min(15);
        for p in 1..=ports {
            retry!(bus_out(
                bus,
                d.t,
                desc::set_port_feature(p, desc::PORT_POWER),
                &[]
            ))?;
        }
        // bPwrOn2PwrGood (2 ms units), and at least the 100 ms a connection takes
        bus.delay_ms((u32::from(hd[5]) * 2).max(100)).await;
        self.set_kind(slot, Kind::Hub { ports, scan: true });
        self.devs[slot].as_mut().ok_or(Error::Protocol)?.pipe = self.open(bus, d.t, ep);
        Ok(())
    }

    /// A hub port's status changed (`scan`: or the hub is new, and whatever
    /// is on the port is taken as just connected).
    async fn port_changed<B: Bus, K: Keys>(
        &mut self,
        bus: &mut B,
        keys: &mut K,
        hub: usize,
        port: u8,
        scan: bool,
    ) {
        let Some(h) = self.devs[hub] else { return };
        let Ok((status, change)) = port_status(bus, h.t, port).await else {
            return;
        };
        for bit in 0..5u16 {
            if change & desc::PC_BITS & 1 << bit != 0 {
                let _ = bus
                    .control_out(
                        h.t,
                        desc::clear_port_feature(port, desc::C_PORT_CONNECTION + bit),
                        &[],
                    )
                    .await;
            }
        }
        if change & desc::PC_CONNECTION == 0 && !scan {
            return;
        }
        if let Some(i) = self.on_port(hub, port) {
            self.remove(bus, keys, i);
        }
        if status & desc::PS_CONNECTION == 0 {
            keys.port(h.t.addr, port, status, outcome::EMPTY);
            return;
        }
        bus.delay_ms(100).await;
        let Some(speed) = self.reset_port(bus, h.t, port).await else {
            let status = port_status(bus, h.t, port).await.map_or(0, |s| s.0);
            keys.port(h.t.addr, port, status, outcome::NOT_ENABLED);
            return;
        };
        let r = self.attach(bus, keys, Some((hub, port)), speed).await;
        let status = port_status(bus, h.t, port).await.map_or(0, |s| s.0);
        keys.port(
            h.t.addr,
            port,
            status,
            r.map_or_else(|e| self.step | error_code(e) << 4, |_| 0),
        );
        if r.is_err() && self.on_port(hub, port).is_none() {
            // never got an address: off, so it isn't at address 0 with the next one
            let _ = bus
                .control_out(h.t, desc::clear_port_feature(port, desc::PORT_ENABLE), &[])
                .await;
        }
    }

    /// Resets a hub port; the speed of what is on it, once it is enabled.
    async fn reset_port<B: Bus>(&mut self, bus: &mut B, hub: Target, port: u8) -> Option<Speed> {
        bus_out(
            bus,
            hub,
            desc::set_port_feature(port, desc::PORT_RESET),
            &[],
        )
        .await
        .ok()?;
        let mut status = 0;
        for _ in 0..50 {
            bus.delay_ms(10).await;
            let (s, c) = port_status(bus, hub, port).await.ok()?;
            status = s;
            if c & desc::PC_RESET != 0 {
                let _ = bus
                    .control_out(
                        hub,
                        desc::clear_port_feature(port, desc::C_PORT_CONNECTION + 4),
                        &[],
                    )
                    .await;
                break;
            }
        }
        if status & desc::PS_ENABLE == 0 {
            return None;
        }
        // reset recovery (USB 2.0 7.1.7.5: 10 ms)
        bus.delay_ms(10).await;
        Some(if status & desc::PS_LOW_SPEED != 0 {
            Speed::Low
        } else {
            Speed::Full
        })
    }

    fn set_kind(&mut self, slot: usize, kind: Kind) {
        if let Some(d) = self.devs[slot].as_mut() {
            d.kind = kind;
        }
    }

    /// Opens a free pipe on `t`'s endpoint `ep`; which (None: none free).
    /// The caller records it in the device before opening another.
    fn open<B: Bus>(&self, bus: &mut B, t: Target, ep: IntIn) -> Option<u8> {
        let used = |p: u8| {
            self.net.is_some_and(|n| n.pipe == Some(p))
                || self.devs.iter().flatten().any(|d| {
                    d.pipe == Some(p)
                        || matches!(d.kind, Kind::Hid { mouse: Some((m, _)), .. } if m == p)
                        || matches!(d.kind, Kind::Hid { pad: Some(m), .. } if m == p)
                })
        };
        let pipe = (1..=bus.pipes()).find(|&p| !used(p))?;
        // full speed: bInterval in frames (ms); low speed: at least 10 ms
        let ms = match t.speed {
            Speed::Low => ep.interval.max(10),
            Speed::Full => ep.interval.max(1),
        };
        bus.pipe_open(pipe, t, ep.ep, ep.mps.min(64), ms);
        Some(pipe)
    }

    fn on_port(&self, hub: usize, port: u8) -> Option<usize> {
        self.devs
            .iter()
            .position(|d| d.is_some_and(|d| d.parent == Some((hub, port))))
    }

    /// Forgets device `i` and everything behind it.
    fn remove<B: Bus, K: Keys>(&mut self, bus: &mut B, keys: &mut K, i: usize) {
        // children first, deepest first: a stack of indices
        let mut stack = [0usize; MAX_DEVICES];
        let mut n = 1;
        stack[0] = i;
        let mut order = [0usize; MAX_DEVICES];
        let mut m = 0;
        while n > 0 {
            n -= 1;
            let cur = stack[n];
            order[m] = cur;
            m += 1;
            for (j, d) in self.devs.iter().enumerate() {
                if d.is_some_and(|d| d.parent.is_some_and(|(h, _)| h == cur)) && n < MAX_DEVICES {
                    stack[n] = j;
                    n += 1;
                }
            }
        }
        for &j in order[..m].iter().rev() {
            let Some(d) = self.devs[j].take() else {
                continue;
            };
            keys.device(j, None);
            if let Some(p) = d.pipe {
                bus.pipe_close(p);
            }
            for p in self.pads.iter_mut() {
                if p.is_some_and(|p| p.0 == j) {
                    *p = None;
                }
            }
            if let Some(n) = self.net
                && n.slot == j
            {
                if let Some(p) = n.pipe {
                    bus.pipe_close(p);
                }
                self.net = None;
                keys.net_gone();
            }
            if let Kind::Hid { mouse, pad, .. } = d.kind {
                if let Some((p, _)) = mouse {
                    bus.pipe_close(p);
                }
                if let Some(p) = pad {
                    bus.pipe_close(p);
                }
                keys.gone(kbd_id(j));
            }
        }
    }

    fn free_address(&self) -> u8 {
        (1..=127u8)
            .find(|&a| !self.devs.iter().flatten().any(|d| d.t.addr == a))
            .unwrap_or(127)
    }
}

/// A keyboard's (or mouse's) number for Linux: its slot, from 1.
fn kbd_id(slot: usize) -> u8 {
    slot as u8 + 1
}

async fn bus_in<B: Bus>(
    bus: &mut B,
    t: Target,
    s: crate::Setup,
    buf: &mut [u8],
) -> Result<usize, Error> {
    bus.control_in(t, s, buf).await
}

async fn bus_out<B: Bus>(
    bus: &mut B,
    t: Target,
    s: crate::Setup,
    data: &[u8],
) -> Result<(), Error> {
    bus.control_out(t, s, data).await
}

async fn port_status<B: Bus>(bus: &mut B, hub: Target, port: u8) -> Result<(u16, u16), Error> {
    let mut b = [0u8; 4];
    let n = bus.control_in(hub, desc::port_status(port), &mut b).await?;
    if n < 4 {
        return Err(Error::Protocol);
    }
    Ok((
        u16::from_le_bytes([b[0], b[1]]),
        u16::from_le_bytes([b[2], b[3]]),
    ))
}

mod net;

#[cfg(test)]
mod tests;
