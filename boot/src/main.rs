//! Boot stub for native nommu Linux on the RP2350's Cortex-M33 cores.
//!
//! Core 0:
//! 1. the board config (`config`, from flash): it gives the CPU speed;
//!    clocks at that speed (`board`), TIMER0 out of reset with its 1 MHz tick;
//! 2. the console rings in SRAM8/9 (0x20080000), the I/O area (`io`,
//!    0x20068000), the flash routine (`flash`), and the USB console, polled
//!    from core 0 until core 1 takes it over;
//! 3. the setup screen (`setup`) if the config is missing or invalid, after
//!    two boots in a row that didn't reach Linux's init, or if Linux asked
//!    for it (`boot`); otherwise the countdown, where a key opens it;
//! 4. PSRAM on QMI CS1 (setup again if none answers) and the kernel's RAM:
//!    ATRANS5/6 map up to 8 MiB of it at 0x11400000 (ATRANS4, 0x11000000,
//!    and ATRANS7, 0x11c00000, stay for user processes); PSRAM past 8 MiB
//!    goes to Linux's ATRANS high pool, through the tree, if setup says so;
//! 5. the peripherals core 1 runs (the SD card on SPI0 or SPI1, the Wi-Fi
//!    radio on PIO0, on the config's pins), then core 1;
//! 6. the device tree for Linux (`fdt`: the one in flash at `DTB` with the
//!    config applied), the HDMI display if it is on (`video`), the boot
//!    watchdog (`boot`), and a jump to the XIP kernel at `KERNEL` (Thumb),
//!    r0 = 0, r1 = ~0, r2 = that tree.
//!
//! Core 1 is the I/O processor (`core1_loop`): the USB
//! console (`console`), or with the USB port taking keyboards a USB host
//! (`usb_host`) once the boot messages are out, Wi-Fi (`wifi`: frames for
//! Linux's eth0) and the SD card (`sd`), in a loop that sleeps in `wfi`
//! until USB, the radio, a doorbell from Linux or a 1 ms SysTick wakes it.
//! The display's scanlines are drawn in its NMI (`video`), whatever the loop
//! is doing. It parks in SRAM while Linux writes flash (`io::serve_park`,
//! `flash`). Its hot code runs from SRAM (core1.x), the rest from flash
//! (XIP); its data and stack are in the stub's SRAM (memory.x).
//!
//! The console ring layout is in linux/drivers/rp2350/rp2350-ringcon.c,
//! the I/O area's in `io` and linux/drivers/rp2350/rp2350-io.h.
#![no_std]
#![no_main]

mod board;
mod boards;
mod boot;
mod codec;
mod config;
mod console;
mod fdt;
mod flash;
mod i2s;
mod io;
mod pins;
mod psram;
mod sd;
mod setup;
mod sound;
mod usb_ecm;
mod usb_host;
mod video;
mod wifi;

use core::mem::MaybeUninit;
use core::ptr::{addr_of, addr_of_mut, write_volatile};
use core::sync::atomic::{Ordering, compiler_fence, fence};

use console::ring_print;
use io::{rd, wr};
use panic_rtt_target as _;
use rp235x_hal as hal;
use rtt_target::{rprintln, rtt_init_print};
use usb_device::class_prelude::UsbBusAllocator;

#[unsafe(link_section = ".start_block")]
#[used]
pub static IMAGE_DEF: hal::block::ImageDef = hal::block::ImageDef::secure_exe();

/// Where load.sh puts the kernel (CONFIG_XIP_PHYS_ADDR) and the DTB.
const KERNEL: u32 = 0x10d8_0000;
const DTB: u32 = 0x103f_8000;

const QMI_ATRANS: usize = 0x400d_0034;
const XIP_MAINT: usize = 0x1800_0000;
const TIMERAWL: usize = 0x400b_0028;
/// How long the radio may take to come up before eth0 is reported absent.
const RADIO_BRING_UP_MS: u32 = 10_000;
/// With the USB port taking keyboards: how long core 1 keeps the console
/// for the boot messages, and longer if a terminal is still reading them.
const CONSOLE_KEEP_US: u64 = 1_000_000;
const CONSOLE_KEEP_MAX_US: u64 = 3_000_000;

// ---- core 1: the I/O processor ----------------------------------------------------

static mut USB_BUS: MaybeUninit<UsbBusAllocator<hal::usb::UsbBus>> = MaybeUninit::uninit();
static mut CONSOLE: MaybeUninit<console::Console> = MaybeUninit::uninit();
/// The config this boot runs with (the Wi-Fi network is borrowed from it).
static mut CONFIG: config::Config = config::Config::DEFAULT;
/// 23.5 KiB (6016 words): the radio's driver future lives on it. At most
/// 13.5 KiB was used after a boot with Wi-Fi up (read over SWD, 2026-11-30:
/// the stack starts zeroed); 512 bytes went to the display's pointer and
/// flips in core 1's handler (SRAM is tight: memory.x).
static CORE1_STACK: hal::multicore::Stack<6016> = hal::multicore::Stack::new();

