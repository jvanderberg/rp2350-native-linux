//! The USB Ethernet adapter, one at a time: a CDC-ECM one (in whichever
//! configuration is ECM), or an ASIX AX88772 family one (`crate::asix`),
//! which has only ASIX's own protocol. Either way its frames are streamed
//! packet by packet between its bulk endpoints and `Keys` (Linux's ring
//! slots), with no buffer for a whole frame here.

use super::{Host, Keys, Kind, NET_FRAME_MAX, NET_FRAME_MIN, NET_PACKETS, TRIES, bus_in, bus_out};
use crate::asix;
use crate::desc::{self, IntIn};
use crate::{Bus, Error, Target};

/// How the adapter's frames are laid out in its bulk transfers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Framing {
    /// A frame is a transfer.
    Ecm,
    /// Each frame has a header, several to a transfer coming in (`asix`);
    /// `phy`: its PHY's address, for the link's speed and duplex.
    Asix { phy: u8 },
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Net {
    /// Its slot in `Host::devs`, and its notification (link) pipe, if it
    /// has one (else the link is taken as up).
    pub(super) slot: usize,
    pub(super) pipe: Option<u8>,
    t: Target,
    framing: Framing,
    bulk_in: u8,
    bulk_out: u8,
    mps: u16,
    link: bool,
    /// The bulk endpoints' next DATA PIDs (DATA1 if set).
    in1: bool,
    out1: bool,
    /// The frame coming in: its length (ASIX; 0: its header not read yet),
    /// its bytes so far, and whether the rest of it is thrown away.
    rx_len: u16,
    rx_off: u16,
    rx_drop: bool,
    /// ASIX: the header's bytes so far; a pad byte (after a frame of odd
    /// length) to skip; the headers lost, until the transfer ends.
    rx_hdr: [u8; 4],
    rx_hdr_n: u8,
    rx_pad: bool,
    rx_lost: bool,
    /// What has gone out of the frame being sent (ASIX: its header
    /// counted); whether a zero-length packet ends it still (ECM).
    tx_off: u16,
    tx_zlp: bool,
    /// Failed tries at the packet going out (`TRIES`, then the frame is
    /// dropped).
    tx_tries: u8,
}

impl Net {
    fn new(slot: usize, t: Target, framing: Framing, b: desc::Bulk, pipe: Option<u8>) -> Net {
        Net {
            slot,
            pipe,
            t,
            framing,
            bulk_in: b.bulk_in,
            bulk_out: b.bulk_out,
            mps: b.mps.min(64),
            link: false,
            in1: false,
            out1: false,
            rx_len: 0,
            rx_off: 0,
            rx_drop: false,
            rx_hdr: [0; 4],
            rx_hdr_n: 0,
            rx_pad: false,
            rx_lost: false,
            tx_off: 0,
            tx_zlp: false,
            tx_tries: 0,
        }
    }

    /// Between frames: what comes next starts one (so it may wait while
    /// Linux has no room).
    fn rx_between(&self) -> bool {
        match self.framing {
            Framing::Ecm => self.rx_off == 0 && !self.rx_drop,
            Framing::Asix { .. } => {
                self.rx_len == 0 && self.rx_hdr_n == 0 && !self.rx_pad && !self.rx_lost
            }
        }
    }

    /// A packet in, CDC-ECM: a short one ends the frame.
    fn ecm_rx<K: Keys>(&mut self, keys: &mut K, p: &[u8]) {
        let off = usize::from(self.rx_off);
        if !self.rx_drop {
            if off + p.len() > NET_FRAME_MAX || !keys.net_rx(off, p) {
                self.rx_drop = true;
            } else {
                self.rx_off = (off + p.len()) as u16;
            }
        }
        if p.len() < usize::from(self.mps) {
            if !self.rx_drop && usize::from(self.rx_off) >= NET_FRAME_MIN {
                keys.net_rx_done(usize::from(self.rx_off));
            }
            self.rx_off = 0;
            self.rx_drop = false;
        }
    }

