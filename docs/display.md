# HDMI display, USB keyboards, mice and gamepads

> **Partly tested.** The display has run on a board with a DVI Sock, seen
> through a USB HDMI capture card: every HDMI timing below, the VT's colours,
> cursor and fonts; glassterm's 256 colours in 1280x720 at 30 Hz. A USB
> keyboard has driven `mc` on the board, and a USB mouse (clicks, wheel,
> plugged in after boot) `mc` and `less`, and a generic USB gamepad
> (DragonRise 0079:0006: two sticks, a hat, 12 buttons) through a hub,
> `tests/padview`, Doom and Wolfenstein 3D; the rest of the keyboard and
> mouse support, and other gamepads, have run only in host tests (`cargo
> test -p usbhost`).

The board can be a glass terminal: a text console on an HDMI (DVI) monitor,
typed on with USB keyboards. Setup turns both on. The text is a grid of
character cells that Linux writes into SRAM, each a glyph and one of 256
colour pairs. Core 1 turns each line into a few words for a PIO state
machine, which makes the line's pixels, and the DMA sends them to the
RP2350's HSTX, which serialises them as TMDS on GP12–GP19. The same
172 KiB SRAM display area doubles as a graphics framebuffer when a console
switches to graphics mode (for `crystalx`, Doom, Wolfenstein 3D, or MMBasic).
The board boots into glassterm on the display
([`extras/glassterm`](../extras/glassterm/README.md)), a terminal with 256
colours; the kernel's console itself has 16.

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

The keyboards, mice and gamepads go on the board's USB port, through a hub
if there are several (a receiver for a wireless keyboard and mouse is one
device). The port must supply 5 V on VBUS: a Pico's USB socket only
receives it, so power the board another way and give the keyboard power
through a powered hub (or an OTG adapter that injects power).

## Setup

