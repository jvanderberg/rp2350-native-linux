// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Josh Vanderberg
//! USB CDC-ECM (Ethernet Control Model) class for Core 1.
//!
//! Runs alongside the CDC-ACM serial console (`console.rs`) as a composite IAD
//! device when setup's USB port mode is `USB_CONSOLE_NET`. Bridges Ethernet
//! frames directly between USB Bulk IN/OUT endpoints and the shared I/O rings
//! (`io::RX`, `io::TX`) with zero extra packet buffers in `boot/` SRAM, so
//! Linux's existing `rp2350-net` (`eth0`) driver works unmodified.

use usb_device::bus::{InterfaceNumber, StringIndex, UsbBus, UsbBusAllocator};
use usb_device::class::{ControlOut, UsbClass};
use usb_device::control;
use usb_device::descriptor::{DescriptorWriter, lang_id::LangID};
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
/// Minimum valid Ethernet II frame (14-byte header, no FCS).
const ETH_MIN_LEN: usize = 14;
/// Standard Ethernet MTU + 14-byte header (advertised in ECM descriptor).
const ETH_MAX_SEG: u16 = 1514;
/// Advertised Full-Speed link speed (12 Mbit/s).
const LINK_SPEED_BPS: u32 = 12_000_000;

/// Locally administered host-side MAC advertised in `iMACAddress` (what macOS /
/// Linux host assigns to its `enX`/`usb0` interface).
const HOST_MAC_STR: &str = "025250235001";
/// Locally administered device-side MAC published to RP2350 Linux `eth0`
/// (distinct from `HOST_MAC_STR` so host and guest never collide at L2).
pub const DEV_MAC: [u8; 6] = [0x02, 0x52, 0x50, 0x23, 0x50, 0x02];

const RADIO_UP: u32 = 1;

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
    /// Whether USB Ethernet is enabled for this boot (false when Wi-Fi owns
    /// `eth0`, in which case we report link disconnected and discard frames).
    enabled: bool,
    /// Data interface alternate setting: 0 = idle/down, 1 = active/up.
    alt_setting: u8,
    /// Pending link notifications on `comm_ep`: 0 = conn, 1 = speed, 2 = done.
    notif_step: u8,
    /// Bytes accumulated so far into `io::RX`'s current tail slot.
    rx_len: u16,
    /// True while discarding the remainder of an oversized incoming frame.
    rx_drop: bool,
    /// Bytes already sent from `io::TX`'s current head slot.
    tx_off: u16,
    /// True when the last packet of the current TX frame was an exact 64-byte
    /// multiple and a trailing zero-length packet (ZLP) is still owed.
    tx_zlp: bool,
    /// Whether `NET_MAC_*` and `NET_RADIO = RADIO_UP` have been published.
    published_up: bool,
    /// Last `NET_LINK` state written to `io`.
    published_link: bool,
}

impl<'a, B: UsbBus> UsbEcm<'a, B> {
    #[unsafe(link_section = ".text.cold.boot")]
    pub fn new(alloc: &'a UsbBusAllocator<B>, enabled: bool) -> Self {
        UsbEcm {
            comm_if: alloc.interface(),
            data_if: alloc.interface(),
            mac_str: alloc.string(),
            comm_ep: alloc.interrupt(16, 16),
            read_ep: alloc.bulk(BULK_MPS as u16),
            write_ep: alloc.bulk(BULK_MPS as u16),
            enabled,
            alt_setting: 0,
            notif_step: 2,
            rx_len: 0,
            rx_drop: false,
            tx_off: 0,
            tx_zlp: false,
            published_up: false,
            published_link: false,
        }
    }

    fn reset_transfer_state(&mut self) {
        self.rx_len = 0;
        self.rx_drop = false;
        self.tx_off = 0;
        self.tx_zlp = false;
    }

