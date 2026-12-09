# glassterm - 256 colours on the HDMI display

The kernel's console on the board's HDMI display has 16 colours. glassterm
is a terminal that draws on the display itself, with 256: a shell (or a
command) on a pseudo-terminal, through the emulator `tm` and `xterm` use
(`../lib/vt`), so programs see `TERM=screen-256color`: `mc` and
`stackfall` look as they do in a desktop terminal.

The board boots into it: the HDMI console's login runs in glassterm
(`/sbin/console-getty`), and the plain console comes back if it can't
start. By hand:

    glassterm [-c N] [-F FILE] [-e COMMAND [ARGS...]]

With no `-e` it runs your shell. With `-c N` it takes console N
(`/dev/ttyN`) and switches to it, and back when it ends: from ssh,
`glassterm -c 2 -e mc`. It exits with the program's status, or 125 when it
can't start, and then creates FILE (`-F`; console-getty's sign to run the
plain getty instead).

The image's glassterm has a 32 KiB stack (`atrans/build-extras.sh`); the
one `./build.sh` makes has the default 128 KiB.

## How it works

Each character cell in the display's shared memory names one of 256 colour
pairs, a foreground and a background of any of 65536 colours (RGB565).
The kernel's console fills the pairs with its 16 VGA colours. glassterm
puts the console in graphics mode (KDSETMODE), which makes the console
driver leave the display alone, maps it (`/dev/glass`) and writes the grid,
the pairs and the cursor itself
(`linux/drivers/rp2350/rp2350-glass.h`).

- Colours: the xterm 256-colour palette, the first 16 the console's. A pair
  is taken when a colour combination first shows; a blank cell uses any
  pair with its background. When all 256 are taken, the pairs no cell uses
  are freed, and failing that the nearest pair stands in.
- Characters: through the console's Unicode map, so the font's line drawing
  and accented letters show; others get the nearest the font has, or
  `?`.
- Keys: the console's keymap, turned into what `screen-256color` says the
  keys are (F1-F5, the arrows in application mode).
- Mouse: a USB mouse (the kernel's "RP2350 USB mice", through evdev) shows
  as a cell in reverse colours once it moves, until you type. A program
  that asks for the mouse (`mc`, `vim` with `mouse=a`) gets its clicks,
  drags and wheel, as xterm sends them. Otherwise, on the alternate screen
  (`less`, `man`), the wheel scrolls with the arrow keys. There's no
  selection or paste.
- Alt+Fn switches consoles: glassterm lets the display go and draws it all
  again when you come back. One started on a console that isn't on view
  (init starting it again behind another) draws nothing until you switch
  to it.
- X: console N's display is :N, glassterm's socket, and a login in it gets
  `DISPLAY=:N`. The first X client starts the console's X server
  (`crystalx`, [`xserver/`](../../xserver/README.md)), which takes the
  console and gives it back when its last client ends. If its X server dies instead (it was killed, or ran out of
  memory), the console shows the kernel's text; a key brings glassterm
  back.
- A font or mode change (`glassfont`, `glassmode`) resizes it.

There is no scrollback yet: Shift+PgUp is the console's own.

## Building

    ./build.sh
