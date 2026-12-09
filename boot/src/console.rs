//! Core 1's USB console: CDC-ACM to and from the ring console in SRAM8/9
//! (linux/drivers/rp2350/rp2350-ringcon.c). Output waits while no terminal
//! is open, keeping the newest bytes; input is taken only while the in ring
//! has room; opening the port at 1200 baud and closing it reboots into
//! BOOTSEL.

use core::ptr::{read_volatile, write_volatile};
use core::sync::atomic::{Ordering, fence};

use crate::board;
use rp235x_hal as hal;
use usb_device::class_prelude::UsbBusAllocator;
use usb_device::prelude::*;
use usbd_serial::SerialPort;

use crate::io::{rd, wr};
use crate::usb_ecm::UsbEcm;

pub const RING: usize = 0x2008_0000;
pub const MAGIC: usize = RING;
pub const OUT_SIZE_R: usize = RING + 0x04;
pub const IN_SIZE_R: usize = RING + 0x08;
const FLAGS: usize = RING + 0x0c;
pub const OUT_HEAD: usize = RING + 0x10;
pub const OUT_TAIL: usize = RING + 0x14;
const IN_HEAD: usize = RING + 0x18;
const IN_TAIL: usize = RING + 0x1c;
const IN_BUF: usize = RING + 0x100;
pub const OUT_BUF: usize = RING + 0x1000;
pub const IN_SIZE: u32 = 256;
pub const OUT_SIZE: u32 = 4096;
pub const RCON_MAGIC: u32 = 0x4e4f_4352;
/// With no terminal, the out ring keeps at least this much room.
const KEEP_FREE: u32 = 1024;
/// A terminal that takes nothing for this long is treated as gone.
const STALL_US: u32 = 500_000;
const TIMERAWL: usize = 0x400b_0028;

#[unsafe(link_section = ".text.cold.boot")]
pub fn ring_init() {
    for a in (RING..IN_BUF + IN_SIZE as usize).step_by(4) {
        wr(a, 0);
    }
    wr(OUT_SIZE_R, OUT_SIZE);
    wr(IN_SIZE_R, IN_SIZE);
    fence(Ordering::SeqCst);
    wr(MAGIC, RCON_MAGIC);
}

/// Core 0 output before Linux (drops what doesn't fit).
#[unsafe(link_section = ".text.cold.boot")]
pub fn ring_print(s: &str) {
    for &b in s.as_bytes() {
        if b == b'\n' {
            ring_putc(b'\r');
        }
        ring_putc(b);
    }
}
/// Core 0, before Linux (the setup screen): bytes as they are.
#[unsafe(link_section = ".text.cold.boot")]
pub fn ring_write(s: &[u8]) {
    for &b in s {
        ring_putc(b);
    }
}

/// Core 0, before Linux: the next byte typed on the terminal, if any.
#[unsafe(link_section = ".text.cold.boot")]
pub fn ring_getc() -> Option<u8> {
    let head = rd(IN_HEAD);
    if head == rd(IN_TAIL) {
        return None;
    }
    fence(Ordering::Acquire);
    // SAFETY: SRAM8, inside the in ring.
    let b = unsafe { read_volatile((IN_BUF + (head & (IN_SIZE - 1)) as usize) as *const u8) };
    wr(IN_HEAD, head.wrapping_add(1));
    Some(b)
}

/// Core 0, before Linux: forget what was typed, and zero the input ring so
/// passwords typed in setup do not remain in SRAM8 across boot or reboot.
#[unsafe(link_section = ".text.cold.boot")]
pub fn ring_drain_input() {
    wr(IN_HEAD, rd(IN_TAIL));
    for a in (IN_BUF..IN_BUF + IN_SIZE as usize).step_by(4) {
        wr(a, 0);
    }
}

/// Whether a terminal has the port open (DTR, as `Console::poll` last saw it).
pub fn terminal_open() -> bool {
    rd(FLAGS) & 1 != 0
}

/// Core 1, with the USB port a host (usb_host.rs): no terminal will take
/// the out ring, so what Linux writes is dropped, oldest first, keeping
/// `KEEP_FREE` bytes of room (Linux's writes wait for room) and the rest of
/// the latest output in the ring for a debugger.
pub fn ring_keep_room() {
    let (head, tail) = (rd(OUT_HEAD), rd(OUT_TAIL));
    let used = tail.wrapping_sub(head);
    if used > OUT_SIZE - KEEP_FREE {
        wr(OUT_HEAD, tail.wrapping_sub(OUT_SIZE - KEEP_FREE));
    }
}

/// Whether everything written has gone to the host (or been dropped).
pub fn out_empty() -> bool {
    rd(OUT_HEAD) == rd(OUT_TAIL)
}