    /// A packet in, ASIX: headers and frames (`asix_rx_fixup_internal`),
    /// which run on across packets and transfers.
    fn asix_rx<K: Keys>(&mut self, keys: &mut K, p: &[u8]) {
        let short = p.len() < usize::from(self.mps);
        if self.rx_lost {
            // a bad header: what follows it in its transfer means nothing
            self.rx_lost = !short;
            return;
        }
        let mut i = 0;
        while i < p.len() {
            if self.rx_pad {
                self.rx_pad = false;
                i += 1;
                continue;
            }
            if self.rx_len == 0 {
                let k = usize::from(self.rx_hdr_n);
                let take = (4 - k).min(p.len() - i);
                self.rx_hdr[k..k + take].copy_from_slice(&p[i..i + take]);
                self.rx_hdr_n += take as u8;
                i += take;
                if self.rx_hdr_n < 4 {
                    break;
                }
                self.rx_hdr_n = 0;
                let Some(len) = asix::rx_header(self.rx_hdr) else {
                    self.rx_lost = !short;
                    return;
                };
                self.rx_len = len as u16;
                self.rx_off = 0;
                self.rx_drop = !keys.net_rx_room();
                continue;
            }
            let (len, off) = (usize::from(self.rx_len), usize::from(self.rx_off));
            let take = (len - off).min(p.len() - i);
            if !self.rx_drop && !keys.net_rx(off, &p[i..i + take]) {
                self.rx_drop = true;
            }
            self.rx_off = (off + take) as u16;
            i += take;
            if off + take == len {
                if !self.rx_drop && len >= NET_FRAME_MIN {
                    keys.net_rx_done(len);
                }
                self.rx_pad = len % 2 == 1;
                self.rx_len = 0;
                self.rx_off = 0;
                self.rx_drop = false;
            }
        }
    }
}

