// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Josh Vanderberg
//! USB CDC-ECM (Ethernet Control Model) class for Core 1.
//!
//! Runs alongside the CDC-ACM serial console (`console.rs`) as a composite IAD
//! device whenever setup's USB port mode is `USB_CONSOLE`. When Wi-Fi is off or
//! unconfigured, bridges Ethernet frames directly between USB Bulk IN/OUT
//! endpoints and the shared I/O rings (`io::RX`, `io::TX`) with zero extra
//! packet buffers in `boot/` SRAM, so Linux's `rp2350-net` (`eth0`) driver works
//! over USB Ethernet.

use rp235x_hal as hal;
use usb_device::bus::{InterfaceNumber, StringIndex, UsbBus, UsbBusAllocator};
use usb_device::class::{ControlOut, UsbClass};
use usb_device::control;
use usb_device::descriptor::{DescriptorWriter, lang_id::LangID};
use usb_device::device::UsbDeviceState;
use usb_device::endpoint::{EndpointIn, EndpointOut};
use usb_device::{Result, UsbError};

use crate::io::{self, BELL_NET};

const USB_CLASS_CDC: u8 = 0x02;
const USB_CLASS_CDC_DATA: u8 = 0x0a;
const CDC_SUBCLASS_ECM: u8 = 0x06;
const CS_INTERFACE: u8 = 0x24;

const CDC_TYPE_HEADER: u8 = 0x00;
const CDC_TYPE_UNION: u8 = 0x06;
const CDC_TYPE_ETHERNET: u8 = 0x0f;

const REQ_SET_ETHERNET_MULTICAST_FILTERS: u8 = 0x40;
const REQ_SET_ETHERNET_PM_PATTERN_FILTER: u8 = 0x41;
const REQ_SET_ETHERNET_PACKET_FILTER: u8 = 0x43;

const NOTIF_NETWORK_CONNECTION: u8 = 0x00;
const NOTIF_CONNECTION_SPEED_CHANGE: u8 = 0x2a;

/// Full-Speed USB bulk maximum packet size.
const BULK_MPS: usize = 64;
/// Interrupt IN maximum packet size (> 16 B `CONNECTION_SPEED_CHANGE` payload
/// so no trailing ZLP is required; DPRAM still allocates in 64-byte chunks).
const COMM_MPS: u16 = 32;
/// Minimum valid Ethernet II frame (14-byte header, no FCS).
const ETH_MIN_LEN: usize = 14;
/// Standard Ethernet MTU + 14-byte header (advertised in ECM descriptor).
const ETH_MAX_SEG: u16 = 1514;
/// Advertised Full-Speed link speed (12 Mbit/s).
const LINK_SPEED_BPS: u32 = 12_000_000;
/// If Linux leaves `io::RX` full for this long (`eth0` down or not open yet),
/// drain and discard incoming USB packets instead of holding NAK backpressure
/// forever (mirrors `wifi.rs`'s `LINUX_RX_STALL_US`).
const LINUX_RX_STALL_US: u64 = 200_000;

/// Derive a unique pair of locally administered unicast MACs from RP2350 OTP
/// `CHIPID0..3`: even LSB for RP2350 Linux `eth0`, odd LSB for the host-side
/// `iMACAddress` string, so multiple boards never collide on the same host.
#[unsafe(link_section = ".text.cold.boot")]
fn chip_macs() -> ([u8; 6], [u8; 12]) {
    let mut id = [0u16; 4];
    let mut ok = true;
    for (i, slot) in id.iter_mut().enumerate() {
        match hal::otp::read_ecc_word(i) {
            Ok(v) => *slot = v,
            Err(_) => {
                ok = false;
                break;
            }
        }
    }
    let (b0, b1, b2, b3) = if ok && id != [0; 4] {
        let lo = u32::from(id[0]) | (u32::from(id[1]) << 16);
        let hi = u32::from(id[2]) | (u32::from(id[3]) << 16);
        let h = lo ^ hi.rotate_left(13);
        let bytes = h.to_le_bytes();
        (bytes[0], bytes[1], bytes[2], bytes[3])
    } else {
        (0x50, 0x23, 0x50, 0x00)
    };
    let dev = [0x02, 0x52, b0, b1, b2, b3 & !1];
    let host = [0x02, 0x52, b0, b1, b2, (b3 & !1) | 1];
    let mut hex = [0u8; 12];
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for (i, &b) in host.iter().enumerate() {
        hex[2 * i] = HEX[usize::from(b >> 4)];
        hex[2 * i + 1] = HEX[usize::from(b & 0x0f)];
    }
    (dev, hex)
}