const NVIC_ISER0: usize = 0xe000_e100;
const NVIC_ICER0: usize = 0xe000_e180;
const NVIC_ICPR0: usize = 0xe000_e280;
const NVIC_ISPR0: usize = 0xe000_e200;
const ICSR_PENDSTSET: u32 = 1 << 26;
const SYST_CSR: usize = 0xe000_e010;
const SYST_RVR: usize = 0xe000_e014;
const SYST_CVR: usize = 0xe000_e018;
const ICSR: usize = 0xe000_ed04;
const ICSR_PENDSTCLR: u32 = 1 << 25;
const IRQ_USBCTRL: u32 = 14;
const IRQ_PIO0_0: u32 = 15;
const IRQ_SIO_BELL: u32 = 26;

/// Everything core 1 runs, built on core 0. All of it small: core 0's
/// stack is tight (memory.x), so the radio's driver future is made here,
/// on core 1's.
struct Io {
    con: &'static mut console::Console,
    radio: Option<wifi::Radio>,
    sd: sd::SdService,
    /// The display runs (`video::start`): core 1 takes its NMI and the
    /// mode changes Linux asks for (`video::poll`).
    display: bool,
    /// The USB port takes keyboards once the boot messages are out.
    keyboard: bool,
    /// The USB port runs composite CDC-ECM Ethernet (`eth0`) instead of Wi-Fi.
    usb_net: bool,
    /// The I2S audio synth & mixer on PIO2 + DMA ch 6 (`sound::SoundService`).
    sound: Option<sound::SoundCfg>,
}
// SAFETY: built on core 0 before core 1 starts, then core 1's alone.
unsafe impl Send for Io {}

fn core1_loop(io: Io, sys_hz: u32) -> ! {
    flash::CORE1_UP.store(true, Ordering::SeqCst);
    if io.display {
        video::core1_start();
    }
    let mut con = Some(io.con);
    // the radio's service (and its driver future) stays in this frame
    let mut radio = core::pin::pin!(
        io.radio
            .map(|r| wifi::RadioService::new(r.run(), RADIO_BRING_UP_MS))
    );
    let mut sd = io.sd;
    let sound_buf = sound::DmaBuf::new();
    let mut sound = io
        .sound
        .map(|cfg| sound::SoundService::start(&sound_buf, cfg, sys_hz));
    let started = io::now_us();
    // wake sources for wfi; nothing is taken (PRIMASK stays set), but for
    // the display's NMI, which PRIMASK doesn't mask
    cortex_m::interrupt::disable();
    // Not the radio's PIO interrupt (the chip's data-ready line): it can
    // stay up while the driver has nothing to do, which would keep core 1 spinning
    // (from flash, through the XIP cache Linux needs). The 1 ms tick bounds
    // the radio's latency instead.
    wr(NVIC_ISER0, 1 << IRQ_USBCTRL | 1 << IRQ_SIO_BELL);
    wr(SYST_RVR, sys_hz / 1000 - 1);
    wr(SYST_CVR, 0);
    wr(SYST_CSR, 0b111); // processor clock, TICKINT, enabled
    loop {
        io::serve_park();
        let pend = rd(NVIC_ISPR0);
        let tick = rd(ICSR) & ICSR_PENDSTSET != 0;
        wr(io::DBG_PASSES, rd(io::DBG_PASSES).wrapping_add(1));
        for (bit, at) in [
            (IRQ_USBCTRL, io::DBG_WAKE_USB),
            (IRQ_PIO0_0, io::DBG_WAKE_PIO),
            (IRQ_SIO_BELL, io::DBG_WAKE_BELL),
        ] {
            if pend & 1 << bit != 0 {
                wr(at, rd(at).wrapping_add(1));
            }
        }
        if tick {
            wr(io::DBG_WAKE_TICK, rd(io::DBG_WAKE_TICK).wrapping_add(1));
        }
        wr(io::DOORBELL_IN_CLR, !0);
        wr(NVIC_ICPR0, !0);
        wr(ICSR, ICSR_PENDSTCLR);
        if let Some(c) = con.as_mut() {
            c.poll_with_net(io.usb_net);
        }
        if let Some(s) = sound.as_mut() {
            s.poll();
        }
        if let Some(r) = radio.as_mut().as_pin_mut() {
            r.poll();
        }
        if let Some(s) = sound.as_mut() {
            s.poll();
        }
        sd.poll();
        if let Some(s) = sound.as_mut() {
            s.poll();
        }
        if io.display {
            video::poll();
        }
        if let Some(c) = con.as_mut() {
            c.poll_with_net(io.usb_net);
            let t = io::now_us() - started;
            if io.keyboard
                && t > CONSOLE_KEEP_US
                && (console::out_empty() || t > CONSOLE_KEEP_MAX_US)
            {
                // the console's done: the port is a host from here
                let _ = con.take();
                keyboard_loop(radio.as_mut(), &mut sd, &mut sound);
            }
        }
        let mask_usb = con.as_ref().is_some_and(|c| c.rx_backpressured());
        sleep(io.display, mask_usb);
    }
}

