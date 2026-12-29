# glassbrot

A Mandelbrot explorer on the HDMI display: 320x200, 256 colours, in Rust,
compiled on the board by tinyrust (about 12 s).

```
# ./build.sh && ./glassbrot
```

| Key | |
|---|---|
| arrows, WASD | pan (hold) |
| `+` `-`, `z` `x`, PgUp PgDn | zoom by 2 (hold) |
| mouse | click or wheel zooms at the pointer, right button out |
| `p` `o`, `1`-`0` | next and previous palette (14), or one of the first ten |
| `,` `.` | wider or narrower colour bands |
| `c` | cycle the colours |
| `[` `]` | half (and no more by itself, till `r`) or twice the iterations |
| `g` | solid guessing on or off |
| `h` | the line of numbers on or off |
| `r`, `q` | home, quit (it prints where you were, for `--at`) |

| Joystick or gamepad | (`../../lib/pad.h`) |
|---|---|
| left stick, D-pad | pan, the stick faster further out |
| down or right face button (A, B), R2 or L2, right stick | zoom in, out |
| L1, R1; Select | previous, next palette; next |
| left and up face buttons (X, Y) | cycle the colours, numbers on or off |
| Start; Select and Start | home; quit |

`--at RE IM ZOOM` starts somewhere, `--palette N` picks a palette, `--exact`
turns guessing off. `--script KEYS --shot FILE` runs without the display:
`+ - < > h j k l 1 .` (`1` does one sweep, `.` all of them), with timings; FILE is the 64000 pixels and
then the 768-byte palette.

## How it is fast

- **Machine code made at start-up.** tinyrust has no `asm!`, and its own
  loop took about 5.6 us an iteration. `asm.rs` is a small Thumb-2 assembler
  and `kernel.rs` writes the kernels with it.
- **The M33's multiplier.** SMMLAR and SMMLSR give x^2+y^2 and x^2-y^2
  straight from a multiply, so an iteration is 7 instructions in 7 cycles.
- **Three precisions**, the cheapest that will do: high words (7 cycles) to
  2^10, 64-bit products (11) to 2^15, 64-bit z to 2^46.
- **No branches in the loop.** Eight iterations OR their |z|^2 into one
  register; a block that escaped is run again a step at a time to find where.
- **Not iterating:** the main cardioid and disc are tested for, orbits that
  come back to an old z are inside, and a pixel whose four neighbours agree
  takes their colour (from 2-pixel spacing down).
- **Iterations where they tell.** A quick sweep first; then only the pixels
  that ran out go on, with twice the iterations each time, until that changes
  few of them. It never ends with fewer than a pixel kept from another view
  had, or that view's edge would show.
- **Interlaced, interruptible rendering.** 8x8 squares first, then halves,
  the rows of each pass interlaced. Input raises SIGIO, whose handler sets a
  flag the kernel looks at before each pixel: no polling, no system calls.
- **Nothing twice.** A bitmap of known pixels survives an interrupted
  render, pans and zooms: a zoom by 2 keeps a quarter of the pixels.
- **SRAM.** The framebuffers, the bitmaps and the kernels' variables are all
  in the display's SRAM (25 KB is spare beside two framebuffers).

## Limits

The two cheaper precisions are chosen for speed. Against an exact
calculation 0.2% of the pixels differ at home, 4% at 2^6 and up to about 20%
near the end of each one's range, mostly by a few iterations in the busiest
parts; with 64-bit z about 1% at 2^18. Guessing can miss a detail thinner
than its neighbours' spacing (`g` shows).