/// Reset an RP2350 non-control IN endpoint's DATA0/DATA1 toggle and buffer
/// control on `SET_INTERFACE`, matching `rp235x_hal::usb::UsbBus::ep_reset_all`.
fn reset_in_ep(index: usize) {
    // SAFETY: `index` is a valid non-control IN endpoint owned by `UsbEcm`.
    // Setting `pid_0 = 1` with `available_0 = 0`, `full_0 = 0` ensures the
    // next `ep_write` flips `pid_0` to 0 (DATA0) per USB 2.0 §9.1.1.5.
    unsafe {
        let dpram = &*hal::pac::USB_DPRAM::ptr();
        let usb = &*hal::pac::USB::ptr();
        dpram
            .ep_buffer_control(index * 2)
            .write(|w| w.pid_0().set_bit());
        usb.buff_status().write(|w| w.bits(1 << (index * 2)));
    }
}

/// Reset an RP2350 non-control OUT endpoint's DATA0/DATA1 toggle and buffer
/// control on `SET_INTERFACE`, arming `available_0` only when `arm` is true.
fn reset_out_ep(index: usize, mps: u16, arm: bool) {
    // SAFETY: `index` is a valid non-control OUT endpoint owned by `UsbEcm`.
    unsafe {
        let dpram = &*hal::pac::USB_DPRAM::ptr();
        let usb = &*hal::pac::USB::ptr();
        let bc = dpram.ep_buffer_control(index * 2 + 1);
        bc.write(|w| {
            w.pid_0().clear_bit();
            w.length_0().bits(mps)
        });
        usb.buff_status().write(|w| w.bits(1 << (index * 2 + 1)));
        if arm {
            cortex_m::asm::delay(12);
            bc.modify(|_, w| w.available_0().set_bit());
        }
    }
}

/// Poll the composite USB device (`serial` + `ecm`) out-of-line in flash so
/// `UsbDevice::poll` is not inlined into `console::Console` (`.core1_text`).
#[inline(never)]
pub fn poll_usb<B: UsbBus>(
    usb: &mut usb_device::device::UsbDevice<'_, B>,
    serial: &mut usbd_serial::SerialPort<'_, B>,
    ecm: &mut UsbEcm<'_, B>,
) {
    usb.poll(&mut [serial, ecm]);
}

pub struct UsbEcm<'a, B: UsbBus> {
    comm_if: InterfaceNumber,
    data_if: InterfaceNumber,
    mac_str: StringIndex,
    comm_ep: EndpointIn<'a, B>,
    read_ep: EndpointOut<'a, B>,
    write_ep: EndpointIn<'a, B>,
    dev_mac: [u8; 6],
    host_mac_hex: [u8; 12],
    /// Whether USB Ethernet is enabled for this boot (false when Wi-Fi owns
    /// `eth0`, in which case we report link disconnected and discard frames).
    enabled: bool,
    /// Data interface alternate setting: 0 = idle/down, 1 = active/up.
    alt_setting: u8,
    /// Last desired `NETWORK_CONNECTION` state queued/sent on `comm_ep`.
    want_conn: Option<bool>,
    /// Pending link notifications on `comm_ep`: 0 = conn, 1 = speed, 2 = done.
    notif_step: u8,
    /// Bytes accumulated so far into `io::RX`'s current tail slot.
    rx_len: u16,
    /// True while discarding the remainder of an oversized or stalled frame.
    rx_drop: bool,
    /// Bytes already sent from `io::TX`'s current head slot.
    tx_off: u16,
    /// True when the last packet of the current TX frame was an exact 64-byte
    /// multiple and a trailing zero-length packet (ZLP) is still owed.
    tx_zlp: bool,
    /// Whether `NET_MAC_*` and `NET_RADIO = RADIO_USB` have been published.
    published_up: bool,
    /// Last `NET_LINK` state written to `io`.
    published_link: bool,
    /// Stall detector for `io::RX`: last seen `NET_RX_HEAD` and timestamp.
    rx_head: u32,
    rx_head_at: u64,
    /// Diagnostic counters mirrored into `DBG_NET_RX_*`.
    rx_frames: u32,
    rx_held: u32,
    rx_discarded: u32,
    /// True when `io::RX` is transiently full and `read_ep` is left unread for
    /// lossless USB NAK backpressure; core 1 masks `IRQ_USBCTRL` while true so
    /// it sleeps in `wfi` until Linux frees a slot or SysTick fires.
    rx_backpressured: bool,
}