/// Keyboard mode, for good: core 1's loop with the USB host in place of the
/// console. In flash (not core1.x's `core1_loop`): the host isn't a hot path.
#[inline(never)]
fn keyboard_loop<F: core::future::Future<Output = ()>>(
    mut radio: core::pin::Pin<&mut Option<wifi::RadioService<F>>>,
    sd: &mut sd::SdService,
    sound: &mut Option<sound::SoundService<'_>>,
) -> ! {
    let mut host = usbhost::Host::new();
    let mut keys = usb_host::IoKeys::new();
    let mut bus = usb_host::RpBus::new();
    let mut run = core::pin::pin!(host.run(&mut bus, &mut keys));
    loop {
        io::serve_park();
        let tick = rd(ICSR) & ICSR_PENDSTSET != 0;
        wr(io::DBG_PASSES, rd(io::DBG_PASSES).wrapping_add(1));
        if tick {
            wr(io::DBG_WAKE_TICK, rd(io::DBG_WAKE_TICK).wrapping_add(1));
        }
        wr(io::DOORBELL_IN_CLR, !0);
        wr(NVIC_ICPR0, !0);
        wr(ICSR, ICSR_PENDSTCLR);
        usb_host::poll_once(run.as_mut());
        console::ring_keep_room();
        if let Some(s) = sound.as_mut() {
            s.poll();
        }
        if let Some(r) = radio.as_mut().as_pin_mut() {
            r.poll();
        }
        if let Some(s) = sound.as_mut() {
            s.poll();
        }
        sd.poll();
        if let Some(s) = sound.as_mut() {
            s.poll();
        }
        video::poll();
        sleep(true, false);
    }
}

/// Core 1 waits for its next wake (USB, the doorbell, the tick), unless core
/// 0 is waiting for it to park. With the display on, the NMI ends a `wfi`
/// too, every eight lines: that alone goes back to sleep. When `mask_usb` is
/// true (`io::RX` is transiently full and `read_ep` is left unread for USB
/// NAK backpressure), disable `IRQ_USBCTRL` across `wfi` so the level-active
/// USB interrupt does not spin core 1; Linux's `IRQ_SIO_BELL` or the 1 ms
/// SysTick wakes it instead.
#[inline(always)]
fn sleep(display: bool, mask_usb: bool) {
    if mask_usb {
        wr(NVIC_ICER0, 1 << IRQ_USBCTRL);
        wr(NVIC_ICPR0, 1 << IRQ_USBCTRL);
    }
    let wake_mask = if mask_usb {
        1 << IRQ_SIO_BELL
    } else {
        1 << IRQ_USBCTRL | 1 << IRQ_SIO_BELL
    };
    loop {
        if io::park_requested() {
            break;
        }
        cortex_m::asm::wfi();
        let woken = rd(NVIC_ISPR0) & wake_mask != 0 || rd(ICSR) & ICSR_PENDSTSET != 0;
        if !display || woken {
            break;
        }
    }
    if mask_usb {
        wr(NVIC_ISER0, 1 << IRQ_USBCTRL);
    }
}

// ---- core 0 -----------------------------------------------------------------------

fn xip_cache_invalidate() {
    for o in (0..16 * 1024).step_by(8) {
        // SAFETY: XIP maintenance window; invalidate by set/way (op 0).
        unsafe { write_volatile((XIP_MAINT + o) as *mut u8, 0) };
    }
    fence(Ordering::SeqCst);
}

/// Hand over to Linux. Never returns.
fn boot_kernel(entry: u32, dtb: u32) -> ! {
    // SAFETY: interrupts off, NVIC quiet, MPU off, then a Thumb jump into the
    // kernel with the boot protocol registers (r0 = 0, r1 = ~0 for DT, r2 = DTB).
    unsafe {
        cortex_m::interrupt::disable();
        for i in 0..2 {
            wr(0xe000_e180 + 4 * i, !0); // NVIC ICER
            wr(0xe000_e280 + 4 * i, !0); // NVIC ICPR
        }
        wr(0xe000_e010, 0); // SysTick off
        wr(0xe000_ed94, 0); // MPU_CTRL off
        // ACTLR.EXTEXCLALL off: the HAL sets it when starting core 1, which
        // sends every LDREX/STREX to the bus. The XIP/PSRAM path has no
        // exclusive monitor, so STREX to kernel RAM would always fail (the
        // kernel spins in its first cmpxchg loop, in printk). Core 0 is the
        // only Linux CPU: the core's local monitor is enough.
        wr(0xe000_e008, rd(0xe000_e008) & !(1 << 29));
        // no stack limit: the kernel's stack is in PSRAM, below main's
        cortex_m::register::msplim::write(0);
        compiler_fence(Ordering::SeqCst);
        cortex_m::asm::dsb();
        cortex_m::asm::isb();
        core::arch::asm!(
            "bx {entry}",
            entry = in(reg) entry | 1,
            in("r0") 0u32,
            in("r1") !0u32,
            in("r2") dtb,
            options(noreturn)
        );
    }
}

