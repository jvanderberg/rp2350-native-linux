//! A small USB host: what the board needs to take keyboards and mice on its USB
//! port while Linux runs (the port is then not the console).
//!
//! - **Devices.** Hubs, and keyboards and mice through their boot
//!   interfaces (HID class, boot subclass, keyboard or mouse protocol).
//!   Keyboards in boot protocol: 8-byte reports, whatever their report
//!   descriptor says. Mice in report protocol, read as their report
//!   descriptor says (`hid`: buttons, X, Y, the wheel), or in boot protocol
//!   if it makes no sense. A device with both (a wireless receiver) has a
//!   pipe for each. Joysticks and gamepads: a HID interface without boot
//!   protocol whose report descriptor has a Joystick, Gamepad or
//!   Multi-axis Controller collection (`hid::parse_pad`: axes, hat or
//!   D-pad, buttons). One Ethernet adapter: one with a CDC-ECM
//!   configuration (`desc::parse_ecm`), or an ASIX AX88772, AX88772A or
//!   AX88772B (`asix`, with ASIX's own protocol); its frames streamed
//!   packet by packet over its bulk endpoints, its link from its interrupt
//!   endpoint. Other devices get an address and are left alone.
//! - **Hubs.** Any number, nested: ports powered, connections and
//!   disconnections from the hub's status-change endpoint and from reading
//!   every port's status now and then (the RP2350's controller has been
//!   seen to miss the endpoint's reports), a port reset
//!   before each device on it is enumerated. A low-speed device behind a
//!   full-speed hub is reached with PRE packets (`Target::preamble`).
//! - **The bus** (`Bus`) is the stub's: control transfers on endpoint 0 and
//!   interrupt IN pipes the controller polls by itself (boot/src/usb_host.rs
//!   on the RP2350). `Host::run` is an async loop polled from core 1's loop
//!   like the radio's driver.
//! - **Keys** (`Keys`) go to Linux as the reports themselves, per keyboard
//!   or mouse (linux/drivers/rp2350/rp2350-kbd.c turns them into key and
//!   pointer events), and a pad's as its state, axes scaled to one range
//!   (`hid::PadState`), after what it has (`hid::PadCaps`); Linux sends
//!   back the LEDs, which go to every keyboard.

#![no_std]

#[cfg(test)]
extern crate std;

pub mod asix;
pub mod desc;
pub mod hid;
pub mod host;

pub use host::{Host, Keys};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Speed {
    Low,
    Full,
}

/// A device's endpoint 0, as the bus needs it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Target {
    pub addr: u8,
    /// Endpoint 0's packet size.
    pub mps0: u8,
    pub speed: Speed,
    /// A low-speed device behind a full-speed hub: its packets need a PRE.
    pub preamble: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error {
    /// The device stalled the request.
    Stall,
    /// No answer in time, or the transfer failed on the wire.
    Timeout,
    /// The device went away (the root port is empty).
    Gone,
    /// What came back made no sense.
    Protocol,
}

/// A SETUP packet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Setup {
    pub request_type: u8,
    pub request: u8,
    pub value: u16,
    pub index: u16,
    pub length: u16,
}

impl Setup {
    pub fn bytes(&self) -> [u8; 8] {
        let [v0, v1] = self.value.to_le_bytes();
        let [i0, i1] = self.index.to_le_bytes();
        let [l0, l1] = self.length.to_le_bytes();
        [self.request_type, self.request, v0, v1, i0, i1, l0, l1]
    }
    pub fn from_bytes(b: &[u8; 8]) -> Setup {
        Setup {
            request_type: b[0],
            request: b[1],
            value: u16::from_le_bytes([b[2], b[3]]),
            index: u16::from_le_bytes([b[4], b[5]]),
            length: u16::from_le_bytes([b[6], b[7]]),
        }
    }
}

/// What the host needs from the controller.
#[allow(async_fn_in_trait)]
pub trait Bus {
    /// What is on the root port: None if nothing.
    fn root(&mut self) -> Option<Speed>;
    /// Resets the device on the root port (USB 2.0 7.1.7.5), leaving it
    /// at address 0; its speed after.
    async fn reset_root(&mut self) -> Option<Speed>;
    /// A control transfer with an IN data stage (or none, for an empty
    /// `buf`); the bytes received.
    async fn control_in(&mut self, t: Target, s: Setup, buf: &mut [u8]) -> Result<usize, Error>;
    /// A control transfer with an OUT data stage (or none).
    async fn control_out(&mut self, t: Target, s: Setup, data: &[u8]) -> Result<(), Error>;
    async fn delay_ms(&mut self, ms: u32);
    /// How many interrupt pipes there are (numbered 1 to this).
    fn pipes(&self) -> u8;
    /// Start polling IN endpoint `ep` of `t` every `interval_ms` into pipe
    /// `pipe`, `mps` bytes at most a packet.
    fn pipe_open(&mut self, pipe: u8, t: Target, ep: u8, mps: u16, interval_ms: u8);
    fn pipe_close(&mut self, pipe: u8);
    /// A packet pipe `pipe` has received since the last call, into `buf`;
    /// polling goes on.
    fn pipe_take(&mut self, pipe: u8, buf: &mut [u8]) -> Option<usize>;
    /// One IN token to bulk endpoint `ep` of `t`, expecting DATA1 if
    /// `data1`: the packet's length (into `buf`), or None if the device
    /// NAKed (it has nothing now; nothing is lost, and the toggle stays).
    async fn bulk_in(
        &mut self,
        t: Target,
        ep: u8,
        data1: bool,
        buf: &mut [u8],
    ) -> Result<Option<usize>, Error>;
    /// One packet to bulk OUT endpoint `ep` of `t` (`data` at most the
    /// endpoint's packet size; empty: a zero-length packet), DATA1 if
    /// `data1`. A NAK is retried, for a while.
    async fn bulk_out(&mut self, t: Target, ep: u8, data1: bool, data: &[u8]) -> Result<(), Error>;
}