impl<'a, B: UsbBus> UsbEcm<'a, B> {
    #[unsafe(link_section = ".text.cold.boot")]
    pub fn new(alloc: &'a UsbBusAllocator<B>, enabled: bool) -> Self {
        let (dev_mac, host_mac_hex) = chip_macs();
        UsbEcm {
            comm_if: alloc.interface(),
            data_if: alloc.interface(),
            mac_str: alloc.string(),
            comm_ep: alloc.interrupt(COMM_MPS, 16),
            read_ep: alloc.bulk(BULK_MPS as u16),
            write_ep: alloc.bulk(BULK_MPS as u16),
            dev_mac,
            host_mac_hex,
            enabled,
            alt_setting: 0,
            want_conn: None,
            notif_step: 2,
            rx_len: 0,
            rx_drop: false,
            tx_off: 0,
            tx_zlp: false,
            published_up: false,
            published_link: false,
            rx_head: 0,
            rx_head_at: 0,
            rx_frames: 0,
            rx_held: 0,
            rx_discarded: 0,
            rx_backpressured: false,
        }
    }

    pub fn dev_mac(&self) -> [u8; 6] {
        self.dev_mac
    }

    pub fn rx_backpressured(&self) -> bool {
        self.rx_backpressured
    }

    fn reset_transfer_state(&mut self) {
        self.rx_len = 0;
        self.rx_drop = false;
        self.tx_off = 0;
        self.tx_zlp = false;
        self.rx_head_at = 0;
        self.rx_backpressured = false;
    }

    fn linux_rx_stalled(&mut self) -> bool {
        let (head, now) = (io::rd(io::NET_RX_HEAD), io::now_us());
        if head != self.rx_head || self.rx_head_at == 0 {
            self.rx_head = head;
            self.rx_head_at = now;
            return false;
        }
        now.wrapping_sub(self.rx_head_at) > LINUX_RX_STALL_US
    }

    fn finish_tx(&mut self, head: u32, ring_bell: &mut bool) {
        self.tx_off = 0;
        self.tx_zlp = false;
        io::TX.release_head(head);
        if io::rd(io::NET_TX_WAKE) != 0 {
            io::wr(io::NET_TX_WAKE, 0);
            *ring_bell = true;
        }
    }

    fn send_notifications(&mut self, conn: bool) {
        if self.alt_setting != 1 {
            return;
        }
        if self.want_conn != Some(conn) {
            self.want_conn = Some(conn);
            self.notif_step = 0;
        }
        if self.notif_step >= 2 {
            return;
        }
        let comm = u8::from(self.comm_if);
        if self.notif_step == 0 {
            let msg = [
                0xa1,
                NOTIF_NETWORK_CONNECTION,
                u8::from(conn),
                0,
                comm,
                0,
                0,
                0,
            ];
            if self.comm_ep.write(&msg).is_ok() {
                self.notif_step = if conn { 1 } else { 2 };
            }
        }
        if conn && self.notif_step == 1 {
            let spd = LINK_SPEED_BPS.to_le_bytes();
            let msg = [
                0xa1,
                NOTIF_CONNECTION_SPEED_CHANGE,
                0,
                0,
                comm,
                0,
                8,
                0,
                spd[0],
                spd[1],
                spd[2],
                spd[3],
                spd[0],
                spd[1],
                spd[2],
                spd[3],
            ];
            if self.comm_ep.write(&msg).is_ok() {
                self.notif_step = 2;
            }
        }
    }