/// `say`, then core 0 polls the console for a moment so it gets out
/// before core 1 runs (core 1 polls it from then on).
fn say_now(con: &mut console::Console, args: core::fmt::Arguments) {
    say(args);
    let t0 = rd(TIMERAWL);
    while rd(TIMERAWL).wrapping_sub(t0) < 30_000 {
        con.poll();
    }
}

fn say(args: core::fmt::Arguments) {
    let mut m = Msg::new();
    let _ = core::fmt::write(&mut m, args);
    ring_print(m.as_str());
    rprintln!("{}", m.as_str());
}

/// Copies core 1's SRAM code (core1.x, feature "core1-sram") from flash,
/// word by word with volatile accesses: memcpy itself is among what it
/// copies. Runs first in main, before anything in that code is called.
#[cfg(feature = "core1-sram")]
fn copy_core1_text() {
    unsafe extern "C" {
        static mut __score1_text: u32;
        static mut __ecore1_text: u32;
        static __sicore1_text: u32;
    }
    // SAFETY: the linker's bounds of .core1_text in SRAM and of its image in
    // flash, word aligned; nothing runs from it yet.
    unsafe {
        let mut d = &raw mut __score1_text;
        let mut s = &raw const __sicore1_text;
        while d < &raw mut __ecore1_text {
            d.write_volatile(s.read_volatile());
            d = d.add(1);
            s = s.add(1);
        }
    }
    cortex_m::asm::dsb();
    cortex_m::asm::isb();
}

/// Core 0's stack runs from the top of RAM down to .bss's end, and nothing
/// stops it there (memory.x). `stack_paint` fills what is free with this,
/// and `stack_used` finds how much was ever used, for the boot banner.
const STACK_PAINT: u32 = 0x5717_c0de;

fn stack_bounds() -> (usize, usize) {
    unsafe extern "C" {
        static mut __ebss: u32;
        static mut _stack_start: u32;
    }
    (&raw mut __ebss as usize, &raw mut _stack_start as usize)
}

#[inline(never)]
fn stack_paint() {
    let (lo, _) = stack_bounds();
    let sp = cortex_m::register::msp::read() as usize;
    let mut p = lo.next_multiple_of(4);
    while p + 256 < sp {
        // SAFETY: between .bss's end and well below the stack pointer:
        // free stack nothing uses yet.
        unsafe { write_volatile(p as *mut u32, STACK_PAINT) };
        p += 4;
    }
}

/// The deepest core 0's stack went, and how much there is.
fn stack_used() -> (usize, usize) {
    let (lo, hi) = stack_bounds();
    let mut p = lo.next_multiple_of(4);
    // SAFETY: as in `stack_paint`; reads only.
    while p < hi && unsafe { core::ptr::read_volatile(p as *const u32) } == STACK_PAINT {
        p += 4;
    }
    (hi - p, hi - lo)
}

#[hal::entry]
fn main() -> ! {
    boot_linux(early())
}