    fn send_notifications(&mut self) {
        if self.alt_setting != 1 || self.notif_step >= 2 {
            return;
        }
        let comm = u8::from(self.comm_if);
        if self.notif_step == 0 {
            let conn = u8::from(self.enabled);
            let msg = [0xa1, NOTIF_NETWORK_CONNECTION, conn, 0, comm, 0, 0, 0];
            if self.comm_ep.write(&msg).is_ok() {
                self.notif_step = if self.enabled { 1 } else { 2 };
            }
        }
        if self.enabled && self.notif_step == 1 {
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
    /// countdown, or Wi-Fi owns `eth0`), any incoming packets are drained and
    /// discarded without touching `io::RX`/`io::TX`.
    #[inline(never)]
    pub fn poll_io(&mut self, net_active: bool) {
        self.send_notifications();
        if !net_active || !self.enabled {
            let mut trash = [0u8; BULK_MPS];
            while self.read_ep.read(&mut trash).is_ok() {}
            return;
        }

        let mut ring_bell = false;
        let link = self.alt_setting == 1;

        if !self.published_up {
            io::wr(
                io::NET_MAC_LO,
                u32::from_le_bytes([DEV_MAC[0], DEV_MAC[1], DEV_MAC[2], DEV_MAC[3]]),
            );
            io::wr(
                io::NET_MAC_HI,
                u32::from_le_bytes([DEV_MAC[4], DEV_MAC[5], 0, 0]),
            );
            io::wr(io::NET_LINK, u32::from(link));
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            io::wr(io::NET_RADIO, RADIO_UP);
            self.published_up = true;
            self.published_link = link;
            ring_bell = true;
        } else if link != self.published_link {
            io::wr(io::NET_LINK, u32::from(link));
            self.published_link = link;
            ring_bell = true;
        }

        // RX: USB host -> Linux (`io::RX`). If `io::RX` is full, stop reading
        // `read_ep` so USB hardware NAKs the host (lossless flow control).
        let mut pkt = [0u8; BULK_MPS];
        if !link {
            while self.read_ep.read(&mut pkt).is_ok() {}
            self.rx_len = 0;
            self.rx_drop = false;
        } else {
            loop {
                if !self.rx_drop && !io::RX.has_room() {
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
                if self.rx_drop {
                    if n < BULK_MPS {
                        self.rx_drop = false;
                        self.rx_len = 0;
                    }
                    continue;
                }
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
                            ring_bell = true;
                        }
                    } else {
                        self.rx_len = new_len as u16;
                    }
                } else {
                    break;
                }
            }
        }

        // TX: Linux (`io::TX`) -> USB host.
        while let Some((frame, head)) = io::TX.head_slot() {
            if !link {
                self.tx_off = 0;
                self.tx_zlp = false;
                io::TX.release_head(head);
                if io::rd(io::NET_TX_WAKE) != 0 {
                    io::wr(io::NET_TX_WAKE, 0);
                    ring_bell = true;
                }
                continue;
            }
            if self.tx_zlp {
                match self.write_ep.write(&[]) {
                    Ok(_) => {
                        self.tx_zlp = false;
                        self.tx_off = 0;
                        io::TX.release_head(head);
                        if io::rd(io::NET_TX_WAKE) != 0 {
                            io::wr(io::NET_TX_WAKE, 0);
                            ring_bell = true;
                        }
                        continue;
                    }
                    Err(UsbError::WouldBlock) => break,
                    Err(_) => {
                        self.tx_zlp = false;
                        self.tx_off = 0;
                        io::TX.release_head(head);
                        continue;
                    }
                }
            }
            let len = frame.len();
            let off = usize::from(self.tx_off);
            if off >= len {
                self.tx_off = 0;
                io::TX.release_head(head);
                continue;
            }
            let end = (off + BULK_MPS).min(len);
            match self.write_ep.write(&frame[off..end]) {
                Ok(k) => {
                    let next = off + k;
                    if next >= len {
                        if len > 0 && len.is_multiple_of(BULK_MPS) {
                            self.tx_off = next as u16;
                            self.tx_zlp = true;
                        } else {
                            self.tx_off = 0;
                            io::TX.release_head(head);
                            if io::rd(io::NET_TX_WAKE) != 0 {
                                io::wr(io::NET_TX_WAKE, 0);
                                ring_bell = true;
                            }
                        }
                    } else {
                        self.tx_off = next as u16;
                    }
                }
                Err(UsbError::WouldBlock) => break,
                Err(_) => {
                    self.tx_off = 0;
                    self.tx_zlp = false;
                    io::TX.release_head(head);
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
            Some(HOST_MAC_STR)
        } else {
            None
        }
    }

    fn reset(&mut self) {
        self.alt_setting = 0;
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
                self.notif_step = if alternative == 1 { 0 } else { 2 };
                true
            } else {
                false
            }
        } else if interface == self.comm_if {
            alternative == 0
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