    /// Service CDC-ECM traffic. When `net_active` is false (core 0 setup /
    /// countdown, or Wi-Fi owns `eth0`), link is reported disconnected and any
    /// incoming packets are drained without touching `io::RX`/`io::TX`.
    #[inline(never)]
    pub fn poll_io(&mut self, net_active: bool, usb_state: UsbDeviceState) {
        self.rx_backpressured = false;

        if matches!(
            usb_state,
            UsbDeviceState::Default | UsbDeviceState::Addressed
        ) {
            self.alt_setting = 0;
        }
        let configured = usb_state == UsbDeviceState::Configured;
        if !configured {
            self.reset_transfer_state();
            self.want_conn = None;
            self.notif_step = 2;
            if self.published_up && self.published_link {
                io::wr(io::NET_LINK, 0);
                self.published_link = false;
                io::ring_other(BELL_NET);
            }
            return;
        }

        let conn = self.enabled && net_active;
        self.send_notifications(conn);
        if !conn {
            let mut trash = [0u8; BULK_MPS];
            while self.read_ep.read(&mut trash).is_ok() {}
            self.rx_len = 0;
            self.rx_drop = false;
            return;
        }

        let mut ring_bell = false;
        let link = self.alt_setting == 1;

        if !self.published_up {
            let m = self.dev_mac;
            io::wr(io::NET_MAC_LO, u32::from_le_bytes([m[0], m[1], m[2], m[3]]));
            io::wr(io::NET_MAC_HI, u32::from_le_bytes([m[4], m[5], 0, 0]));
            io::wr(io::NET_LINK, u32::from(link));
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            io::wr(io::NET_RADIO, io::RADIO_USB);
            self.published_up = true;
            self.published_link = link;
            ring_bell = true;
        } else if link != self.published_link {
            io::wr(io::NET_LINK, u32::from(link));
            self.published_link = link;
            ring_bell = true;
        }

        // RX: USB host -> Linux (`io::RX`). If `io::RX` is transiently full,
        // stop reading `read_ep` so USB hardware NAKs the host (lossless flow
        // control). If Linux leaves it full for > LINUX_RX_STALL_US (`eth0`
        // down or not open yet), drain and discard packets instead.
        let mut pkt = [0u8; BULK_MPS];
        if !link {
            while self.read_ep.read(&mut pkt).is_ok() {}
            self.rx_len = 0;
            self.rx_drop = false;
            self.rx_head_at = 0;
        } else {
            loop {
                let room = io::RX.has_room();
                let discarding = !room && self.linux_rx_stalled();
                if !self.rx_drop && !room && !discarding {
                    self.rx_backpressured = true;
                    self.rx_held = self.rx_held.wrapping_add(1);
                    io::wr(io::DBG_NET_RX_HELD, self.rx_held);
                    break;
                }
                let n = match self.read_ep.read(&mut pkt) {
                    Ok(n) => n,
                    Err(UsbError::WouldBlock) => break,
                    Err(_) => {
                        self.rx_len = 0;
                        self.rx_drop = false;
                        break;
                    }
                };
                if discarding {
                    self.rx_len = 0;
                    self.rx_drop = n == BULK_MPS;
                    if n < BULK_MPS {
                        self.rx_discarded = self.rx_discarded.wrapping_add(1);
                        io::wr(io::DBG_NET_RX_DISCARDED, self.rx_discarded);
                    }
                    continue;
                }
                if self.rx_drop {
                    if n < BULK_MPS {
                        self.rx_drop = false;
                        self.rx_len = 0;
                    }
                    continue;
                }
                self.rx_head_at = 0;
                let cur = usize::from(self.rx_len);
                if cur + n > io::NET_FRAME_MAX {
                    self.rx_len = 0;
                    self.rx_drop = n == BULK_MPS;
                    continue;
                }
                if let Some(tail) = io::RX.write_tail(cur, &pkt[..n]) {
                    let new_len = cur + n;
                    if n < BULK_MPS {
                        self.rx_len = 0;
                        if new_len >= ETH_MIN_LEN {
                            io::RX.commit_tail(tail, new_len);
                            self.rx_frames = self.rx_frames.wrapping_add(1);
                            io::wr(io::DBG_NET_RX_FRAMES, self.rx_frames);
                            ring_bell = true;
                        }
                    } else {
                        self.rx_len = new_len as u16;
                    }
                } else {
                    self.rx_backpressured = true;
                    break;
                }
            }
        }

        // TX: Linux (`io::TX`) -> USB host.
        while let Some((len, copied, head)) =
            io::TX.read_head_chunk(usize::from(self.tx_off), &mut pkt)
        {
            if !link || len > usize::from(ETH_MAX_SEG) {
                self.finish_tx(head, &mut ring_bell);
                continue;
            }
            if self.tx_zlp {
                match self.write_ep.write(&[]) {
                    Ok(_) => {
                        self.finish_tx(head, &mut ring_bell);
                        continue;
                    }
                    Err(UsbError::WouldBlock) => break,
                    Err(_) => {
                        self.finish_tx(head, &mut ring_bell);
                        continue;
                    }
                }
            }
            let off = usize::from(self.tx_off);
            if off >= len || copied == 0 {
                self.finish_tx(head, &mut ring_bell);
                continue;
            }
            match self.write_ep.write(&pkt[..copied]) {
                Ok(k) => {
                    let next = off + k;
                    if next >= len {
                        if len > 0 && len.is_multiple_of(BULK_MPS) {
                            self.tx_off = next as u16;
                            self.tx_zlp = true;
                        } else {
                            self.finish_tx(head, &mut ring_bell);
                        }
                    } else {
                        self.tx_off = next as u16;
                    }
                }
                Err(UsbError::WouldBlock) => break,
                Err(_) => {
                    self.finish_tx(head, &mut ring_bell);
                }
            }
        }

        if ring_bell {
            io::ring_other(BELL_NET);
        }
    }
}