/// The boot up to Linux's hardware: clocks, the config, the USB console,
/// setup or the countdown, the PSRAM. Its own frame, never inlined, as
/// `boot_linux`'s is: setup runs on top of this one, and the boot after it
/// on top of `main`'s alone, so the two never share core 0's 8 KiB stack
/// (memory.x; both at once overran it into .bss and the USB console
/// stopped).
#[inline(never)]
fn early() -> Rest {
    // a stack overflow faults (UsageFault STKOF, a HardFault here) instead
    // of writing over .bss below the stack (the USB console's state)
    // SAFETY: the stack's bottom; cleared again before the kernel runs.
    unsafe { cortex_m::register::msplim::write(stack_bounds().0 as u32) };
    board::core1_hold();
    stack_paint();
    #[cfg(feature = "core1-sram")]
    copy_core1_text();
    board::bootsel_if_requested();
    boot::bootsel_if_requested();
    boot::watchdog_off();
    // 768 bytes, not the default 1 KiB: RAM is short (memory.x, core 0's stack)
    rtt_init_print!(rtt_target::ChannelMode::NoBlockSkip, 768);
    let mut pac = hal::pac::Peripherals::take().unwrap();
    let mut watchdog = hal::Watchdog::new(pac.WATCHDOG);
    // the watchdog's tick first: a watchdog reset stops it, and the
    // watchdog doesn't count without it, so a hang before init_clocks
    // (which sets it again for the crystal) would last until power-off.
    // clk_ref is the ring oscillator here: a tick of about 1-2 us.
    watchdog.enable_tick_generation((board::XTAL_HZ / 1_000_000) as u16);
    // this boot counts as failed until Linux's init says otherwise, and the
    // watchdog runs from here (boot.rs)
    let failed = boot::failed_boots();
    boot::set_failed_boots(failed + 1);
    boot::watchdog_arm();
    // Check whether Linux staged a validated RPCF config in SRAM across reset
    // (before io::init() zeroes the 16 KiB IO area). Run at safe stock 150 MHz
    // while committing the flash sector, then reboot cleanly into the new config.
    let pending_req = boot::peek_request();
    let applying_staged =
        pending_req == boot::REQ_APPLY_CONFIG || pending_req == boot::REQ_APPLY_SETUP;
    // the config first: it has the CPU speed; after failed boots, the
    // stock speed, in case the saved one is what fails
    let loaded = config::load();
    let cfg = loaded.unwrap_or_else(|_| config::defaults_from_flash());
    let cpu = if failed >= boot::FAILED_BOOTS_MAX || applying_staged {
        0
    } else {
        cfg.cpu
    };
    let preset = &board::CPU_PRESETS[usize::from(cpu)];
    let clocks = board::init_clocks(
        preset,
        cfg.qmi_max_hz(),
        board::ClockPeripherals {
            xosc: pac.XOSC,
            clocks: pac.CLOCKS,
            pll_sys: pac.PLL_SYS,
            pll_usb: pac.PLL_USB,
        },
        &mut pac.RESETS,
        &mut watchdog,
    );
    // TIMER0 out of reset (its tick comes from init_clocks' tick generation)
    let _timer = hal::Timer::new_timer0(pac.TIMER0, &mut pac.RESETS, &clocks);
    board::timer_ignore_debug_halt();
    let sio = hal::Sio::new(pac.SIO);
    // the GPIO banks out of reset; the pins are used by number from here (`pins`)
    let _ = hal::gpio::Pins::new(
        pac.IO_BANK0,
        pac.PADS_BANK0,
        sio.gpio_bank0,
        &mut pac.RESETS,
    );
    use hal::Clock as _;
    let sys_hz = clocks.system_clock.freq().to_Hz();
    let peri_hz = clocks.peripheral_clock.freq().to_Hz();

    if applying_staged {
        apply_staged_config(pending_req);
    }
    console::ring_init();
    io::init();
    flash::init();
    // the USB console, polled here until core 1 takes it over
    let usb = hal::usb::UsbBus::new(
        pac.USB,
        pac.USB_DPRAM,
        clocks.usb_clock,
        true,
        &mut pac.RESETS,
    );
    // SAFETY: the bus allocator is built once, here, before core 1 runs.
    let usb_bus: &'static UsbBusAllocator<hal::usb::UsbBus> =
        unsafe { (*addr_of_mut!(USB_BUS)).write(UsbBusAllocator::new(usb)) };
    // SAFETY: `CONSOLE` is written once here before core 1 runs, then handed
    // exclusively to core 1 via `Io`.
    let con: &'static mut console::Console =
        unsafe { (*addr_of_mut!(CONSOLE)).write(console::Console::new(usb_bus, cfg.usb_net())) };
    // the board's power switches (the RedBoard's SD card power) on before
    // setup or the boot looks at what they power
    boards::power_up(cfg.board());

    say(format_args!(
        "\nnativeboot: {} at {} MHz, {}.{:02} V\n",
        pins::chip_name(),
        sys_hz / 1_000_000,
        preset.mv / 1000,
        preset.mv % 1000 / 10
    ));
    if cfg.board != boards::GENERIC {
        say(format_args!("nativeboot: board: {}", cfg.board().name));
        for &(p, name) in cfg.board().power {
            say(format_args!(", GP{} {} high", p, name));
        }
        say(format_args!("\n"));
    }

    // setup, or the countdown. A sector tools/wifi.sh wrote (a network
    // only) boots the defaults with that network, as before setup existed,
    // so a board without a terminal still boots.
    let request = boot::take_request();
    let why = match loaded {
        Err(config::Missing::Empty) => Some(setup::Why::Empty),
        Err(config::Missing::Invalid) => Some(setup::Why::Invalid),
        _ if failed >= boot::FAILED_BOOTS_MAX => Some(setup::Why::FailedBoots(failed)),
        _ if request == boot::REQ_SETUP => Some(setup::Why::Requested),
        _ => None,
    };
    let saved = loaded.ok();
    let mut hw = setup::Hw {
        con: &mut *con,
        resets: &mut pac.RESETS,
        sys_hz,
        peri_hz,
        cpu,
    };
    let legacy = matches!(loaded, Err(config::Missing::Legacy));
    // setup never comes back: it ends in a reset (into the saved settings,
    // with no countdown, or into setup again)
    match why {
        Some(w) => setup::run(&mut hw, cfg, saved, w),
        None if request != boot::REQ_NO_COUNTDOWN
            && cfg.countdown > 0
            && setup::countdown(hw.con, cfg.countdown) =>
        {
            let w = if legacy {
                setup::Why::Legacy
            } else {
                setup::Why::Key
            };
            setup::run(&mut hw, cfg, saved, w);
        }
        None => {}
    }

    // PSRAM first: its setup puts the QMI in direct mode, when no other core
    // may fetch from flash (core 1 starts below)
    let ps = {
        let want = if cfg.psram_cs == config::CS_AUTO {
            None
        } else {
            Some(cfg.psram_cs)
        };
        let used = cfg.used_pins();
        let mut cands = [0u8; 4];
        let mut n = 0;
        for &p in &pins::CS1_PINS {
            if pins::exists(p) && used.name(p).is_none() {
                cands[n] = p;
                n += 1;
            }
        }
        match board::psram_init(want, &cands[..n], sys_hz, cfg.qmi_max_hz()) {
            Ok(p) => p,
            Err(e) => {
                say_now(
                    hw.con,
                    format_args!("nativeboot: PSRAM init failed: {:?}\n", e),
                );
                setup::run(&mut hw, cfg, saved, setup::Why::NoPsram)
            }
        }
    };
    Rest {
        con,
        cfg,
        ps,
        pio0: pac.PIO0,
        psm: pac.PSM,
        ppb: pac.PPB,
        fifo: sio.fifo,
        resets: pac.RESETS,
        sys_hz,
        peri_hz,
    }
}

