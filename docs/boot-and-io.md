# Boot, core 1 and the I/O devices

Linux runs on core 0. Core 1 is an I/O processor: it runs the USB console,
the Wi-Fi radio and the SD card, and carries out flash writes. Both run
from one Rust binary, the boot stub (`boot/`, `nativeboot`), at the start
of flash.

## The boot stub

On core 0, the stub:

1. Reads the board config (below) and sets the clocks to its CPU speed,
   and the flash's QSPI clock to at most 116 MHz (88 MHz when the
   Flash/PSRAM clock setting is reduced).
2. Sets up the console rings in SRAM8/9 (0x20080000), the I/O area
   (0x20068000) and the USB console, which core 0 polls until core 1 takes
   it over.
3. Opens the setup screen if it has to, or counts down for a key that
   opens it.
4. Brings up the PSRAM on QMI CS1, and maps up to 8 MiB of it at
   0x11400000 through ATRANS5 and ATRANS6.
5. Looks for an SD card, and loads the Wi-Fi chip's firmware.
6. Copies the device tree into the top 16 KiB of the PSRAM with the config
   applied, and starts core 1.
7. Starts the boot watchdog, clears `ACTLR.EXTEXCLALL` and jumps to the
   XIP kernel at 0x10D80000 with r2 pointing at that copy.

Two orderings matter:

- **The PSRAM is set up before core 1 starts.** PSRAM init puts the QMI into
  direct mode, and any instruction fetch from flash during that time fails.
- **`ACTLR.EXTEXCLALL` must be clear on core 0.** The HAL's
  `Multicore::spawn` sets it, which sends every LDREX/STREX to the bus. The
  XIP/PSRAM path has no exclusive monitor, so STREX to kernel RAM would
  always fail and the kernel would hang in its first cmpxchg loop.

## Setup and the board config

One image runs on any RP2350A or RP2350B board with PSRAM, an SD card and
a CYW43439 radio. What differs from board to board is in the board
config, set in the stub's setup screen on the USB console and kept in the
4 KiB flash sector at 0x103FF000 (`boot/src/config.rs`). Nothing else
writes it: Linux's flash routine refuses that sector.

