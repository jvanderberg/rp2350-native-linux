# stackfall

A port of [`../../games/stackfall.c`](../../games/stackfall.c), the
falling-block game, to the Rust subset that tinyrust compiles on the
board. The game is the same, down to the bytes: the board, the pieces, the
7-bag RNG, scoring, timing and every ANSI escape it draws.

| File | What it is |
|---|---|
| `main.rs` | the game, plus a `--demo` mode for testing |
| `term.c` | the OS half: termios raw mode, the alternate screen, poll, CLOCK_MONOTONIC, TIOCGWINSZ, `$HOME`, SIGINT/TERM/HUP |

The C helper's API uses only scalars and pointers to scalars, so the Rust
side declares it with a plain `extern "C" { .. }` block:

```c
int       term_begin(void);          /* raw mode + alt screen; 1 if a tty */
void      term_end(void);            /* idempotent; also an atexit hook */
long long term_now_us(void);
int       term_poll_ms(int ms);      /* 1 if stdin is readable */
int       term_read_byte(void);      /* -1 if none (non-blocking) */
void      term_size(int *cols, int *rows);
int       term_quit_requested(void); /* a signal arrived */
int       term_home(unsigned char *buf, int cap);
```

The key decoder (escape sequences), the frame buffer and all of the game
logic stay in Rust.

## Building

On the board, `./build.sh` (tinyrust compiles `main.rs`, and the board's
tcc compiles `term.c` and links), then `./stackfall`.

On a Mac, with rustc:

```sh
cc -c term.c
rustc --edition 2021 -O main.rs -C link-arg=term.o -o stackfall
./stackfall
```

## Keys

Arrows or WASD / HJKL move and rotate. `z` rotates the other way, space
drops, `c` holds, `p` pauses, `r` restarts (when paused or over) and `q`
quits. The best score is kept in `~/.stackfall_best`.

## `--demo`: the headless test

```sh
stackfall --demo FRAMES [SEED] [ansi]
```

This plays FRAMES frames with a fixed seed, a simulated clock (each step is
the main loop's own timeout, capped at 16 ms) and a scripted player. The
player picks a placement for each piece, then walks it there. Along the way
it spells keys every way the decoder accepts (letters, `ESC [` and `ESC O`
arrows, ignored bytes), holds, soft-drops, pauses, presses keys during a
hard drop (which exercises the key queue), plays a careless stretch now and
then so games end, and restarts after game over.

It prints:
- a status line every 100 frames, with an FNV-1a hash of every frame
  rendered so far;
- the board as text: upper case for locked blocks by shape, lower case for
  the falling piece;
- with `ansi`, the last frame's raw escapes.

It doesn't touch the terminal or the hiscore file, so its output is
deterministic for a given FRAMES and SEED. A copy of stackfall.c driven by
the same player gives byte-identical output.

## Restoring the terminal

`term_end()` runs:
- on quit and on game over followed by quit;
- on SIGINT, SIGTERM and SIGHUP, which set a flag that ends the loop;
- through atexit, on `process::exit` and on a panic in main.

Frames are written and flushed before `term_end()`.