/// What `early` hands the rest of the boot.
struct Rest {
    con: &'static mut console::Console,
    cfg: config::Config,
    ps: board::Psram,
    pio0: hal::pac::PIO0,
    psm: hal::pac::PSM,
    ppb: hal::pac::PPB,
    fifo: hal::sio::SioFifo,
    resets: hal::pac::RESETS,
    sys_hz: u32,
    peri_hz: u32,
}

/// Commit a config image staged by Linux at `boot::STAGED_CONFIG_ADDR` before
/// `io::init()` clears the IO region. Isolated in its own `#[inline(never)]`
/// frame so its 1 KiB buffer never sits on core 0's stack during normal boot.
/// Always ends in a clean chip reset so we never fall through into Linux stuck
/// at stock 150 MHz with stale pre-erase state.
#[inline(never)]
fn apply_staged_config(req: u32) -> ! {
    let mut img = [0u8; config::LEN];
    for (i, b) in img.iter_mut().enumerate() {
        // SAFETY: fixed SRAM handoff slot written by Linux rp2350_restart()
        // before watchdog reset; read before io::init() zeroes IO.
        unsafe {
            *b = core::ptr::read_volatile((boot::STAGED_CONFIG_ADDR + i) as *const u8);
            core::ptr::write_volatile((boot::STAGED_CONFIG_ADDR + i) as *mut u8, 0);
        }
    }
    let _ = boot::take_request();
    let mut next_req = if req == boot::REQ_APPLY_SETUP {
        boot::REQ_SETUP
    } else {
        boot::REQ_NO_COUNTDOWN
    };
    if let Ok(decoded) = setup_ui::Config::decode(&img, pins::count()) {
        // Re-encode canonical bytes (board_pins applied) before writing flash.
        decoded.encode(&mut img);
        io::init();
        flash::init();
        let ok = flash::write_config(&img).is_ok()
            && config::load().is_ok()
            && img.iter().enumerate().all(|(i, &want)| {
                // SAFETY: uncached XIP read of the board config sector.
                unsafe { core::ptr::read_volatile((0x143f_f000usize + i) as *const u8) == want }
            });
        if !ok {
            next_req = boot::REQ_SETUP;
        }
    }
    // Scrub sensitive passphrase/hash bytes from core 0's SRAM stack before reset.
    for b in &mut img {
        // SAFETY: local stack buffer.
        unsafe { write_volatile(b, 0) };
    }
    compiler_fence(Ordering::SeqCst);
    boot::set_failed_boots(0);
    boot::request_next(next_req);
    boot::reboot();
}

