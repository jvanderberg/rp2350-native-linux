# HDMI display and USB keyboards

> **Partly tested.** The display has run on a board with a DVI Sock, seen
> through a USB HDMI capture card: every mode below, the VT's colours,
> cursor and fonts. The USB keyboards have run only in host tests (`cargo
> test -p usbhost`): nothing has been typed on yet.

The board can be a glass terminal: a text console on an HDMI (DVI) monitor,
typed on with USB keyboards. Setup turns both on. The text is a grid of
character cells that Linux's console writes into SRAM; core 1 turns it
into scanlines eight at a time while the DMA sends finished lines to the
RP2350's HSTX, which serialises them as TMDS on GP12–GP19. There is no
framebuffer: the grid, its font and two rings of eight scanlines fit in
64 KiB.

## Wiring

HSTX drives only GP12–GP19, as four differential pairs: GP12/13, GP14/15,
GP16/17, GP18/19. All eight pins go to the display while it is on, so the SD
card, the radio and the PSRAM chip select can't use them (setup refuses a
config that does; PSRAM on GP19 is out). The default lane order is the DVI
Sock's (and the Pico DVI Sock's):

| Pair | + pin | − pin |
|---|---|---|
| D0 (blue) | GP12 | GP13 |
| CK | GP14 | GP15 |
| D2 (red) | GP16 | GP17 |
| D1 (green) | GP18 | GP19 |

Another board can put the lanes on other pairs: setup's "HDMI pins" line
takes the + pins of CK, D0, D1 and D2. The − pin is always the + pin's
neighbour in its pair, and a lane's polarity can't be swapped. The pins
run at 4 mA with slow slew, the pads' reset state and what the Pico SDK's
DVI example uses: 8 mA with fast slew radiated enough to keep the radio
off its network. The connector board's series resistors (the DVI Sock has
them) are what the lines expect.

The keyboards go on the board's USB port, through a hub if there are
several. The port must supply 5 V on VBUS: a Pico's USB socket only
receives it, so power the board another way and give the keyboard power
through a powered hub (or an OTG adapter that injects power).

## Setup

| Line | Values |
|---|---|
| Display | off, or one of the modes below |
| HDMI pins | the + pins of CK, D0, D1 and D2, e.g. `14 12 18 16` (the DVI Sock's) |
| USB port (Linux) | the console, or keyboards (only with the display on) |

The pixel clock comes from the system clock through the HSTX's divider,
so a mode needs a CPU speed that is a whole multiple of it. All the modes
run at 336 MHz, which leaves the flash and PSRAM at 112 MHz (336 / 3) and
lets Linux change the mode (`glassmode`, below) with no new clock.
Choosing a mode in setup sets the CPU speed line to 336 MHz, and it can't
be changed while the display is on. The timings are the standard ones with
the horizontal blanking stretched or shrunk to fit the 33.6 or 67.2 MHz
pixel clock, so the line and refresh rates are the standard ones.

| # | Mode | Pixel clock | 8x16 text |
|---|---|---|---|
| 1 | 640x480 at 60 Hz | 33.6 MHz | 80x30 |
| 2 | 848x480 at 60 Hz | 33.6 MHz | 106x30 |
| 3 | 1024x768 at 60 Hz | 67.2 MHz | 128x48 |
| 4 | 1280x720 at 60 Hz | 67.2 MHz | 160x45 |
| 5 | 1280x720 at 30 Hz | 67.2 MHz | 160x45 |

1280x720 at 30 Hz is CEA's 720p30: the same lines as at 60 Hz, twice as
long, so core 1 has twice the time to draw each block. TVs and capture
cards take it; not every PC monitor does.

None of the HSTX's clocks (336, 168 MHz) has a harmonic in the 2.4 GHz
Wi-Fi band; the board's usual 348 MHz has (2436 MHz, channel 6), and with
the display running at it the radio couldn't find its network. A test
(`glass::mode`, `clear_of_wifi`) keeps new modes out of the band.

Colour is RGB332 (eight levels of red and green, four of blue), each
channel's bits at the top of its 8: the brightest white is (224, 224, 192)
and VGA's light grey (160, 160, 192), each VGA colour rounded to the
nearest. There are 16 background colours, as with fbcon: the VT puts a
bright background in the attribute's blink bit, so text doesn't blink.

After two boots in a row that don't reach Linux's init, the stub runs at
the stock 150 MHz and the display stays off (no mode runs at that speed).

## Changing the mode under Linux

```sh
glassmode                # the mode now, setup's, and the list
glassmode 1280x720@30    # or by number (5), or a size alone (1024x768)
glassmode off            # the display off; glassmode 1 turns it back on
glassmode -y 3           # no question asked
```

A new mode goes back to the old one unless Enter comes within 15 s, so
a mode the monitor can't show undoes itself (when glassmode doesn't run on
the display itself, it shows the question there too). Kept, it is the
mode at boot as well: `/home/glassmode` keeps it with setup's mode, and
`S01glass` sets it again before the getty, until setup's Display line
changes. `off` stops the HSTX, its clock and its DMA (nothing toggles near
the radio) and keeps the grid, which comes back with the display; with the
USB port taking keyboards it would leave no console, so it needs `-f`.