#[unsafe(link_section = ".text.cold.boot")]
fn ring_putc(b: u8) {
    let tail = rd(OUT_TAIL);
    if tail.wrapping_sub(rd(OUT_HEAD)) >= OUT_SIZE {
        return;
    }
    // SAFETY: SRAM9, inside the out ring.
    unsafe { write_volatile((OUT_BUF + (tail & (OUT_SIZE - 1)) as usize) as *mut u8, b) };
    fence(Ordering::Release);
    wr(OUT_TAIL, tail.wrapping_add(1));
}

pub struct Console {
    serial: SerialPort<'static, hal::usb::UsbBus>,
    ecm: Option<UsbEcm<'static, hal::usb::UsbBus>>,
    usb: UsbDevice<'static, hal::usb::UsbBus>,
    progress: u32,
}

impl Console {
    #[inline(never)]
    #[unsafe(link_section = ".text.cold.boot")]
    pub fn new(usb_bus: &'static UsbBusAllocator<hal::usb::UsbBus>, with_ecm: bool) -> Self {
        let serial = SerialPort::new(usb_bus);
        let ecm = with_ecm.then(|| UsbEcm::new(usb_bus));
        let (pid, product) = if with_ecm {
            (0x000b, "native Linux console + Ethernet")
        } else {
            (0x000a, "native Linux console")
        };
        let builder = UsbDeviceBuilder::new(usb_bus, UsbVidPid(0x2e8a, pid))
            .strings(&[StringDescriptors::default()
                .manufacturer("rp2350-linux")
                .product(product)
                .serial_number("native")])
            .unwrap();
        let usb = if with_ecm {
            builder
                .max_packet_size_0(64)
                .unwrap()
                .composite_with_iads()
                .build()
        } else {
            builder.device_class(usbd_serial::USB_CLASS_CDC).build()
        };
        Console {
            serial,
            ecm,
            usb,
            progress: rd(TIMERAWL),
        }
    }

    /// One pass on core 0 (countdown / setup): console only; any incoming ECM
    /// frames are drained without touching `io::RX`/`io::TX`.
    pub fn poll(&mut self) {
        self.poll_with_net(false);
    }

    /// One pass on core 1: USB device poll, console rings, and (when
    /// `net_active`) CDC-ECM Ethernet bridging over `io::RX`/`io::TX`.
    pub fn poll_with_net(&mut self, net_active: bool) {
        let now = rd(TIMERAWL);
        let serial = &mut self.serial;
        match self.ecm.as_mut() {
            Some(ecm) => {
                self.usb.poll(&mut [serial, ecm]);
                ecm.poll_io(net_active);
            }
            None => {
                self.usb.poll(&mut [serial]);
            }
        }
        // input: only while there is room for a whole packet
        let in_tail = rd(IN_TAIL);
        if IN_SIZE.saturating_sub(in_tail.wrapping_sub(rd(IN_HEAD))) >= 64 {
            let mut buf = [0u8; 64];
            if let Ok(n) = self.serial.read(&mut buf) {
                for (i, &b) in buf[..n].iter().enumerate() {
                    let at = IN_BUF + (in_tail.wrapping_add(i as u32) & (IN_SIZE - 1)) as usize;
                    // SAFETY: SRAM8, inside the in ring.
                    unsafe { write_volatile(at as *mut u8, b) };
                }
                fence(Ordering::Release);
                wr(IN_TAIL, in_tail.wrapping_add(n as u32));
            }
        }
        let dtr = self.serial.dtr();
        if self.serial.line_coding().data_rate() == 1200 && !dtr {
            board::reboot_to_bootsel();
        }
        wr(FLAGS, u32::from(dtr));
        let mut live = false;
        if dtr {
            loop {
                let head = rd(OUT_HEAD);
                let tail = rd(OUT_TAIL);
                fence(Ordering::Acquire);
                if head == tail {
                    self.progress = now;
                    break;
                }
                // the contiguous part, at most one packet
                let off = (head & (OUT_SIZE - 1)) as usize;
                let n = (tail.wrapping_sub(head) as usize)
                    .min(OUT_SIZE as usize - off)
                    .min(64);
                let mut buf = [0u8; 64];
                for (i, b) in buf[..n].iter_mut().enumerate() {
                    // SAFETY: SRAM9, inside the out ring.
                    *b = unsafe { read_volatile((OUT_BUF + off + i) as *const u8) };
                }
                match self.serial.write(&buf[..n]) {
                    Ok(k) if k > 0 => {
                        fence(Ordering::Release);
                        wr(OUT_HEAD, head.wrapping_add(k as u32));
                        self.progress = now;
                    }
                    _ => break,
                }
            }
            live = now.wrapping_sub(self.progress) < STALL_US;
        }
        if !live {
            let len = rd(OUT_TAIL).wrapping_sub(rd(OUT_HEAD));
            if len > OUT_SIZE - KEEP_FREE {
                wr(
                    OUT_HEAD,
                    rd(OUT_HEAD).wrapping_add(len - (OUT_SIZE - KEEP_FREE)),
                );
            }
        }
    }
}