| Setting | Values |
|---|---|
| Board | Pico 2 W wiring (generic, the default) or a known board ([Boards](#boards)): picking one sets all its pins and defaults at once |
| System name | Linux's hostname, `rp2350` unless set: 1 to 32 letters, digits and hyphens. The stub gives it to the kernel (`hostname=` in the bootargs), so it is the shell prompt's, `NAME.local` over mDNS and the login prompt's. Picking a board or restoring the defaults keeps it |
| CPU speed | one of those below (set by the display's mode while the display is on) |
| PSRAM chip select | GP0, GP8, GP19 or GP47 (the pins QMI CS1 can be on), or found at boot |
| PSRAM past 8 MiB | unused (the default), or Linux's programs: on a 16 MiB chip, the upper half becomes the ATRANS high pool ([memory.md](memory.md#the-high-pool)) |
| Flash/PSRAM clock | full, up to 116 MHz (the default), or reduced, up to 88 MHz: the QMI's lines can be loud enough on some boards to cut the Wi-Fi's receive rate (at 336 MHz, reduced gives 84 MHz instead of 112) |
| SD card | MISO, CS, SCK, MOSI: any four pins, in any order (GP8–11 by default). Left and right step through the blocks of four in the SPI order (GP0–3, GP4–7, ... GP44–47), which run on that block's SPI0 or SPI1; Enter types any four, e.g. `5 2 4 3` for an SD adapter plugged straight into a header. Pins off the SPI order run on PIO0 ([SD card](#sd-card)) |
| SD card clock | Safe, Slow, Normal (the default), Fast or Super, each shown with the clock it gives at the CPU speed chosen: about 12.5 and 25 MHz (the card's default-speed mode), about 50 MHz (its high-speed mode), then overclocked for a card and wiring that take it ([SD card](#sd-card)) |
| Wi-Fi radio | none on a board without one (the Fruit Jam), or WL_ON, DIO, CS, CLK: any pins, with DIO and CLK both in GP0–31 or both in GP16–47 (PIO0 sees 32 at a time; an SD card on PIO0 has to share that window) |
| Wi-Fi network | name and WPA passphrase (none for an open network) |
| Root password | none (the default: root logs in without one), or a password typed twice, kept as its SHA-256-crypt hash only ([below](#the-root-password)). Picking a board or restoring the defaults keeps it |
| Display | off, or an HDMI mode ([HDMI display and USB keyboards](display.md)) |
| HDMI pins | the + pins of the CK, D0, D1 and D2 pairs in GP12–19 (a known board's own by default, else the DVI Sock's; `14 18 16 12` for Adafruit's 22-pin HSTX FPC and its DVI adapter). Each pair's − pin is its + pin's partner (GP12/13, 14/15, ...), driven inverted |
| I2S audio | off (the default), or `LRC BCLK DIN` for a 3-pin I2S DAC/amplifier such as a MAX98357A, or the board's own codec (the Fruit Jam's TLV320DAC3100): any three distinct pins within one 32-GPIO PIO window (GP0–31 or GP16–47); Enter types the three pins (empty turns it off). Reserved and named (`I2S_LRC`, `I2S_BCLK`, `I2S_DIN`) for Linux and passed in `/chosen/rp2350,i2s-pins` |
| USB port (Linux) | the console (always composite console + USB Ethernet; USB Ethernet backs `eth0` when Wi-Fi is off or unconfigured), or keyboards (only with the display on) |
| Setup countdown | 0–60 s, 10 by default |

Setup's **Home (/home)** line isn't part of the config. It shows what the
1 MiB `/home` flash region holds: `jffs2`, which Linux mounts, so `/home`
and `/root` are kept across reboots; `erased`; or `other data` (another
firmware's files or code). Only `jffs2` is mounted: otherwise `/home` is in
RAM. **Initialize /home** (or Enter on the line) erases the region and
writes a jffs2 cleanmarker at the start of each 16 KiB erase block, as
`flash_eraseall -j` does: an empty jffs2. It asks for `y` first unless the
region is already erased. A full erase takes about 12 seconds. Firmware
updates don't touch the region.

The sector has space reserved for options to come; it is zero now and
covered by the CRC.

### The root password

Setup keeps root's password as a SHA-256-crypt hash (`$5$`, 5000 rounds, a
16-character salt mixed from the RP2350 hardware TRNG and setup keystroke
timings: `boot/rootpw`), never the password itself. The stub hands it to
Linux in the device tree (`/chosen/rp2350,root-hash`). The kernel takes the
property out of the live tree and wipes it there, because `/proc/device-tree`
is readable by everyone, and offers the hash to root alone as
`/proc/rp2350/root_hash` (`linux/mach-rp2350/board.c`). `overlay-init`
writes it into root's `/etc/shadow` entry in the overlay. So the console,
telnet, and `crystalx-web` logins all require it; Dropbear SSH is built for
public-key logins only (`atrans/dropbear-localoptions.h`). A `passwd` lasts
until reboot, as any change outside `/home` does: each boot starts from
setup's password. With none set, root's password stays empty, as in the image.

**When setup opens.** When the sector holds no valid config (a new board
starts in setup and waits for a terminal); after two boots in a row that
didn't reach Linux's init; when Linux asked for it (`reboot config`); when
no PSRAM answers; and on any key during the countdown. Otherwise the stub
waits the countdown, then boots. A sector `tools/wifi.sh` wrote (older
images: a network only) isn't a config, but it boots the defaults with that
network, as before, so a board without a terminal keeps booting; save in
setup to replace it.

**The screen.** Setup asks the terminal for its height (the cursor's
position at the bottom right corner) when it opens, on Ctrl-L and when a
terminal connects, and takes all of it: one line a row, scrolling only
on a terminal too short for them all (resize, then Ctrl-L). A terminal
that doesn't answer is taken as 24 lines. Up and down choose a line, and
left and right change its value. Enter on Board, CPU speed, PSRAM chip select, PSRAM past 8 MiB, Flash/PSRAM clock,
SD card clock, Display or USB port opens a list of the choices (up and down, Enter to take one; a choice
whose pins something else uses says so). On the SD card pins, the Wi-Fi lines, the HDMI pins, the I2S audio pins,
the network, the root password (shown as stars, and typed twice) and the
countdown, Enter types a value. On an action, it runs it. Esc cancels, and Ctrl-L draws the
screen again. The actions find the PSRAM and test it (its chip
select, its size, and every word written and read back twice, with an
address-dependent pattern and its complement: a few seconds for 16 MiB), test the SD
card (its size, then a soak at the SD card clock: 16 MiB read in 64 runs
spread over the card, and a 1 KiB request at each run's end rewritten
with what it held and read back; it reports failed tries, and a card that
fell back from an overclock; pins the radio or the PSRAM has are
refused), test the radio (it powers the chip and reads its bus test word,
0xFEEDBEAD), test I2S audio (plays a continuous 1000 Hz Philips I2S sine
wave at 32 kHz on the configured LRC, BCLK and DIN pins until any key is
pressed), initialize `/home` (above), save, revert to the saved settings (dropping what was
changed on the screen), restore the defaults (the board's), reboot, and reboot to setup. Saving checks the config first:
no pin used twice, the SD pins on one SPI block, a passphrase of 8 to 63
characters; it stays on the screen and says whether it worked. Setup
doesn't go on to boot Linux: Reboot resets the whole chip into the saved
settings (skipping the countdown, at the saved CPU speed), and Reboot to
setup opens setup again, as `reboot config` does. Both ask for a y first if
the screen has changes that aren't saved.

### Boards

The Board line sets a board's pins and defaults in one go (the network is
kept); left and right don't change it, only its list. A known board's
pins are its wiring: setup dims their lines and won't change them, and a
saved config takes them from the board when it loads. The HDMI pins are the
exception: a board's own are only where they start (setup shows them as
`Board (...)`, the first choice in their list), so its lanes can be tried in
another order or polarity. What the board
doesn't have stays settable: on a board with no SD slot or HSTX connector,
the SD card's and the HDMI pins are wherever the card or adapter is
wired. The generic board's pins can all be changed. The board stays in the config (`boot/setup-ui/src/boards.rs`,
shared by the stub's setup and Linux's `config`) and
also decides what the config's pins don't: power switches core 1 turns on
at the start of the boot and keeps from Linux, the audio codec the stub sets
up ([I2S audio](#i2s-audio)), where Linux's I2C0, I2C1 and SPI0
are, the device tree's `model`, and names for the board's other pins in
`gpio-line-names`. One kernel and device tree serve every board: the stub
rewrites the tree for it ([fdt.rs](../boot/src/fdt.rs)).

| | Pico 2 W wiring (generic) | SparkFun IoT RedBoard RP2350 | Pimoroni Pico LiPo 2 XL W | Adafruit Fruit Jam |
|---|---|---|---|---|
| PSRAM CS | found at boot | GP47 | GP47 | GP47 |
| SD card | GP8–11 (SPI1) | GP8–11 (SPI1), card detect on GP2 (low: a card) | no slot: settable (GP8–11 at first) | GP34–36, 39 (SPI0), card detect on GP33 (low: a card) |
| Wi-Fi WL_ON, DIO, CS, CLK | GP23, 24, 25, 29 | GP24, 38, 36, 37 | GP23, 24, 25, 29 | none: its ESP32-C6 has no driver, so `eth0` is USB Ethernet |
| HDMI CK+, D0+, D1+, D2+ | DVI Sock: 14, 12, 18, 16 | Adafruit HSTX FPC: 14, 18, 16, 12 | no connector: settable (DVI Sock at first) | DVI port: 13, 15, 17, 19; the display on (640x480) at first |
| I2S audio LRC, BCLK, DIN | settable (off at first) | settable (off at first) | settable (off at first) | GP27, 26, 24: the TLV320DAC3100 (headphone jack and speaker), its MCLK on GP25 |
| Power switch (core 1, high) | none | GP7: the 3.3V_P regulator (SD card, Qwiic port and its pull-ups, RGB LED) | none | GP22: PERIPH_RESET (the codec and the ESP32-C6) |
| Linux I2C0 SDA, SCL | GP4, 5 | GP4, 5 (Qwiic, the MAX17048 fuel gauge at 0x36) | GP4, 5 (Qw/ST) | GP20, 21 (STEMMA QT, and the codec at 0x18) |
| Linux I2C1 SDA, SCL | GP6, 7 | GP30, 31 (header D4, D5) | GP2, 3 | GP6, 7 (header D6, D7) |
| Linux SPI0 RX, CS, SCK, TX | GP16–19 | GP20–23 (header D12, D10, D13, D11) | GP32–35 (the SP/CE connector) | none: SPI0 is the SD card's |
| Linux ADC | GP40–47 | GP40–46 (A0–A5, and GP46: the input voltage × 10/51.2); GP47 is the PSRAM's | GP40–46 (GP40–42 joined to GP26–28 through 1 kΩ, the header's A0–A2; GP43: the battery ÷ 3); GP47 is the PSRAM's | GP40–46 (A0–A5, and GP46: the ESP32-C6's CS); GP47 is the PSRAM's |
| Other pins, named for Linux | | GP3 RGB_LED (WS2812), GP6 BATT_ALERT, GP25 STAT_LED, GP26 5V_SRC, GP27 BATT_PWR, GP39 USER_BTN (low: pressed) | GP30 USER_SW (the BOOT button, low: pressed), GP36 SPCE_BL (SP/CE PWRKEY/BL), GP43 VBAT_SENSE | GP0 BUTTON1, GP4 BUTTON2, GP5 BUTTON3, GP29 LED, GP32 NEOPIXEL, GP33 SD_DETECT; unused: GP1, 2, 11 (USB-A host D+, D−, 5 V), GP3, 8, 9, 23, 28, 30, 31, 46 (the ESP32-C6), GP37, 38 (SD DAT1, DAT2) |

Select **Adafruit Metro RP2350 + RM2 Rev D** for a Metro fitted with
16 MiB PSRAM and the Rev D through-hole shield. The preset enables the
upper 8 MiB pool with PSRAM CS on GP47. The SD slot uses SPI0 (MISO,
CS, SCK, MOSI on GP36, 39, 34, 35), leaving no SPI0 for Linux. The RM2
uses GP4, 6, 5, 7 for WL_ON, DIO, CS, CLK. Linux gets I2C0 on GP20/21
and I2C1 on GP2/3. The display starts off with the Adafruit HSTX pinout.
For an external I2S amplifier, the tested LRC, BCLK, DIN pins are GP10,
9, 8. Audio starts off.

A custom build can start setup on Metro when there is no valid saved
configuration. After building Linux, run
`STUB_CARGO_FLAGS="--features metro-rm2" ./load.sh`. The release image
keeps the generic default. Saved settings take precedence in both builds.

The RedBoard's pins are from SparkFun's schematic
([SparkFun_IoT_RedBoard-RP2350](https://github.com/sparkfun/SparkFun_IoT_RedBoard-RP2350),
`Hardware/`). Its USB-C port is a device port only: for USB keyboards it
needs a hub that powers it.

The Pico LiPo 2 XL W's are from Pimoroni's
[schematic](https://cdn.shopify.com/s/files/1/0174/1800/files/Pimoroni_Pico_LiPo_2_XL_W_Schematic.pdf)
and [pinout](https://cdn.shopify.com/s/files/1/0174/1800/files/ppico_lipo_2_xl_w_pinout_diagram.pdf).
Its user LED is the radio's WL_GPIO0, not a pin of the RP2350. An SD card
on GP4–7 (SPI0) takes the Qw/ST port's pins and SPI0, so Linux's I2C0 and
SPI0 go off; on GP8–11 (SPI1) both stay. No 6-pin SD adapter (GND, MISO,
CLK, MOSI, CS, 3V3) fits the header as it is, as GND is every fifth pin:
plugged into pins 4–8 with GND on pin 8 and its 3V3 pin off the header and
wired to 3V3 (pin 36), it is CS GP2, MOSI GP3, CLK GP4, MISO GP5, SD pins
`5 2 4 3`, on PIO0 (Linux's I2C0 and I2C1 go off).

The Fruit Jam's are from CircuitPython's board definition
([adafruit_fruit_jam](https://github.com/adafruit/circuitpython/tree/main/ports/raspberrypi/boards/adafruit_fruit_jam)).
It has no CYW43 radio: the Wi-Fi lines are locked at none and the network
is USB Ethernet. Its USB-A ports are PIO-USB, which nothing drives: the
USB-C port is the console and USB Ethernet. Its audio
can be turned off in setup (Enter on the I2S audio line), which leaves
GP24–27 to Linux.

**ADC channels.** When core 1 has some of GP40–47 (a PSRAM chip select on
GP47), the stub clears their bits in the ADC node's `raspberrypi,channels`;
the driver leaves those pins alone and has no `in_voltage` file for them.
The ADC goes off only when core 1 has all its pins.

**Failed boots.** POWMAN's scratch registers survive the watchdog's chip
resets (`boot/src/boot.rs`). The stub counts each boot as it starts; Linux
zeroes the count when `/sbin/overlay-init` writes `/proc/rp2350/boot_ok`.
The watchdog, at its longest (about 16.7 s), runs from the stub's start,
fed while the countdown and setup wait, so a CPU speed that hangs the stub
itself resets the board too. Before it starts Linux the stub starts the
watchdog again if the device tree has `/chosen/rp2350,boot-watchdog` (and
stops it if not), and `linux/mach-rp2350/board.c` feeds it once a second
until `boot_ok`, then stops it. The kernel feeds it for two minutes at
most, so a boot that hangs or panics, or never gets to `boot_ok`, resets
the board and counts as a failed boot. At two, setup opens, with the clocks
at the stock 150 MHz in case the saved speed is what fails; setup's Reboot
goes back to the saved speed.

**`reboot config`.** `/sbin/reboot` is a script that writes `config` to
`/proc/rp2350/next_boot` before it runs BusyBox's reboot; the next boot
opens setup. `reboot(2)` with `LINUX_REBOOT_CMD_RESTART2` and `"config"`
does the same. Setup is always on the USB console, even when the USB port
takes keyboards under Linux. `reboot bootsel` (or `"bootsel"`) asks the
stub to go straight to the bootrom's USB BOOTSEL mode instead.

**Saving from Linux.** `config` stages a 1024-byte image in the kernel
through `/proc/rp2350/config`. On `reboot` or `reboot config`, Linux holds
core 1 in reset while copying the image over the first network transmit
slot at `0x2006a000`, then releases it into the boot ROM's launch wait.
If either reset check times out, Linux requests setup and skips the flash
update. Otherwise the stub validates the image before clearing the I/O
area, writes and verifies the config at 150 MHz, then resets again to
boot Linux or open setup. To check that a save took effect, change the
countdown and read it back after reboot. Before reboot, the proc file
returns the staged copy.

**What Linux is told.** The stub copies the device tree from flash into
the top 16 KiB of the PSRAM, which the memory node then leaves out
(`boot/src/fdt.rs`), and changes in it: every `clock-frequency` to the CPU
speed; the memory size to the PSRAM's (at most 8 MiB); `gpio-reserved-ranges`
and `gpio-line-names` to core 1's pins (`PSRAM_CS`, `SD_MISO`, ..., `WL_CLK`)
and those of the Linux peripherals that stay on; and `status = "disabled"`
on i2c0, i2c1, spi0 or the ADC when core 1 has one of their pins, or SPI0
for the SD card. On an RP2350A, GP30–47 are reserved and the ADC is off.
The boot banner lists what was turned off. With the HDMI display on, it
also turns on the display (and keyboard) nodes, takes the display's 172 KiB
from `sram-text`, and adds `tty0` to the kernel's consoles
([display.md](display.md#what-linux-sees)).

### CPU speed

| Setting | Core voltage | Flash and PSRAM clock |
|---|---|---|
| 150 MHz (stock) | 1.10 V | 75 MHz |
| 200 MHz | 1.10 V | 100 MHz |
| 250 MHz | 1.15 V | 83 MHz |
| 300 MHz | 1.15 V | 100 MHz |
| 348 MHz | 1.30 V | 116 MHz |
| 336 MHz (HDMI) | 1.20 V | 112 MHz |

336 MHz is the display's (every mode's pixel clock is 336 MHz over the
HSTX's divider and 5): setup lists it between 300 and 348 MHz, marked "for
HDMI". It has booted Linux to login on the board in each display mode,
with the radio and the SD card in use.

The flash and the PSRAM run at clk_sys over the smallest divider that
gives at most 116 MHz (88 MHz with the reduced Flash/PSRAM clock); the flash's read delay is at least 5.7 ns at each
speed (`board.rs`). Each of the first five settings was tested on the board, set and saved
through the setup screen: Linux booted to login with the SD card, swap
and Wi-Fi up, and:

| Setting | BogoMIPS | md5sum of 10 MB from /dev/zero | 10 MB read from the SD card |
|---|---|---|---|
| 150 MHz | 99.7 | 5.18 s | 4.77 s |
| 200 MHz | 133.0 | 3.96 s | 3.53 s |
| 250 MHz | 166.3 | 4.20 s | 4.13 s |
| 300 MHz | 199.1 | 3.54 s | 3.39 s |
| 348 MHz | 231.0 | 3.09 s | 3.32 s |

348 MHz used to run at 1.20 V. That held on the Pico 2 W, but on a
SparkFun IoT RedBoard RP2350 it corrupted the kernel's stack within a
minute of copying files over ssh onto the SD card: an oops in a dropbear
`clock_gettime` (return address 0, `put_timespec64`), or a hang that took
core 1 with it. It did so with the reduced Flash/PSRAM clock too, and not
at 150 MHz. At 1.30 V, the most the regulator gives without unlocking
higher voltages, the same load (18 MB tar over ssh onto the card, again and
again, with ssh sessions reading the card meanwhile) ran clean.

Most of what the system does waits on the flash and the PSRAM, so 250 MHz
(at 83 MHz on the QSPI bus) is slower than 200 MHz (at 100 MHz).

The M33 needs no CPU support patches in the kernel: upstream 6.12 already
identifies it (`__v7m_cm33_proc_info`). The kernel side of the machine is
`linux/mach-rp2350` and `linux/drivers/rp2350`, added to a stock 6.12 tree
by `linux/apply.sh`.

## Core 1

Core 1 loops over the USB console, the radio and the SD card. It sleeps in
`wfi` between passes and wakes on USB, on a doorbell from core 0 (SIO
doorbells, `SIO_IRQ_BELL`) or on a 1 ms tick. Core 0 gets doorbell IRQ 26
back when a frame has arrived or a request is done. The layout of the I/O
area they share is `linux/drivers/rp2350/rp2350-io.h`, mirrored in
`boot/src/io.rs`.

A PIO interrupt is not a wake source: the cyw43 driver leaves PIO0's IRQ
pending, which would keep core 1 spinning.

With the HDMI display on, core 1 also takes DMA_IRQ_0 as its NMI and draws
scanlines in it, whatever the loop is doing (asleep, parked or in the
radio's driver); a wake from the NMI alone goes back to sleep. With the USB
port taking keyboards, the loop polls a USB host in place of the console
once the boot messages are out ([display.md](display.md)).

With the feature `core1-sram` (the default), core 1's hot code runs from
SRAM instead of through the XIP cache: the SD path, the USB console's hot
polling path (one-time USB enumeration stays in flash), the loop, the audio
synth's per-sample path (`Synth::render`, `Opl2::sample`, and its `LOGSIN`/
`EXP2` tables), `mem*` and the radio's poll (with the cyw43 driver's runner
inlined into it), about 27 KB (`core1.x`, copied by `main`). The rest of the
Wi-Fi driver (bring-up and joins, about 10 KB of code) stays in flash.

That SRAM is shared with `.data`, `.bss` (core 1's 24 KiB stack among it)
and core 0's stack, which runs from the top of RAM down to the end of
`.bss` with nothing to stop it. Core 0 builds the radio's driver future
on it, about 6.3 KiB. `memory.x` fails the link if less than 8 KiB is
left. When core 0 overruns it, it overwrites `USB_BUS` and core 1 panics
in usb-device ("alloc_ep failed: EndpointOverflow", in the RTT buffer)
with no console. A change that makes rustc inline more into
`core1_loop` can grow `.core1_text` by kilobytes, so check its size.
`STUB_CARGO_FLAGS=--no-default-features ./load.sh` builds the stub with all
of core 1's code in flash.

### Console and USB Ethernet

The USB port in console mode enumerates as a composite CDC-ACM serial port
(`/dev/cu.usbmodemnative1` on a Mac) plus a CDC-ECM Ethernet adapter
(`boot/src/usb_ecm.rs`). The serial port backs the kernel's tty, console and
earlycon over the SRAM rings (`rp2350-ringcon.c`, `ttyRC0`); opening it at
1200 baud and then closing it reboots the board into BOOTSEL (`load.sh` uses
this).

When Wi-Fi is turned off in setup (or no Wi-Fi network is configured), core 1
keeps the radio powered off and bridges Ethernet frames directly between the
USB CDC-ECM bulk endpoints and `rp2350-net.c` (`eth0`) using per-chip MACs
derived from RP2350 OTP `CHIPID`. If no DHCP server answers on USB Ethernet,
`udhcpc` assigns an `arping`-probed RFC 3927 `169.254.x.y/16` link-local
address so `ssh root@rp2350.local` works over USB without host configuration.
When Wi-Fi is enabled with a configured network, USB Ethernet reports link
disconnected so the host leaves the USB interface inactive and Wi-Fi backs
`eth0`. When the USB port takes keyboards there is no USB console or USB
Ethernet under Linux (the HDMI display is the console): `reboot bootsel` or
`reboot config` brings setup back.

### Wi-Fi

`boot/src/wifi.rs` runs the CYW43439 with the `cyw43` driver, polled
without an executor. Its bus is a port of embassy's `cyw43-pio` to
rp235x-hal on PIO0, with the CPU feeding the PIO's FIFOs where the original
uses DMA.

- It joins the network in the board config (set in setup), and rejoins
  when the link goes down.
- Ethernet frames go to and from `rp2350-net.c` (`eth0`) through two rings
  of four slots in the I/O area.
- **Receive backpressure.** The cyw43 driver reads every frame the chip
  has waiting in one pass, but its channel holds four and it drops the
  rest. Access points send bursts of more than four frames, so TCP into
  the board lost frames on every window and backed off: about 500 KiB/s,
  with a hundred out-of-order segments per 2 MB. `PioSpi` now hides "F2
  packet available" in the status word while the channel is full
  (`rx_gate`), and the chip keeps the frames until there is room. If Linux
  leaves its ring full for 200 ms (eth0 down), core 1 throws frames away
  instead, so the chip's events and ioctl replies still get through. The
  driver's `receive` needs a free transmit slot too, so while the transmit
  side is full core 1 can't see the channel; then the gate stays open, as
  the transmit side drains only on the credit that comes with what is
  read. `/sys/class/net/eth0/radio_stats` counts data frames read, polls
  that left a frame in the chip, and frames thrown away.
- **Transmit** is scatter-gather with checksum offload, both done by
  `rpnet_xmit` on core 0. It gathers the frame's pieces into its ring slot
  (SRAM) and sums the TCP/UDP checksum over that copy. Without these
  features the stack's software GSO copied every segment out of the
  socket's buffer again, PSRAM to PSRAM, with its checksum: a fifth of core
  0's time when sending at full rate. A byte sent is now copied twice on
  core 0, from the user into the socket's buffer (PSRAM) and into the ring
  slot (SRAM).
- `/sys/class/net/eth0/joins` counts joins; writing to `.../rejoin` forces
  one.
- **Core 1 must keep up with the bus.** If polling falls behind, the RX FIFO
  fills and the `in` that completes a word stalls with the clock high,
  after the chip, in high-speed mode, has already moved on to the next bit.
  The word's last bit then comes back as the next word's first, and frames
  arrive corrupted. So `PioSpi::read` and `write` run from SRAM, where core
  0's use of the XIP cache can't slow them. The last two words of
  `/sys/class/net/eth0/core1_stats` count word reads that found the FIFO
  full (it should stay 0) and words read.

### USB Ethernet adapter (keyboard mode)

> **On a board: a Realtek RTL8152 (CDC-ECM), about 480 KB/s down.** The
> ASIX side is transcribed from Linux's `asix` driver and runs only in
> `cargo test -p usbhost`, against a fake of the adapter, as do the
> CDC-ECM side and the Realtek switch. An AX88179B (USB 3) was never seen
> by the board's hub.

When the USB port takes keyboards, a USB Ethernet adapter can be plugged
in with them (on the hub). One at a time is taken:

- **CDC-ECM:** any adapter with a CDC-ECM configuration
  (`usbhost::desc::parse_ecm`). Realtek's RTL8152/8153 and ASIX's
  AX88179 have one besides their vendor configuration.
- **Realtek RTL8152 in driver-CD mode:** an RTL8152 adapter first shows
  itself as a CD of Windows drivers (0bda:8151, or 0bda:8152 with a
  mass-storage interface). Core 1 sends it the mass-storage command that
  ChromeOS's mist sends (`REALTEK_CD_SWITCH` in
  `boot/usbhost/src/host/net.rs`), and it comes back as 0bda:8152, an
  adapter with a CDC-ECM configuration.
- **ASIX AX88772, AX88772A, AX88772B** (USB 2.0 10/100), which have only
  ASIX's protocol (`usbhost::asix`, `boot/usbhost/src/host/net.rs`).
  They are known by their USB IDs, the ones Linux's driver takes as
  these chips. The bring-up follows Linux's driver: `ax88772_bind`, then
  `ax88772_hw_reset` or `ax88772a_hw_reset` by chip code. The PHY is
  told to autonegotiate 10 and 100 Mb/s with pause. The link comes on the
  interrupt endpoint, and its speed and duplex (read over MDIO) set the
  medium mode. Each frame has a 4-byte length header. Going out, a frame
  that would fill its last packet gets 4 bytes of padding instead of a
  zero-length packet. Coming in, frames are packed several to a 2 KiB
  transfer, each padded to an even length, and are parsed as a stream
  across packets. A header that doesn't check out skips the rest of its
  transfer.

USB 3 adapters must fall back to USB 2: the AX88179B behind a USB 3 hub
never did. The port runs at full speed, so expect about 1 MB/s at best.

- **While the adapter's cable has a link, it carries `eth0`** in place of
  Wi-Fi (`io::WIRED`). Wi-Fi leaves its network meanwhile: eth0 keeps
  Wi-Fi's MAC address, and an access point that still had the board
  joined would send the board's unicast frames over the air. When the
  link goes, or the adapter does, Wi-Fi joins again and has the rings.
- **Each change of hands** shows Linux the link down for 2 s
  (`HANDOVER_US` in `boot/src/usb_host.rs`). S41linkwatch then has
  udhcpc ask for a lease again, so Linux gets an address on the new network.
- **Linux keeps its MAC address** (Wi-Fi's). An ASIX adapter takes it
  as its own once Wi-Fi has published it. A CDC-ECM adapter (or an
  ASIX one that came first) is put in promiscuous mode, and core 1 drops
  unicast frames to any other address. On a board without Wi-Fi, eth0 takes the adapter's own
  address (`NET_RADIO` becomes `RADIO_USB`). `ifup eth0` is then needed
  once the adapter is in, as eth0 found no network at boot.
- **Frames are streamed packet by packet** between the adapter's bulk
  endpoints and the ring slots. Bulk transfers run on EPX, which is
  shared with control transfers, and core 1 waits for each packet
  instead of yielding (`BULK_SPIN_US`). A bulk IN stops at the
  adapter's first NAK (the RP2350's `NAK_POLL.STOP_EPX_ON_NAK`), so
  polling an idle adapter costs one token, and nothing is lost. While
  Linux's receive ring is full, the frames wait in the adapter (an ASIX
  frame packed after another in its transfer is dropped instead). A
  packet in that fails takes the rest of its frame with it; a packet
  out that fails is sent again, up to 3 tries, before its frame is
  dropped. Each pass of core 1's loop moves at most 32 packets each way.
- `/sys/class/net/eth0/transport` reads `ethernet` while the adapter
  carries eth0 (`NET_WIRED`).

### SD card

`boot/src/sd.rs` runs the card on SPI1 at 43.5 MHz with the `sdcard` crate
(`boot/sdcard`: commands with CRCs, retries, insertion and removal). It
takes one request at a time from `rp2350-sd.c` (`mmcblk0`), up to 64 KiB in
up to 8 buffers, and checks for a card being inserted or removed about once
a second.

- **Writes** are sent straight from Linux's buffers in PSRAM, through the
  XIP cache both cores share, so no copy and no cache maintenance are
  needed. The CRC16 of each block is computed from each byte as it is sent
  (`SdBus::send_block`), not from memory before or after: a process woken
  during its own swap-out, or the page cache, can change the memory under
  the transfer, and a CRC over different bytes makes the card refuse the
  block.
- **Reads never write PSRAM.** At each switch between ATRANS processes,
  Linux cleans and invalidates the XIP cache by set/way, two operations per
  line, and a line core 1 wrote between them would be lost. So a read's
  blocks go to three 512-byte slots in the I/O area. Core 1 hands each one
  over with its destination and CRC16, and `rp2350-sd.c`'s interrupt copies
  it out (`memcpy_fromio`) and checks the copy against the CRC
  (`mismatch`). Core 1 fills a slot only once Linux has copied it, so the
  card waits with its clock stopped. Only core 0 dirties PSRAM lines, so the
  flush can't lose any. Core 1 still reads PSRAM to send writes; dropping a
  clean line loses nothing.
- **Clock.** The card takes high-speed mode (CMD6), so the driver asks for
  50 MHz. The PL022 divides clk_peri (= clk_sys, 348 MHz) by an even
  prescaler times an integer, so it runs at 43.5 MHz; the next step up,
  58 MHz, is over the card's limit. The bus's ceiling is then 5.4 MB/s.
- **Clock setting.** The SD card clock setting picks the cycles of
  clk_sys a bit takes (`sd::level_hz`). Safe and Slow: at most 12.5 and
  25 MHz, without high-speed mode. Normal: at most 50 MHz. Fast: a cycle
  shorter than Normal on PIO0, two on a PL022 (its count is even). Super:
  the shortest bit, with SCK low and high each at least 5.5 ns (the card
  asks for 7 at 50 MHz). Setup shows each one's clock:

  | CPU | Normal | Fast | Super |
  |---|---|---|---|
  | 150 MHz, PIO0 / PL022 | 50 / 37.5 | 50 / 75 | 50 / 75 |
  | 250 MHz | 50 / 41.7 | 62.5 / 62.5 | 62.5 / 62.5 |
  | 336 MHz | 48 / 42 | 56 / 56 | 84 / 84 |
  | 348 MHz | 49.7 / 43.5 | 58 / 58 | 87 / 87 |

  Above 50 MHz it is an overclock. Normal at 150 MHz on PIO0 is a 3-cycle
  bit, SCK low for 6.7 ns where the card asks for 7. On PIO0, above 70 MHz the bus reads
  MISO a clk_sys cycle after SCK rises (below). Commands and written blocks
  carry CRCs the card checks (CMD59), and read blocks CRCs the driver
  checks, so a clock too fast shows up as failed tries, not bad data; the
  responses carry none, and a misread one fails the try too. After 3
  failed tries overclocked, of any kind, the card runs at Normal until
  the next boot (`OVER_LIMIT` in sdcard), and the request they hit gets
  fresh tries. The 6-pin adapter on the Pico LiPo 2 XL W (PIO0, a 32 GB
  card) runs at Super, 84 MHz, and at 84 MHz reading on the rising edge
  fails (garbled responses): 84 MHz is 11.9 ns a bit, under the card's
  output delay plus the pads'; at 67.2 MHz it works. The RedBoard's own
  slot (SPI1, at 348 MHz) runs the same card at every setting up to
  Super, 87 MHz, the PL022 reading as it does in spec.
- **Requests.** Sequential reads become multi-block commands (CMD18 +
  CMD12) of up to 64 KiB.
- **Busy time.** The card's busy time after a write is deferred: the next
  command waits it out. Between the blocks of a multi-block write it must be
  waited out in SPI mode.
- **CRC16** is folded into the transfer loops, with its table in SRAM.
- **Any pins.** When MISO, SCK and MOSI aren't an SPI block's RX, SCK and
  TX pins, the bus runs on PIO0's state machine 2 instead (the radio has 0,
  the display 1), with a three-instruction program at 20–22: `out` with
  SCK low, then `in` and a `nop` with SCK high. The `in` reads MISO as SCK
  rises (the input synchroniser bypassed), as the PL022 does. Later in
  the high half would read the next bit from a card in high-speed timing,
  which changes MISO up to 14 ns after a rising edge but holds the old bit
  for only 2.5 ns. Above 70 MHz, the `nop` goes first, so MISO is read a
  clk_sys cycle (3 ns) after SCK rises: the round trip, SCK out to MISO
  back, is longer than that. The same bytes go through its FIFOs, paced
  by its DREQs for the same DMA and CRC sniffing. The program's delays are
  set for the speed: a bit is a whole number of clk_sys cycles, at least 3
  (one low, two high), and unlike the PL022's it may be odd, so it gets
  closer to 50 MHz (48 MHz at 336 MHz, where the PL022 runs at 42; 50 at
  150 MHz, where the PL022 runs at 37.5). The CS is
  a GPIO either way. Its pins must sit in PIO0's window of 32 GPIOs with
  the radio's (setup checks). The radio is set up before the card, as
  setting it up resets PIO0.

`/sys/bus/platform/devices/20068000.sd/stats` has three lines:

1. requests, the time core 1 spends in them (`busy_us`), the bytes, the
   time spent moving data blocks on the bus (`xfer_us`), and `clock`, the
   rate the bus really runs at (lower after a fallback);
2. the error counters: CRC errors (`crc`, both ways), written blocks the card
   refused (`rejects`), waits that ran out (`timeouts`), requests that failed
   every try (`failed`), card initialisations, the longest busy wait, the
   last error (kind | byte << 8, sd.rs `err_code`), and requests refused for
   their buffers (`bad`);
3. the read slots: blocks that waited for a free slot (`slot_waits`), copies
   that didn't match the block's CRC (`mismatch`, which should stay 0), and
   slots that named no buffer of the request (`bad_dest`).

Throughput is in [performance.md](performance.md). DMA for SPI1 and two
requests in flight would go further; neither is built.

### Flash writes

Linux can't erase or program the flash it is executing from.
`rp2350-flash.c` calls a routine of the stub's in SRAM (`flash.rs`), with
interrupts off. That routine parks core 1 in SRAM, runs the boot ROM's
erase or program, restores the QMI's XIP setup (the ROM overwrites it:
[qmi-atrans.md](qmi-atrans.md)), and returns. While parked waiting on an SD
read slot, core 1 still answers the park request.

- It writes only `/home` (0x10100000–0x101FFFFF) and a scratch region
  (0x10FF0000–0x10FFFFFF). The board config sector is written only by
  the stub's setup screen, before Linux runs. Setup also uses the routine
  to initialize `/home`.
- A 4 KiB erase stalls the whole system for about 45 ms. The `stats` file
  in the flash device's sysfs directory has the longest stall.

### I2S audio

When I2S pins (`LRC`, `BCLK`, `DIN`) are configured in setup, core 1 runs
`boot/src/sound.rs` (`boot/synth`) on PIO2 SM0 + DMA channel 6, streaming
32 kHz 16-bit stereo Philips I2S out of a 2048-byte ring buffer (two 8 ms
halves) through a ~20 Hz DC-blocking high-pass filter, while disabling
Linux's `/dev/pio2` node and enabling `sound@20068300`
(`linux/drivers/rp2350/rp2350-sound.c`). After about 1 s of silence, core 1
halts PIO2 SM0 and DMA with all three lines low so amplifiers such as the
MAX98357A drop into standby until the next sound command arrives.

A board with an I2C codec (the Fruit Jam's TLV320DAC3100) needs it set up
first: core 0 does it at boot, before it starts core 1 and the sound engine
(`boot/src/codec.rs`, the register sequence in `boot/tlv320`), and setup's
I2S test does it before its tone (with the DACs at 0 dB, not −20). The
codec's MCLK is the 12 MHz crystal on a GPOUT clock pin; its PLL makes
32 kHz from it exactly, and the PIO's BCLK is in step with it. It drives
the headphone jack and the speaker, the DACs' volume at −20 dB. The stub
then lets go of the codec's I2C pins: they are Linux's I2C0.

The boot log says how it went. Before any register it checks that MCLK
toggles on its pin and that SDA and SCL are high; then it writes the
sequence, and reads DAC flag register 1 (page 0, 0x25) until both DACs are
powered, which they are only with MCLK and the PLL running:

```
nativeboot: TLV320DAC3100 (I2C GP20/GP21, MCLK GP25): set up, DAC flags 0xNN
```

(bits 7 and 3 the left and right DACs, 5 and 1 the headphone drivers, 4
the speaker's).

A failure names the register it was on, the I2C controller's abort reasons
(`TX_ABRT_SOURCE`: bit 0, no ACK at the address; bit 3, a data byte not
ACKed; bit 12, arbitration lost) and the lines' levels, e.g.
`no ACK at its address (still in reset? not on these pins?) at page 0
register 0x00, TX_ABRT_SOURCE 0x1, SDA 1, SCL 1: no sound`. Under Linux
the codec is on `/dev/i2c-0` (`i2c-tools`); the stub leaves it on page 0:

```
i2cdetect -y 0              # 0x18 answers?
i2cget -y 0 0x18 0x25       # DAC flags: 0x80/0x08 left/right DAC, 0x20/0x02 HPL/HPR, 0x10 speaker
i2cget -y 0 0x18 0x2c       # 0x80/0x40: HPL/HPR short circuit (sticky)
i2cset -y 0 0x18 0x41 0x00; i2cset -y 0 0x18 0x42 0x00   # DACs to 0 dB
```

Linux exposes `/dev/sound` (`extras/lib/rp2350-sound.h`), owned by one
process at a time:

- **8 waveform voices** (square, sine, triangle, saw, LFSR noise) with
  frequency slide, linear decay, and duration.
- **9-channel YM3812 (OPL2) FM synth**, plus a 700 Hz IMF music sequencer,
  a 140 Hz AdLib SFX sequencer, and a 140 Hz PC Speaker sequencer.
- **8-channel resampling PCM mixer** (U8 mono, S16 mono/stereo, linear
  interpolation, L/R panning, looping) backed by up to 64 uploaded sample
  slots (512 KiB pool cap in kernel PSRAM).
- **Shell writes**: `echo "tone 440 250" > /dev/sound`,
  `echo "vol 80" > /dev/sound`, `echo stop > /dev/sound`.

## Startup

The kernel mounts the squashfs (`root=/dev/mtdblock1`) and runs
`/sbin/overlay-init`, a script for the FDPIC busybox's hush, which:

1. Mounts the xip romfs at `/xip`, checks that its stamp matches the root
   filesystem's `/etc/xiprom.stamp`, and binds each file listed in
   `/etc/xiprom.list` over its path on the squashfs. With a stale or
   missing romfs the files in the squashfs are used.
2. Puts a 1 MiB tmpfs overlay on top of the squashfs, so the system is
   writable until reboot, and binds the romfs files there too.
3. Copies busybox into `sram-text` (`sramload`), mounts it at `/sram` and
   binds it over `/bin/busybox`, if it fits ([memory.md](memory.md)).
4. Mounts `/home`, but only if the flash region already holds jffs2 (it
   looks for a node's magic). It never formats or erases it; without jffs2,
   `/home` is in RAM until setup's **Initialize /home** makes one.
5. Binds `/home/root` over `/root`.
6. Writes `/proc/rp2350/boot_ok` (the boot got this far: see "Failed
   boots" above).
7. Pivots into the overlay and starts busybox init. The squashfs, with the
   romfs files bound over it, stays visible at `/rom`.

What makes a boot slow is loading text out of the squashfs: an exec of a
program there copies (and decompresses) its text, and exec drops it from
the page cache again. So `overlay-init` runs its commands with the FDPIC
busybox rather than the applet links, which are `busybox-atrans` (470 KiB
of text per exec, since nothing keeps it loaded yet), and with the
romfs's busybox once it is mounted. Binding uClibc first on the squashfs
root makes every later command run in place from flash. It has no
`$(...)`, which hush on nommu runs in a shell re-executed from the
squashfs. The whole script takes about 2 s.

Each step writes a marker to the kernel log (`dmesg | grep overlay-init`),
and so does each init script (`dmesg | grep rcS:`). Init starts about
2.6 s after the kernel, the last init script about 5 s, and ssh is up
about 7 s after a reset.

The kernel starts init without `PATH`, so `overlay-init` sets it.

### Init scripts

| Script | What it does |
|---|---|
| `S02memlimits` | Caps TCP socket buffers at 64 KiB (kernel memory outside the pool); an OOM kill takes the process whose allocation failed |
| `S03sd` | Mounts the SD card's first FAT partition (or the whole card) at `/mnt/sd` if a card is in, and turns on swap on a swap partition. `S03sd event` (from watchd) handles insertion and removal |
| `S04atransswap` | Turns ATRANS swap on, and background swap-out: with less than 1.5 MiB free (pages plus the pool's free space), a process idle for 10 s goes to the card ([atrans-swap.md](atrans-swap.md)) |
| `S40network` | `eth0` with `udhcpc` in the background |
| `S41linkwatch` | `S41linkwatch event` (from watchd) renews the lease when the link comes back |
| `S42watchd` | `watchd` (`tests/watchd.c`): polls the card's size and `eth0`'s carrier every 2 s and runs the scripts above when they change |
| `S43ntpsync` | `ntpsync` (`tests/ntpsync.c`): sets the clock (there is no battery-backed one; it starts at 1970) from the DHCP lease's NTP servers, else `pool.ntp.org`, as soon as one answers, then every hour. udhcpc's `60-ntp` hook passes it the lease's servers and has it sync again on each new or renewed lease. `ntpsync -q -v` syncs once by hand |
| `S45mdnsd` | `mdnsd` (`tests/mdnsd.c`): answers as `NAME.local` (the hostname: setup's system name, `rp2350.local` by default) over mDNS and advertises ssh and telnet for service browsers |
| `S50dropbear` | SSH on port 22, if `dropbear` is in the image. Host keys go in `/home/dropbear` |
| `S50telnet` | `telnetd` on port 23 |
| `S99oomadj` | Keeps the OOM killer off the daemons (`oom_score_adj` -1000; -999 for those that start sessions or jobs) |

Without `fork`, some stock userland breaks, and the image works around it:

- `udhcpc -b` daemonizes by re-executing itself, which fails on nommu, so
  it runs with `-f` and the shell puts it in the background.
- Init scripts that need a background loop re-run themselves (`"$0" watch
  &`) or leave it to `watchd`, since hush can't background a shell
  function. (`/bin/sh` itself is the ATRANS ash, which has real `fork`.)

### Programs built elsewhere

The trees `out/atrans-root/` (ATRANS programs), `out/tcc-root/` (the C
compiler) and `out/pins-root/` (the pin tools) are copied over the root
filesystem by `post-build-devices.sh` when present. After changing them,
run `./run-build.sh rootfs` and then `./load.sh`. The files the previous
build copied are listed in `devices-hook.list` in the Buildroot output
directory and removed first. The copy uses `cp --remove-destination`, so a
file that replaces a busybox applet link (such as `less`) doesn't write
through the link onto `/bin/busybox`.

`post-build.sh` also copies `out/overlay/` (untracked) into the image, if
present, for local tests.

## The FAT's dirty flag

Linux keeps a FAT volume that was found dirty at mount marked dirty on disk,
however cleanly it is unmounted. So one reset without a shutdown (SWD,
BOOTSEL) makes every later mount say "Volume was not properly unmounted".
The board has no `fsck.fat`. Clearing bit 0 of byte 0x41 of the boot sector
(FAT32), with the volume unmounted, resets it. `reboot` leaves the volume
clean, even with a shell still in `/mnt/sd` (S03sd's lazy unmount completes
when init kills it).