The display can't be turned on under Linux if setup had it off: its 64 KiB
of SRAM are then Linux's (`sram-text`).

Underneath, `/sys/module/rp2350_glass/parameters/mode` takes a number
from `modes` (0: off), and `boot_mode` is setup's. The driver writes a
request into the display area's header; core 1's loop, within a
millisecond, stops the HSTX and its two DMA channels, starts the new mode
and acknowledges; the driver then refits the grid to the new size, which
clears it, and the VT draws it again.

## What Linux sees

The display starts just before Linux does: the stub's countdown and setup
are on the USB console only, and the screen shows a test pattern (the 16
palette colours in a white frame) until Linux's console driver takes it.

With the display on, the stub (`boot/src/fdt.rs`) turns on the
`display@20058000` node, takes 64 KiB from the top of `sram-text` for the
display area, and adds the display to the kernel's consoles:

| USB port | Kernel consoles | `/dev/console` and its getty |
|---|---|---|
| the console | `console=tty0 console=ttyRC0` | the USB console (`TERM=xterm-256color`) |
| keyboards | `console=ttyRC0 console=tty0` | the display (`TERM=linux`) |

So the kernel's messages appear on both, and the login prompt is where the
keyboard is. In keyboard mode the stub keeps the USB console for the boot
messages, about a second, then core 1 makes the port a host; the kernel's
`ttyRC0` output is then dropped (the console ring keeps its last few KiB
for a debugger). `reboot config` always gets a console back: setup runs on
the USB console, whatever the port is under Linux. `reboot bootsel` goes
to the bootrom's USB mode for picotool or a UF2 copy, which is otherwise
reached through the 1200-baud trick on the console.

The console is a Linux VT (`linux/drivers/rp2350/rp2350-glass.c`): `tty1`
is on the screen, Alt-F1 to Alt-F12 or `chvt` switch, and the VT's own
colour, cursor, blanking and Unicode-to-font mapping all work. The keyboards
(`rp2350-kbd.c`) are one input device, with the Num, Caps and Scroll Lock
LEDs sent to all of them.

## The font

One font for every console, at most 16x32 pixels and 256 glyphs. The grid
is as many cells as fit the mode (at most 8192), centred:

```sh
glassfont              # the font now, and the kernel's fonts that fit
glassfont TER16x32     # 80x22 at 1280x720; kept for the next boots
setfont /path/font.psf # any PSF font, for this boot
```

The kernel has VGA8x8, VGA8x16 (the default), 6x10, 7x14, 10x18, SUN12x22
and TER16x32. `glassfont NAME` writes
`/sys/module/rp2350_glass/parameters/font` and keeps the name in
`/home/glassfont`, which `S01glass` sets again at boot; the kernel
command line can name one too (`rp2350_glass.font=10x18`).

A font whose width is a multiple of 4 (8x8, 8x16, 12x22, 16x32) is drawn
four pixels to a store, a cell at a time; the others (6x10, 7x14, 10x18)
are packed into a bit stream first, which costs about twice as much per
pixel. Core 1 has to draw each block of eight lines while the DMA sends the
eight before it; measured on a board (µs per block, against the time the
DMA takes):

