# glassbrot

A Mandelbrot explorer on the HDMI display: 320x200, 256 colours, in Rust,
compiled on the board by tinyrust (about 11 s).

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
| `[` `]` | half or twice the iterations |
| `g` | solid guessing on or off |
| `h` | the line of numbers on or off |
| `r`, `q` | home, quit (it prints where you were, for `--at`) |

`--at RE IM ZOOM` starts somewhere, `--palette N` picks a palette, `--exact`
turns guessing off. `--script KEYS --shot FILE` runs without the display:
`+ - < > h j k l .` (`.` renders), with timings; FILE is the 64000 pixels and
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
- **Interlaced, interruptible rendering.** 8x8 squares first, then halves,
  the rows of each pass interlaced. Input raises SIGIO, whose handler sets a
  flag the kernel looks at before each pixel: no polling, no system calls.
- **Nothing twice.** A bitmap of known pixels survives an interrupted
  render, pans and zooms: a zoom by 2 keeps a quarter of the pixels.
- **SRAM.** The framebuffers, the bitmaps and the kernels' variables are all
  in the display's SRAM (25 KB is spare beside two framebuffers).

## Limits

The two cheaper precisions are chosen for speed. Near the end of each one's
range some 5-20% of pixels differ from an exact calculation, mostly by a few
iterations in the busiest parts; the 64-bit one is within about 0.5% at 2^17
and 5% at 2^40. Guessing can miss a detail thinner than its neighbours'
spacing (`g` shows).