| Line | Values |
|---|---|
| Display | off, or one of the modes below |
| HDMI pins | the + pins of CK, D0, D1 and D2, e.g. `14 12 18 16` (the DVI Sock's) |
| USB port (Linux) | the console (composite console + USB Ethernet when Wi-Fi is off/unconfigured), or keyboards (only with the display on) |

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

Colour is RGB565. Each cell names one of 256 pairs (a foreground and a
background), so any colour can be on any other, 256 combinations on the
screen at a time. The kernel's console makes the pairs its VGA attributes
(16 colours, 16 backgrounds as with fbcon: the VT puts a bright background
in the attribute's blink bit, so text doesn't blink), each colour rounded
to RGB332 levels with the low bits zero: the brightest white is (224, 224,
192) and VGA's light grey (160, 160, 192). The HDMI lines radiate into the
Wi-Fi band, and how much depends on what they carry: a screen full of bright
text cut the radio's throughput to about a quarter, and RGB565 with its low
bits set (from RGB332) more than with them zero. glassterm uses the full
RGB565 palette.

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

The display can't be turned on under Linux if setup had it off: its 172 KiB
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
`display@2003d000` node, takes 172 KiB from the top of `sram-text` for the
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
LEDs sent to all of them. The mice are a second, for evdev
(`/dev/input/event*`): the VT itself has no pointer, but glassterm shows
one and gives programs the mouse as xterm does.

Each joystick or gamepad is an input device of its own, made when it is
plugged in and gone when it is unplugged, for evdev and joydev
(`/dev/input/jsN`), named "USB Gamepad VID:PID" (or "USB Joystick"). Its
axes, D-pad and buttons are what Linux's hid-input makes of the same pad
on a PC: the sticks as ABS_X and ABS_Y, then ABS_Z and ABS_RZ or ABS_RX
and ABS_RY (whichever its report descriptor says), analog triggers where
it puts them, the hat switch or D-pad as ABS_HAT0X and ABS_HAT0Y, and the
buttons from BTN_GAMEPAD (BTN_JOYSTICK for a joystick; BTN_TRIGGER_HAPPY
past the 16th), every axis from -32768 to 32767.
[`extras/lib/pad.h`](../extras/lib/pad.h) reads one for a program; Doom and
Wolfenstein 3D use it. It numbers the buttons as most pads do (four face
buttons, L1, R1, L2, R2, Select, Start, the sticks' clicks), puts pads that
number their face buttons otherwise in that order (a table of them, and
`PAD_LAYOUT` for any other), and with `PAD_DEBUG=1` logs each button to
stderr. `tests/padview` shows a pad on the display, its buttons lighting
up as they are pressed; `tests/padtest` prints what it does.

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

Core 1 writes a glyph row as one word per cell, whatever the font's width
(the PIO makes the pixels), plus two words where the colours change. It
has to write each block of eight lines while the DMA sends the eight before
it: with 10x18 in 1280x720 at 30 Hz a block took about 88 µs on a board
(at most 123), of the 356 µs the DMA takes. The other modes and fonts
haven't been measured. A font too slow for its mode doesn't take core 1
over (its loop runs the radio, the SD card and the console): the handler
stops at seven eighths of a block's time and makes the block's other lines
black, so the screen would show black bands. Choose another font then
(`glassfont VGA8x16`).

## How it works

**The display area** (`boot/glass/src/area.rs`, mirrored in
`rp2350-glass.h`) is 172 KiB at 0x2003D000, all of `sram-text` but its
first 4 KiB (the MTD stays, so the kernel's root keeps its number). Its
first 0x25940 bytes are Linux's: a header (the mode, the modes there are,
a mode change and its acknowledgement, what is shown, the grid's shape and
cell size, the cursor, a blank flag, a framebuffer's format and palette),
then either text or a framebuffer over the same SRAM. Text is the grid
(each cell a glyph and a colour pair: the console's VGA cells as they
are), the font and the 256 colour pairs (foreground and background,
RGB565). Core 1's part starts on the next page, 0x26000, out of reach of
a program's mapping: its vector table, the DMA list, the blanking lines
and a ring of words for the PIO. While a program has the console in
graphics mode (KDSETMODE), the console driver leaves the area alone and
the program writes it, through `/dev/glass` (mmap): that is how
glassterm draws, and the board's X server (`xserver/`).

**The framebuffer** (`boot/glass/src/fb.rs`) supports packed monochrome at
640x480 (`FEATURE_DEPTH1`, bit 5). With `GLASS_640x480x1` in
[`glass.h`](../extras/lib/glass.h), each row is 80 bytes, bit 7 on the left.
The first two RGB565 palette entries give the colours for zero and one.
Two 38,400-byte pages fit for flipping. The [Mac emulator](../extras/mac/README.md)
uses this format with white for zero and black for one. On older Glass v4
stubs with page flipping it expands each bit to a pair in `GLASS_640x480x2`.
System 6 has booted on hardware with native one-bit output. This format
uses the same HDMI timings and shared memory layout as the colour formats.

The other formats are 640x480 or 320x200 pixels
of 4 bits (16 colours) or 2 (4), from a palette of 16 RGB565 colours, at
0x100 in the area (over the text), shown 640 wide in the middle of the mode (320x200
doubled to 640x400, black above and below). 320x200 and 320x240 (`FEATURE_TALL8`)
can also have 8-bit pixels (256 colours, `FEATURE_DEPTH8`), from a palette of
256 RGB565 colours at 0x25700, just under the pointer's picture; two 320x200x8
framebuffers fit for page flipping (Doom and Wolfenstein 3D use it). Only the console on view
has the display, so text and a framebuffer never need the SRAM at once:
the driver keeps the console's font and puts it back when a console
takes the display back. A program shows its framebuffer by writing the
format, the palette and then the owner word (2); core 1 changes over at
the next frame's front porch, rewriting the DMA list's active part, so
the monitor keeps its signal. The list then sends the borders as copies
of one black line (a DMA read ring) and the picture in blocks of four
lines from two buffers over the PIO's ring; the handler fills one block's
buffer while the DMA sends the other, each framebuffer byte through a
table of the RGB565 pixels it makes (built from the palette each frame).
At each frame's start core 1 also takes which framebuffer to show (an
offset: two small ones fit, so a program can draw in one while the other
is shown, and flip) and the pointer, which it draws over the lines: 16x16
pixels of two colours, its picture after the framebuffer
(`boot/glass/src/area.rs` has the fields). Both are in the features word,
so a program can tell an older core 1.

A framebuffer too big for two (640x480 at 4 bits) is updated from PSRAM
with no tear by `RP_GLASS_CHASE` on /dev/glass (`FEATURE_COPY`): Linux
sets up a DMA channel (7: the sound has 6) fed by the XIP block's streaming FIFO and gives
core 1 the rows; core 1's handler, after each block it reads, lets the
stream have the rows it has read of that frame, and the rest once the
frame's picture is read. That frame shows none of the copy and the next
all of it, and a row has about a frame, from core 1's reading it to its
reading it again, to be written in: the stream does 10 to 45 MB/s, core 1
reads 10. The driver's `vbl_check` parameter checks every copy against
core 1's place (`vbl_stats`, `vbl_log`; `tests/glass-vbltest.c`,
`tests/glass-xtear.c` make the copies). crystalx uses it (xserver/README.md).

**The PIO text path** (`boot/glass/src/pio.rs`): PIO0's state machine 1
(the radio has SM0) turns a stream of words into a whole line, its
horizontal blanking as HSTX commands and its pixels, two RGB565 pixels to
a word. Each word's high half is an instruction it executes: a glyph row
(16 bits, a pixel for each of the cell's width), new colours (the pair
follows), a run of background pixels, words passed as they are, or a halt
at the end of the frame. A DMA channel feeds it the ring of words, for
ever. So every line comes out the same length whatever the text, and no
scanline is ever in memory.

**The DMA list** (`boot/glass/src/list.rs`) is a frame: blocks for the
vertical front porch, sync and back porch (copies of a blanking line),
then the active lines eight at a time from the state machine's RX FIFO,
then a block that points the control channel back at the start. A control
channel copies each block into the data channel's registers; the data
channel sends it to the HSTX's FIFO and chains back. So the whole frame,
sync included, goes out with no CPU.

**Core 1** gets DMA_IRQ_0 as its NMI (the RP2350's per-core NMI mask), so
it is taken wherever core 1 is: asleep in `wfi` with interrupts masked (how
its I/O loop sleeps), parked while Linux writes flash, or in the radio's
driver. Each NMI comes when a block finishes; by then the control channel
has loaded the next one, so its read address says which block comes after
that. For an active part, core 1 writes the eight lines' words into the
ring from the grid, the font and the pairs (`boot/src/video.rs`). Between
frames it restarts the state machine; a frame that came out short or long
(a debugger halted core 1, say) restarts the display, which would
otherwise stay out of step. The handler, what is inlined into it and
everything it touches are in SRAM, its tables too (as statics in `.data`:
a `const` table would be read from flash, where every access competes
with Linux's). Until Linux's driver has set the grid up, the screen shows
the 16 VGA colours in a white frame.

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
a time), keyboards through their boot-protocol interface, so any
keyboard's 8-byte reports work whatever its report descriptor says, and
mice through theirs. A joystick or gamepad is a HID interface without a
boot protocol whose report descriptor has a Joystick, Gamepad or
Multi-axis Controller collection (`usbhost::hid::parse_pad`): its first
eight axes, its hat switch or D-pad buttons and buttons 1 to 32 are read
out of each report, scaled to one range, and sent to Linux when they
change (`KBD_PAD_*`: what the pad has first, then its axes and its
buttons). Pads that need a vendor's own protocol (Xbox controllers'
XInput, a Switch Pro's handshake) aren't HID ones and are left alone. A
mouse stays in report protocol, read as its report
descriptor says (`usbhost::hid`: the buttons, X, Y and the wheel, which
many mice leave out of the boot report); one whose descriptor makes no
sense is put in boot protocol. A low-speed device behind a full-speed hub
is reached with PRE packets. Every hub port's status is read about four
times a second as well as on the hub's change reports, which the
controller has been seen to miss: without that, nothing plugged in after
boot was found.
Control transfers run one transaction at a time on the controller's EPX;
each keyboard's or mouse's interrupt endpoint is one of the controller's
15 interrupt pipes, which it polls itself. Core 1's loop polls the host at
least every millisecond. Reports go to Linux through the I/O area's
keyboard ring (0x140, a doorbell per batch), and Linux's LEDs come back
through it. A mouse's motion is summed while the ring is nearly full, and
only a pad's latest state is kept, so neither can crowd out keys. A USB
Ethernet adapter (CDC-ECM) on the port carries eth0 while its cable has a
link (docs/boot-and-io.md, "USB Ethernet adapter").

## X on the display

An X program run on a console starts that console's X server
(`xserver/`, crystalx), which shows its screen in the framebuffer:
640x480 or 320x200 at 4 bits (16 colours) or 2 (4 greys), set by `GLASS`
(`GLASS=320x200x2 ./xeyes`). See xserver/README.md, which also has what
was found trying DMA for the framebuffer's copies (off by default: a DMA
reading PSRAM starves core 1's channels and the display loses sync).