/// Realtek's RTL8152 adapters first come up as a CD of Windows drivers
/// (0bda:8151, or 0bda:8152 with a mass-storage interface) until told to be
/// an adapter with this mass-storage command block (vendor command 0xe0),
/// as ChromeOS's mist sends it. The adapter then leaves the bus and comes
/// back as 0bda:8152, with a CDC-ECM configuration.
pub(super) const REALTEK_CD_SWITCH: [u8; 31] = [
    0x55, 0x53, 0x42, 0x43, 0x08, 0x60, 0xd9, 0xa9, 0xc0, 0, 0, 0, 0x80, 0, 0x06, 0xe0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

/// Whether `vendor:product`, its first interface `iface` (class, subclass,
/// protocol), is a Realtek adapter in its driver-CD mode. Realtek's card
/// readers are mass storage too, so only these IDs.
pub(super) fn realtek_cd(vendor: u16, product: u16, iface: [u8; 3]) -> bool {
    vendor == 0x0bda && matches!(product, 0x8151 | 0x8152) && iface[0] == desc::CLASS_MASS_STORAGE
}

impl Host {
    /// Whether a USB Ethernet adapter is attached now.
    pub fn net(&self) -> bool {
        self.net.is_some()
    }

    /// A Realtek adapter in its driver-CD mode (`realtek_cd`): configuration
    /// `value`, then the command to its bulk OUT endpoint. It goes, and is
    /// attached again as an adapter.
    pub(super) async fn realtek_switch<B: Bus>(
        &mut self,
        bus: &mut B,
        slot: usize,
        value: u8,
        b: desc::Bulk,
    ) -> Result<(), Error> {
        let Some(d) = self.devs[slot] else {
            return Err(Error::Protocol);
        };
        self.step = 7;
        retry!(bus_out(bus, d.t, desc::set_configuration(value), &[]))?;
        self.step = 10;
        bus.bulk_out(d.t, b.bulk_out, false, &REALTEK_CD_SWITCH)
            .await
    }

    /// A CDC-ECM adapter: configuration `value`, its data interface's bulk
    /// endpoints on, all frames let through (Linux keeps its own MAC
    /// address, so the adapter's own isn't the one it sees).
    pub(super) async fn ecm_up<B: Bus, K: Keys>(
        &mut self,
        bus: &mut B,
        keys: &mut K,
        slot: usize,
        value: u8,
        e: desc::Ecm,
    ) -> Result<(), Error> {
        let Some(d) = self.devs[slot] else {
            return Err(Error::Protocol);
        };
        if self.net.is_some() || e.mps == 0 {
            return Ok(());
        }
        let t = d.t;
        self.step = 7;
        retry!(bus_out(bus, t, desc::set_configuration(value), &[]))?;
        self.step = 8;
        // alternate setting 0 (no endpoints) first, which resets the
        // adapter's filters (ECM 1.2 3.3), then the one with the endpoints
        let _ = retry!(bus_out(bus, t, desc::set_interface(e.data, 0), &[]));
        retry!(bus_out(bus, t, desc::set_interface(e.data, e.alt), &[]))?;
        let mut s = [0u8; 26];
        let mac = match retry!(bus_in(bus, t, desc::get_string(e.mac_string, 26), &mut s)) {
            Ok(n) => desc::parse_mac(&s[..n]),
            Err(_) => None,
        };
        // a locally administered address of its own if it gives none
        let mac = mac.unwrap_or([0x02, 0, 0, 0, t.addr, slot as u8]);
        let all =
            desc::PF_PROMISCUOUS | desc::PF_ALL_MULTICAST | desc::PF_DIRECTED | desc::PF_BROADCAST;
        // some adapters refuse it, and pass everything anyway
        let _ = retry!(bus_out(bus, t, desc::set_packet_filter(e.comm, all), &[]));
        let b = desc::Bulk {
            bulk_in: e.bulk_in,
            bulk_out: e.bulk_out,
            mps: e.mps,
            notify: e.notify,
        };
        self.net_attached(bus, keys, slot, Framing::Ecm, b, mac);
        Ok(())
    }

    /// An ASIX AX88772, AX88772A or AX88772B: configuration `value` set,
    /// the chip reset as Linux's driver does it (`ax88772_bind`,
    /// `ax88772_hw_reset`, `ax88772a_hw_reset`), and its PHY told to
    /// negotiate. `eeprom_mac`: its MAC address is in its EEPROM.
    pub(super) async fn asix_up<B: Bus, K: Keys>(
        &mut self,
        bus: &mut B,
        keys: &mut K,
        slot: usize,
        value: u8,
        b: desc::Bulk,
        eeprom_mac: bool,
    ) -> Result<(), Error> {
        let Some(d) = self.devs[slot] else {
            return Err(Error::Protocol);
        };
        if self.net.is_some() {
            return Ok(());
        }
        let t = d.t;
        self.step = 7;
        retry!(bus_out(bus, t, desc::set_configuration(value), &[]))?;
        self.step = 8;
        let mut v = [0u8; 2];
        // the internal PHY's address (`asix_read_phy_addr`)
        if retry!(bus_in(
            bus,
            t,
            asix::read(asix::CMD_READ_PHY_ID, 0, 0, 2),
            &mut v
        ))? < 2
        {
            return Err(Error::Protocol);
        }
        let phy = v[1];
        let embd = phy & 0x1f == asix::EMBD_PHY_ADDR;
        retry!(bus_in(
            bus,
            t,
            asix::read(asix::CMD_STATMNGSTS_REG, 0, 0, 1),
            &mut v[..1]
        ))?;
        let chip = v[0] & asix::CHIPCODE_MASK;
        let mut mac = [0u8; 6];
        if eeprom_mac {
            for i in 0..3 {
                retry!(bus_in(
                    bus,
                    t,
                    asix::read(asix::CMD_READ_EEPROM, 0x04 + i as u16, 0, 2),
                    &mut mac[2 * i..2 * i + 2]
                ))?;
            }
        } else {
            retry!(bus_in(
                bus,
                t,
                asix::read(asix::CMD_READ_NODE_ID, 0, 0, 6),
                &mut mac
            ))?;
        }
        // Linux's address if it has one, so the adapter passes only frames
        // to it (and broadcast, and multicast); else its own, and all
        let (node, rx_ctl) = match keys.net_mac() {
            Some(m) => (m, asix::DEFAULT_RX_CTL | asix::RX_CTL_AMALL),
            None => (
                mac,
                asix::DEFAULT_RX_CTL | asix::RX_CTL_AMALL | asix::RX_CTL_PRO,
            ),
        };
        if chip == asix::AX88772_CHIPCODE {
            ax88772_hw_reset(bus, t, embd, node).await?;
        } else {
            ax88772a_hw_reset(bus, t, embd, chip, phy, node).await?;
        }
        vendor_out(bus, t, asix::CMD_WRITE_RX_CTL, rx_ctl, 0).await?;
        // autonegotiation: 10 and 100 Mb/s, either duplex, and pause (as
        // Linux v4.19 does for the AX88172 and AX88178; the AX88772's PHY
        // does it after its reset anyway)
        mdio_write(
            bus,
            t,
            phy,
            asix::MII_ADVERTISE,
            asix::ADVERTISE_ALL | asix::ADVERTISE_CSMA | asix::ADVERTISE_PAUSE_CAP,
        )
        .await?;
        mdio_write(
            bus,
            t,
            phy,
            asix::MII_BMCR,
            asix::BMCR_ANENABLE | asix::BMCR_ANRESTART,
        )
        .await?;
        self.net_attached(bus, keys, slot, Framing::Asix { phy }, b, mac);
        Ok(())
    }

    fn net_attached<B: Bus, K: Keys>(
        &mut self,
        bus: &mut B,
        keys: &mut K,
        slot: usize,
        framing: Framing,
        b: desc::Bulk,
        mac: [u8; 6],
    ) {
        let Some(d) = self.devs[slot] else { return };
        self.set_kind(slot, Kind::Net);
        let pipe = b.notify.and_then(|ep: IntIn| self.open(bus, d.t, ep));
        self.net = Some(Net::new(slot, d.t, framing, b, pipe));
        keys.net_up(mac);
        if pipe.is_none()
            && let Some(n) = self.net.as_mut()
        {
            // nothing will say: taken as up
            n.link = true;
            keys.net_link(true);
        }
    }

    /// The Ethernet adapter's pass: its link, the frames it has for Linux
    /// (while Linux has room for them), and Linux's to it.
    pub(super) async fn serve_net<B: Bus, K: Keys>(&mut self, bus: &mut B, keys: &mut K) {
        let Some(mut n) = self.net else { return };
        let mut buf = [0u8; 64];
        let mps = usize::from(n.mps).min(buf.len());
        if let Some(pipe) = n.pipe
            && let Some(len) = bus.pipe_take(pipe, &mut buf)
        {
            let up = match n.framing {
                // CDC 1.2 6.3.1, NETWORK_CONNECTION
                Framing::Ecm => {
                    (len >= 8 && buf[0] == 0xa1 && buf[1] == desc::NOTIFY_NETWORK_CONNECTION)
                        .then_some(buf[2] != 0)
                }
                // `asix_status`
                Framing::Asix { .. } => (len >= 8).then_some(buf[2] & 1 != 0),
            };
            if let Some(up) = up
                && up != n.link
            {
                self.net_link(bus, keys, &mut n, up).await;
            }
        }
        // adapter -> Linux: packets until it has no more (a NAK), or until
        // Linux has no room for the next frame
        for _ in 0..NET_PACKETS {
            if n.rx_between() && !keys.net_rx_room() {
                break;
            }
            match bus.bulk_in(n.t, n.bulk_in, n.in1, &mut buf[..mps]).await {
                Ok(None) => break,
                Ok(Some(len)) => {
                    n.in1 = !n.in1;
                    match n.framing {
                        Framing::Ecm => n.ecm_rx(keys, &buf[..len]),
                        Framing::Asix { .. } => n.asix_rx(keys, &buf[..len]),
                    }
                }
                Err(e) => {
                    // The packet is sent again (or, after a stall, its
                    // transfer is gone), so a frame it was in the middle of
                    // is thrown away to the end of its transfer, not taken
                    // up again as the start of one.
                    if !n.rx_between() {
                        match n.framing {
                            Framing::Ecm => n.rx_drop = true,
                            Framing::Asix { .. } => {
                                (n.rx_len, n.rx_off, n.rx_drop) = (0, 0, false);
                                (n.rx_hdr_n, n.rx_pad, n.rx_lost) = (0, false, true);
                            }
                        }
                    }
                    if e == Error::Stall {
                        let _ = bus
                            .control_out(n.t, desc::clear_halt(0x80 | n.bulk_in), &[])
                            .await;
                        n.in1 = false;
                    }
                    break;
                }
            }
        }
        // Linux -> adapter
        for _ in 0..NET_PACKETS {
            let zlp = n.tx_zlp;
            let packet = match n.framing {
                Framing::Ecm => ecm_tx(&mut n, keys, &mut buf[..mps]),
                Framing::Asix { .. } => asix_tx(&mut n, keys, &mut buf[..mps]),
            };
            let Some((k, last)) = packet else { break };
            let Some(k) = k else {
                // a frame thrown away: nowhere to go, or nothing in it
                n.tx_off = 0;
                keys.net_tx_done();
                continue;
            };
            match bus.bulk_out(n.t, n.bulk_out, n.out1, &buf[..k]).await {
                Ok(()) => {
                    n.out1 = !n.out1;
                    n.tx_tries = 0;
                    if last {
                        n.tx_off = 0;
                        n.tx_zlp = false;
                        keys.net_tx_done();
                    } else {
                        n.tx_off += k as u16;
                    }
                }
                Err(e) => {
                    // The same packet, with the same DATA PID, on the next
                    // pass (USB 2.0 8.6.4: one the adapter took but whose ACK
                    // was lost, it takes as a repeat); dropping it instead
                    // would leave its transfer open, and the next frame
                    // would run on into it. After `TRIES`, or a stall, the
                    // frame is dropped: an adapter that won't take it
                    // mustn't hold up the ones after it.
                    n.tx_zlp = zlp;
                    n.tx_tries += 1;
                    if e != Error::Stall && usize::from(n.tx_tries) < TRIES {
                        break;
                    }
                    n.tx_tries = 0;
                    n.tx_off = 0;
                    n.tx_zlp = false;
                    keys.net_tx_done();
                    if e == Error::Stall {
                        let _ = bus
                            .control_out(n.t, desc::clear_halt(n.bulk_out), &[])
                            .await;
                        n.out1 = false;
                    }
                    break;
                }
            }
        }
        // still the same adapter (nothing above removes one)
        if self.net.is_some_and(|m| m.slot == n.slot) {
            self.net = Some(n);
        }
    }

    /// The link went up or down. An ASIX adapter's medium mode follows what
    /// autonegotiation settled on; a frame half sent is ended and dropped.
    async fn net_link<B: Bus, K: Keys>(
        &mut self,
        bus: &mut B,
        keys: &mut K,
        n: &mut Net,
        up: bool,
    ) {
        if let Framing::Asix { phy } = n.framing {
            let m = if up {
                match (
                    mdio_read(bus, n.t, phy, asix::MII_ADVERTISE).await,
                    mdio_read(bus, n.t, phy, asix::MII_LPA).await,
                ) {
                    (Ok(a), Ok(l)) => asix::medium(a, l),
                    _ => asix::MEDIUM_DEFAULT,
                }
            } else {
                // `ax88772_mac_link_down`
                0
            };
            let _ = vendor_out(bus, n.t, asix::CMD_WRITE_MEDIUM_MODE, m, 0).await;
        }
        n.link = up;
        keys.net_link(up);
        if n.tx_off != 0 || n.tx_zlp {
            if bus.bulk_out(n.t, n.bulk_out, n.out1, &[]).await.is_ok() {
                n.out1 = !n.out1;
            }
            n.tx_off = 0;
            n.tx_zlp = false;
            keys.net_tx_done();
        }
    }
}

/// The next packet out, CDC-ECM: the frame's bytes, then a zero-length
/// packet if they filled their last. None: nothing to send; Some((None,
/// _)): the frame is thrown away; else its length, and whether it is the
/// frame's last.
fn ecm_tx<K: Keys>(n: &mut Net, keys: &mut K, buf: &mut [u8]) -> Option<(Option<usize>, bool)> {
    if n.tx_zlp {
        return Some((Some(0), true));
    }
    let off = usize::from(n.tx_off);
    let (len, copied) = keys.net_tx(off, buf)?;
    if !n.link || len > NET_FRAME_MAX || copied == 0 {
        return Some((None, true));
    }
    let end = off + copied >= len;
    if end && len.is_multiple_of(buf.len()) {
        n.tx_zlp = true;
        return Some((Some(copied), false));
    }
    Some((Some(copied), end))
}

/// The next packet out, ASIX: the frame's header, its bytes, and padding if
/// they fill their last packet (`asix_tx_fixup`), cut into packets.
fn asix_tx<K: Keys>(n: &mut Net, keys: &mut K, buf: &mut [u8]) -> Option<(Option<usize>, bool)> {
    let (len, _) = keys.net_tx(0, &mut [])?;
    if !n.link || len == 0 || len > NET_FRAME_MAX {
        return Some((None, true));
    }
    let mps = buf.len();
    let total = asix::tx_total(len, mps);
    let header = asix::header(len);
    let at = usize::from(n.tx_off);
    let mut k = 0;
    while k < mps && at + k < 4 {
        buf[k] = header[at + k];
        k += 1;
    }
    if k < mps && at + k < 4 + len {
        let want = (mps - k).min(4 + len - (at + k));
        let (_, copied) = keys.net_tx(at + k - 4, &mut buf[k..k + want])?;
        if copied < want {
            return Some((None, true));
        }
        k += copied;
    }
    while k < mps && at + k < total {
        buf[k] = asix::TX_PAD[at + k - 4 - len];
        k += 1;
    }
    Some((Some(k), at + k >= total))
}

/// An ASIX command writing nothing.
async fn vendor_out<B: Bus>(
    bus: &mut B,
    t: Target,
    cmd: u8,
    value: u16,
    index: u16,
) -> Result<(), Error> {
    retry!(bus_out(bus, t, asix::write(cmd, value, index, 0), &[]))
}

/// `ax88772_hw_reset` (an AX88772), `node` its address after.
async fn ax88772_hw_reset<B: Bus>(
    bus: &mut B,
    t: Target,
    embd: bool,
    node: [u8; 6],
) -> Result<(), Error> {
    vendor_out(
        bus,
        t,
        asix::CMD_WRITE_GPIOS,
        asix::GPIO_RSE | asix::GPIO_GPO_2 | asix::GPIO_GPO2EN,
        0,
    )
    .await?;
    bus.delay_ms(5).await;
    vendor_out(bus, t, asix::CMD_SW_PHY_SELECT, u16::from(embd), 0).await?;
    if embd {
        vendor_out(bus, t, asix::CMD_SW_RESET, asix::SWRESET_IPPD, 0).await?;
        bus.delay_ms(11).await;
        vendor_out(bus, t, asix::CMD_SW_RESET, asix::SWRESET_CLEAR, 0).await?;
        bus.delay_ms(60).await;
        vendor_out(
            bus,
            t,
            asix::CMD_SW_RESET,
            asix::SWRESET_IPRL | asix::SWRESET_PRL,
            0,
        )
        .await?;
    } else {
        vendor_out(
            bus,
            t,
            asix::CMD_SW_RESET,
            asix::SWRESET_IPPD | asix::SWRESET_PRL,
            0,
        )
        .await?;
    }
    bus.delay_ms(150).await;
    vendor_out(bus, t, asix::CMD_WRITE_RX_CTL, asix::DEFAULT_RX_CTL, 0).await?;
    vendor_out(bus, t, asix::CMD_WRITE_MEDIUM_MODE, asix::MEDIUM_DEFAULT, 0).await?;
    // the IPGs as Linux writes them (IPG0 | IPG1 in one, IPG2 in the index)
    vendor_out(
        bus,
        t,
        asix::CMD_WRITE_IPG0,
        asix::IPG0_DEFAULT | asix::IPG1_DEFAULT,
        asix::IPG2_DEFAULT,
    )
    .await?;
    write_node(bus, t, node).await?;
    vendor_out(bus, t, asix::CMD_WRITE_RX_CTL, asix::DEFAULT_RX_CTL, 0).await
}

/// `ax88772a_hw_reset` (an AX88772A or AX88772B: `chip`).
async fn ax88772a_hw_reset<B: Bus>(
    bus: &mut B,
    t: Target,
    embd: bool,
    chip: u8,
    phy: u8,
    node: [u8; 6],
) -> Result<(), Error> {
    vendor_out(bus, t, asix::CMD_WRITE_GPIOS, asix::GPIO_RSE, 0).await?;
    bus.delay_ms(5).await;
    vendor_out(
        bus,
        t,
        asix::CMD_SW_PHY_SELECT,
        u16::from(embd) | asix::PHYSEL_SSEN,
        0,
    )
    .await?;
    bus.delay_ms(11).await;
    vendor_out(
        bus,
        t,
        asix::CMD_SW_RESET,
        asix::SWRESET_IPPD | asix::SWRESET_IPRL,
        0,
    )
    .await?;
    bus.delay_ms(11).await;
    vendor_out(bus, t, asix::CMD_SW_RESET, asix::SWRESET_IPRL, 0).await?;
    bus.delay_ms(160).await;
    vendor_out(bus, t, asix::CMD_SW_RESET, asix::SWRESET_CLEAR, 0).await?;
    vendor_out(bus, t, asix::CMD_SW_RESET, asix::SWRESET_IPRL, 0).await?;
    bus.delay_ms(200).await;
    if chip == asix::AX88772B_CHIPCODE {
        vendor_out(bus, t, asix::QCTCTRL, 0x8000, 0x8001).await?;
    } else if chip == asix::AX88772A_CHIPCODE {
        // its PHY registers back to their defaults if they aren't
        for (reg, default) in asix::PHY_DEFAULTS {
            if mdio_read(bus, t, phy, reg).await? != default {
                mdio_write(bus, t, phy, reg, default).await?;
            }
        }
    }
    vendor_out(
        bus,
        t,
        asix::CMD_WRITE_IPG0,
        asix::IPG0_DEFAULT | asix::IPG1_DEFAULT,
        asix::IPG2_DEFAULT,
    )
    .await?;
    write_node(bus, t, node).await?;
    vendor_out(bus, t, asix::CMD_WRITE_RX_CTL, asix::DEFAULT_RX_CTL, 0).await?;
    vendor_out(bus, t, asix::CMD_WRITE_MEDIUM_MODE, asix::MEDIUM_DEFAULT, 0).await?;
    vendor_out(bus, t, asix::CMD_WRITE_RX_CTL, asix::DEFAULT_RX_CTL, 0).await
}

async fn write_node<B: Bus>(bus: &mut B, t: Target, node: [u8; 6]) -> Result<(), Error> {
    retry!(bus_out(
        bus,
        t,
        asix::write(asix::CMD_WRITE_NODE_ID, 0, 0, 6),
        &node
    ))
}

/// Software access to the MII (`asix_check_host_enable`): asked for until
/// the chip says the host has it.
async fn mii_take<B: Bus>(bus: &mut B, t: Target) -> Result<(), Error> {
    for _ in 0..30 {
        vendor_out(bus, t, asix::CMD_SET_SW_MII, 0, 0).await?;
        bus.delay_ms(1).await;
        let mut s = [0u8; 1];
        if let Ok(1) = bus_in(
            bus,
            t,
            asix::read(asix::CMD_STATMNGSTS_REG, 0, 0, 1),
            &mut s,
        )
        .await
            && s[0] & asix::HOST_EN != 0
        {
            return Ok(());
        }
    }
    Err(Error::Timeout)
}

/// A PHY register (`__asix_mdio_read`).
async fn mdio_read<B: Bus>(bus: &mut B, t: Target, phy: u8, reg: u16) -> Result<u16, Error> {
    mii_take(bus, t).await?;
    let mut v = [0u8; 2];
    let n = retry!(bus_in(
        bus,
        t,
        asix::read(asix::CMD_READ_MII_REG, u16::from(phy), reg, 2),
        &mut v
    ))?;
    vendor_out(bus, t, asix::CMD_SET_HW_MII, 0, 0).await?;
    if n < 2 {
        return Err(Error::Protocol);
    }
    Ok(u16::from_le_bytes(v))
}

/// A PHY register written (`__asix_mdio_write`).
async fn mdio_write<B: Bus>(
    bus: &mut B,
    t: Target,
    phy: u8,
    reg: u16,
    value: u16,
) -> Result<(), Error> {
    mii_take(bus, t).await?;
    retry!(bus_out(
        bus,
        t,
        asix::write(asix::CMD_WRITE_MII_REG, u16::from(phy), reg, 2),
        &value.to_le_bytes()
    ))?;
    vendor_out(bus, t, asix::CMD_SET_HW_MII, 0, 0).await
}