| Mode | 8x16 | 6x10, 7x14, 10x18 (estimate) | DMA |
|---|---|---|---|
| 640x480 at 60 Hz | 69 | about 140 | 254 |
| 1024x768 at 60 Hz | 108 | about 216 | 165 |
| 1280x720 at 60 Hz | 135 | about 270 | 178 |
| 1280x720 at 30 Hz | 136 | about 270 | 356 |

So the narrow and odd fonts suit 640x480, 848x480 and 1280x720 at 30 Hz,
and not 1024x768 or 1280x720 at 60 Hz. A font too slow for its mode doesn't
take core 1 over (its loop runs the radio, the SD card and the console):
the handler stops drawing at seven eighths of a block's time and leaves
the block's other lines black, so the screen shows black bands. Choose
another font then (`glassfont VGA8x16`).

## How it works

**The display area** (`boot/glass/src/area.rs`, mirrored in
`rp2350-glass.h`) is 64 KiB at 0x20058000. Its first 0x8100 bytes are
Linux's: a header (the mode, the modes there are, a mode change and its
acknowledgement, the grid's shape and cell size, the cursor, the palette,
a blank flag), the grid of VT cells (glyph, VGA foreground
and background, blink: a VT screen buffer's cells as they are) and the
font. The rest is core 1's: its vector table, the DMA list, the blanking
lines and the ring of scanlines.

**The DMA list** (`boot/glass/src/list.rs`) is a frame: blocks for the
vertical front porch, sync and back porch (copies of a blanking line),
then the active lines eight at a time from the ring's two halves in turn,
then a block that points the control channel back at the start. A control
channel copies each block into the data channel's registers; the data
channel sends it to the HSTX's FIFO and chains back. Each line in the ring
starts with its horizontal blanking as HSTX commands, so the whole frame,
sync included, comes from memory with no CPU.

**Core 1** gets DMA_IRQ_0 as its NMI (the RP2350's per-core NMI mask), so
it is taken wherever core 1 is: asleep in `wfi` with interrupts masked (how
its I/O loop sleeps), parked while Linux writes flash, or in the radio's
driver. Each NMI comes when a block finishes; by then the control channel
has loaded the next one, so its read address says which block comes after
that, and if it is an active part, the half of the ring it uses has just
been sent: core 1 draws those eight lines (`boot/glass/src/render.rs`)
from the grid and font. The handler, the renderer inlined into it and
everything it touches are in SRAM, its tables too (as statics in `.data`:
a `const` table would be read from flash, where every access competes
with Linux's; the first board run drew half its blocks late that way). Until Linux's driver has set the grid
up, the screen shows the 16 palette colours in a white frame.

**No DMA channel may touch flash or PSRAM.** The DMA has one read master
for all its channels, and a read through the XIP port waits while core 0
uses it (the kernel runs from flash, its RAM is PSRAM). Every channel
waits behind that read, the display's too, and the HSTX FIFO holds under
a microsecond of pixels, so the monitor loses sync. The SD card's
channels once did: the 0xFF its TX channel sends while reading was a
plain `static`, in flash, and blocks for the card were sent straight
from Linux's buffers. Each SD read then dropped the picture. Now the
0xFF is in `.data`, and a block for the card goes out of a small SRAM
buffer a piece at a time (`boot/src/sd.rs`).

**The USB host** (`boot/usbhost`, `boot/src/usb_host.rs`) enumerates
what is on the port: hubs (nested, their ports powered and reset one at
a time) and keyboards through their boot-protocol interface, so any
keyboard's 8-byte reports work whatever its report descriptor says; a
low-speed keyboard behind a full-speed hub is reached with PRE packets.
Control transfers run one transaction at a time on the controller's EPX;
each keyboard's interrupt endpoint is one of the controller's 15
interrupt pipes, which it polls itself. Core 1's loop polls the host at
least every millisecond. Reports go to Linux through the I/O area's
keyboard ring (0x140, a doorbell per batch), and Linux's LEDs come back
through it.