impl<B: UsbBus> UsbClass<B> for UsbEcm<'_, B> {
    fn get_configuration_descriptors(&self, writer: &mut DescriptorWriter) -> Result<()> {
        writer.iad(self.comm_if, 2, USB_CLASS_CDC, CDC_SUBCLASS_ECM, 0x00, None)?;
        writer.interface(self.comm_if, USB_CLASS_CDC, CDC_SUBCLASS_ECM, 0x00)?;
        writer.write(CS_INTERFACE, &[CDC_TYPE_HEADER, 0x20, 0x01])?;
        writer.write(
            CS_INTERFACE,
            &[CDC_TYPE_UNION, self.comm_if.into(), self.data_if.into()],
        )?;
        let mtu = ETH_MAX_SEG.to_le_bytes();
        writer.write(
            CS_INTERFACE,
            &[
                CDC_TYPE_ETHERNET,
                self.mac_str.into(),
                0,
                0,
                0,
                0,
                mtu[0],
                mtu[1],
                0,
                0,
                0,
            ],
        )?;
        writer.endpoint(&self.comm_ep)?;

        // Data interface alt 0: no endpoints (required by CDC-ECM 1.2 §3.3).
        writer.interface_alt(self.data_if, 0, USB_CLASS_CDC_DATA, 0x00, 0x00, None)?;
        // Data interface alt 1: active bulk IN/OUT endpoints.
        writer.interface_alt(self.data_if, 1, USB_CLASS_CDC_DATA, 0x00, 0x00, None)?;
        writer.endpoint(&self.read_ep)?;
        writer.endpoint(&self.write_ep)?;
        Ok(())
    }

    fn get_string(&self, index: StringIndex, _lang_id: LangID) -> Option<&str> {
        if index == self.mac_str {
            core::str::from_utf8(&self.host_mac_hex).ok()
        } else {
            None
        }
    }

    fn reset(&mut self) {
        self.alt_setting = 0;
        self.want_conn = None;
        self.notif_step = 2;
        self.reset_transfer_state();
    }

    fn get_alt_setting(&mut self, interface: InterfaceNumber) -> Option<u8> {
        if interface == self.data_if {
            Some(self.alt_setting)
        } else if interface == self.comm_if {
            Some(0)
        } else {
            None
        }
    }

    fn set_alt_setting(&mut self, interface: InterfaceNumber, alternative: u8) -> bool {
        if interface == self.data_if {
            if alternative <= 1 {
                self.alt_setting = alternative;
                self.reset_transfer_state();
                self.want_conn = None;
                self.notif_step = 2;
                reset_in_ep(self.write_ep.address().index());
                reset_out_ep(
                    self.read_ep.address().index(),
                    BULK_MPS as u16,
                    alternative == 1,
                );
                true
            } else {
                false
            }
        } else if interface == self.comm_if {
            if alternative == 0 {
                reset_in_ep(self.comm_ep.address().index());
                self.want_conn = None;
                self.notif_step = 2;
                true
            } else {
                false
            }
        } else {
            false
        }
    }

    fn control_out(&mut self, xfer: ControlOut<B>) {
        let req = xfer.request();
        if !(req.request_type == control::RequestType::Class
            && req.recipient == control::Recipient::Interface
            && req.index == u8::from(self.comm_if) as u16)
        {
            return;
        }
        match req.request {
            REQ_SET_ETHERNET_MULTICAST_FILTERS
            | REQ_SET_ETHERNET_PM_PATTERN_FILTER
            | REQ_SET_ETHERNET_PACKET_FILTER => {
                xfer.accept().ok();
            }
            _ => {
                xfer.reject().ok();
            }
        }
    }
}