/// The boot from the PSRAM on: the SD card, the radio, the device tree,
/// core 1 and Linux. Its own frame, never inlined: its locals (the radio,
/// the SD card, core 1's `Io`, several KiB) must not sit under setup's
/// (`early`).
#[inline(never)]
fn boot_linux(r: Rest) -> ! {
    let Rest {
        con,
        cfg,
        ps,
        pio0,
        mut psm,
        mut ppb,
        mut fifo,
        mut resets,
        sys_hz,
        peri_hz,
    } = r;
    let resets = &mut resets;
    let mem = ps.size.min(8 << 20);
    // kernel RAM: ATRANS5 -> PSRAM 0..4 MiB, ATRANS6 -> 4..8 MiB (SIZE in 4 KiB pages)
    let pages = |b: u32| b >> 12;
    wr(QMI_ATRANS + 4 * 5, pages(mem.min(4 << 20)) << 16);
    if mem > 4 << 20 {
        wr(QMI_ATRANS + 4 * 6, pages(mem - (4 << 20)) << 16 | 0x400);
    }
    xip_cache_invalidate();
    // SAFETY: core 0, before core 1 runs; read only from here on.
    unsafe { *addr_of_mut!(CONFIG) = cfg };
    // SAFETY: as above.
    let cfg: &'static config::Config = unsafe { &*addr_of!(CONFIG) };

    // Either Wi-Fi (when enabled with a configured SSID) or composite USB
    // CDC-ECM Ethernet (in console mode when Wi-Fi is off/unconfigured) backs
    // Linux's `eth0`. PIO0 is reset before `BoardSd::new` in all paths because
    // the SD card and HDMI text stream also use PIO0.
    let wifi_active = cfg.wifi_active();
    let usb_net = cfg.usb_net();
    let creds = wifi::Creds::from_config(cfg);
    let radio = if wifi_active {
        Some(wifi::driver(
            pio0,
            resets,
            sys_hz,
            wifi::RadioPins(cfg.wifi, cfg.pio0_base()),
            creds,
        ))
    } else {
        use hal::pio::PIOExt;
        let _ = pio0.split(resets);
        wr(0x5020_0168, u32::from(cfg.pio0_base()));
        // Hold CYW43439 powered off so a warm reset doesn't leave the radio on.
        if cfg.radio() {
            pins::output(cfg.wifi[0], false);
        }
        if !usb_net {
            // Keyboard mode with Wi-Fi off: report radio absent immediately so
            // Linux's rp2350-net doesn't wait 10 s for a bring-up.
            wr(io::NET_RADIO, io::RADIO_ABSENT);
        }
        None
    };

    // the SD card, looked for now so a card that is in is there when Linux probes
    let sd = sd::SdService::new(
        sd::BoardSd::new(sd::SdPins(cfg.sd), resets, peri_hz, sys_hz, cfg.pio0_base()),
        cfg.sd_hz(sys_hz),
        mem,
    );
    let bus = match config::sd_spi(cfg.sd) {
        Some(0) => "SPI0",
        Some(_) => "SPI1",
        None => "PIO0",
    };
    let [miso, cs, sck, mosi] = cfg.sd;
    say(format_args!(
        "nativeboot: SD card ({}, MISO/CS/SCK/MOSI GP{}/{}/{}/{}): ",
        bus, miso, cs, sck, mosi
    ));
    if sd.present() {
        say_now(
            con,
            format_args!("present, {} MHz\n", board::Mhz(sd.clock() / 1000)),
        );
    } else {
        say_now(con, format_args!("none\n"));
    }

    if usb_net {
        let m = con.dev_mac();
        say(format_args!(
            "nativeboot: USB Ethernet (CDC-ECM): eth0 ({:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x})\n",
            m[0], m[1], m[2], m[3], m[4], m[5]
        ));
    } else if wifi_active {
        if let Some(c) = creds {
            say(format_args!(
                "nativeboot: Wi-Fi: joining {:?} in the background\n",
                c.ssid()
            ));
        }
    } else {
        let why = if !cfg.radio() {
            "no Wi-Fi radio on this board"
        } else if cfg.wifi_off != 0 {
            "Wi-Fi disabled"
        } else {
            "no Wi-Fi network set"
        };
        say(format_args!("nativeboot: network: off ({})\n", why));
    }

    // the device tree for Linux, before core 1 runs (the copy is in its RAM)
    let dtb_magic = u32::from_be(rd(DTB as usize));
    let k0 = rd(KERNEL as usize);
    if dtb_magic != 0xd00d_feed || k0 == 0xffff_ffff {
        say(format_args!(
            "nativeboot: no kernel/DTB in flash (kernel word {:08x}, DTB magic {:08x}); run load.sh\n",
            k0, dtb_magic
        ));
        boot::watchdog_off();
        loop {
            con.poll();
        }
    }
    // the display: its mode must be the CPU speed (not after failed boots,
    // at the stock speed), and the tree must have room for its area
    let mode = cfg.mode().filter(|m| m.cpu_khz * 1000 == sys_hz);
    let want = fdt::Want {
        display: mode.is_some(),
        keyboard: cfg.usb == config::USB_KEYBOARD,
        sound: cfg.i2s_pins().is_some(),
    };
    // PSRAM past the kernel's RAM: Linux's ATRANS high pool, if setup says so
    let high = if cfg.psram_high == config::PSRAM_HIGH_POOL {
        ps.size - mem
    } else {
        0
    };
    let tree = fdt::patch(DTB, cfg, ps.cs, mem, high, sys_hz, want);
    let display = match mode {
        Some(m) if tree.display => video::start(m, cfg.display, cfg.hdmi_pins(), sys_hz),
        _ => false,
    };
    let keyboard = display && tree.keyboard;
    let sound = match cfg.i2s_pins() {
        Some(pins) if tree.sound => {
            sound::reset_hw(resets);
            // the board's codec, if it has one, set up before the I2S
            // engine plays to it
            if let Some(c) = cfg.codec() {
                let [sda, scl] = c.i2c;
                say(format_args!(
                    "nativeboot: TLV320DAC3100 (I2C GP{}/GP{}, MCLK GP{}): ",
                    sda, scl, c.mclk
                ));
                match codec::start(&c, peri_hz, tlv320::VOLUME, || con.poll()) {
                    Ok(f) => say(format_args!("set up, DAC flags {:#04x}\n", f)),
                    Err(e) => say(format_args!("{}: no sound\n", e)),
                }
            }
            Some(sound::SoundCfg {
                pins,
                psram_size: mem,
            })
        }
        _ => None,
    };

    let io = Io {
        con,
        radio,
        sd,
        display,
        keyboard,
        usb_net,
        sound,
    };
    let mut mc = hal::multicore::Multicore::new(&mut psm, &mut ppb, &mut fifo);
    mc.cores()[1]
        .spawn(CORE1_STACK.take().unwrap(), move || core1_loop(io, sys_hz))
        .unwrap();

    say(format_args!(
        "nativeboot: PSRAM {} KiB (CS GP{}) at {} MHz, kernel RAM {} KiB at 0x11400000, high pool {} KiB; kernel {:#x}, DTB {:#x}{}\n",
        ps.size >> 10,
        ps.cs,
        ps.sck_hz / 1_000_000,
        (mem - if tree.addr == DTB { 0 } else { fdt::RESERVE }) >> 10,
        if tree.addr == DTB { 0 } else { high >> 10 },
        KERNEL,
        tree.addr,
        if tree.addr == DTB { " (unpatched)" } else { "" }
    ));
    if tree.disabled != 0 {
        let mut m = Msg::new();
        let _ = core::fmt::write(
            &mut m,
            format_args!("nativeboot: core 1 has their pins, so Linux gets no:"),
        );
        for n in fdt::disabled_names(tree.disabled) {
            let _ = core::fmt::write(&mut m, format_args!(" {}", n));
        }
        say(format_args!("{}\n", m.as_str()));
    }
    if let Some(m) = cfg.mode() {
        let [ck, d0, d1, d2] = cfg.hdmi_pins();
        if display {
            say(format_args!(
                "nativeboot: HDMI {} (CK+ GP{}, D0+ GP{}, D1+ GP{}, D2+ GP{}): Linux's console tty0\n",
                m.name, ck, d0, d1, d2
            ));
        } else if mode.is_none() {
            say(format_args!(
                "nativeboot: HDMI off: {} needs the CPU at {} MHz\n",
                m.name,
                board::Mhz(m.cpu_khz)
            ));
        } else {
            say(format_args!(
                "nativeboot: HDMI off: no room in SRAM for it (or no display node in the tree)\n"
            ));
        }
    }
    if let Some([lrc, bclk, din]) = cfg.i2s_pins() {
        if tree.sound {
            say(format_args!(
                "nativeboot: I2S audio (PIO2): LRC GP{}, BCLK GP{}, DIN GP{}, {} Hz (/dev/sound)\n",
                lrc,
                bclk,
                din,
                i2s::SAMPLE_HZ
            ));
        } else {
            say(format_args!(
                "nativeboot: I2S audio off: LRC GP{}, BCLK GP{}, DIN GP{} (DTB has no sound node)\n",
                lrc, bclk, din
            ));
        }
    }
    if cfg.root_set() && !tree.root_hash {
        say(format_args!(
            "nativeboot: root's password is set, but the device tree has no /chosen/rp2350,root-hash: Linux keeps its own\n"
        ));
    }
    if keyboard {
        say(format_args!(
            "nativeboot: the USB port takes keyboards from Linux's start: no console here until `reboot config`\n"
        ));
    }
    let (used, size) = stack_used();
    say(format_args!(
        "nativeboot: core 0 stack: {} of {} bytes used\n",
        used, size
    ));
    say(format_args!("nativeboot: starting Linux\n"));
    // give core 1 a moment to forward the banner if a terminal is open
    let t0 = rd(TIMERAWL);
    while rd(TIMERAWL).wrapping_sub(t0) < 20_000 {}
    if tree.watchdog {
        boot::watchdog_arm();
    } else {
        boot::watchdog_off();
    }
    boot_kernel(KERNEL, tree.addr)
}

/// A small stack-allocated line buffer for formatting.
struct Msg {
    buf: [u8; 192],
    len: usize,
}
impl Msg {
    fn new() -> Self {
        Msg {
            buf: [0; 192],
            len: 0,
        }
    }
    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}
impl core::fmt::Write for Msg {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let n = s.len().min(self.buf.len() - self.len);
        self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        Ok(())
    }
}

#[unsafe(link_section = ".bi_entries")]
#[used]
pub static PICOTOOL_ENTRIES: [hal::binary_info::EntryAddr; 2] = [
    hal::binary_info::rp_cargo_bin_name!(),
    hal::binary_info::rp_program_description!(c"Boot stub + I/O core (USB console or keyboards, Wi-Fi, SD, flash, HDMI text) for native Linux (Cortex-M33)"),
];
