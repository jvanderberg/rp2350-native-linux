# xweb

A small web browser in an X11 window, written in Rust, for the board. It
reads pages over HTTP and HTTPS itself. It never fetches scripts or style
sheets, and shows every page in its own plain style. Images are optional,
and they are limited in size and turned into dithered 16-bit pictures.
It is made for a 640x480 window, and any size works.

Unlike the other extras, it isn't built on the board. It is cross-compiled
on the host into one static ATRANS v3 program (and bundled prebuilt in the
extras release zip).

## Building

You need [rustup](https://rustup.rs) with the `rust-src` component on the
toolchain pinned in the repository's `rust-toolchain.toml`
(`rustup component add rust-src`). You also need the board's C library,
`out/atrans-sysroot.tar.gz`, which `atrans/run-build.sh root` makes
([atrans/README.md](../../atrans/README.md)).

```
$ cd extras/xweb
$ ./build.sh
```

This makes `target/thumbv7em-atrans-linux-musleabi/release/xweb`, about
1 MB, nearly all of it text. Text is shared between running copies, and
the program has 3 KB of data. `ATRANS_SYSROOT=path` (or `SYSROOT` /
`SYSROOT_TGZ`) picks another copy of the sysroot (tarball or unpacked
directory).

Rust has no standard library for this target, so `build.sh` builds one from
source (`-Zbuild-std`, allowed on the stable toolchain by `RUSTC_BOOTSTRAP`).
The target is `atrans/thumbv7em-atrans-linux-musleabi.json`: Thumb-2,
soft-float, static, linked by `rust-lld` with `atrans/atrans-v3-lld.ld`.
That script puts the stack, data and bss in the data window, and the code
and read-only data in the shared text window. The binary passes
`atrans/check-atrans.py`, which needs it built with
`CARGO_PROFILE_RELEASE_STRIP=false`.

`./build.sh host` builds it for the host instead, to try it out there.

## Running

Copy it to the board (or run `/mnt/sd/extras/xweb/xweb` from the extras
release bundle):

```
$ scp -O target/thumbv7em-atrans-linux-musleabi/release/xweb root@BOARD:/mnt/sd/xweb
```

The simplest way to run it is SSH's X11 forwarding, from the machine with
the screen. Use `-Y`: with `-X` the X server keeps RENDER from it, and the
text comes out in the plain core fonts.

```
$ ssh -Y root@BOARD /mnt/sd/xweb https://en.m.wikipedia.org/wiki/RP2350
```

Or, without SSH, allow network clients on the screen's machine (XQuartz:
Settings > Security, then `xhost +BOARD`) and run on the board:

```
# DISPLAY=SCREEN:0 /mnt/sd/xweb
```

With no address it opens a start page with some sites that work well. Type
words into the address bar instead of an address to search DuckDuckGo Lite.

| Keys | |
|---|---|
| Ctrl+L, F6 | type an address, or words to search for |
| Space, PgDn, PgUp, arrows, Home, End, wheel | scroll |
| Tab, Shift+Tab, Return | move between links and fields, follow or press one |
| Backspace, Alt+Left, Alt+Right, mouse buttons 8 and 9 | back and forward |
| F5, Ctrl+R | reload |
| Escape | stop loading |
| Ctrl+I, toolbar picture icon | images on or off |
| Ctrl+Q | quit |

Links, buttons, check boxes, radio buttons, drop-down lists and text fields
work with the mouse; middle-clicking, right-clicking (two-finger tap), or
double-clicking the address bar copies the current URL to the clipboard, and
middle- or right-clicking a link copies its URL. Forms are sent by GET or
POST, with in-memory cookies, so logins work until the browser exits.

## Options

| Option | Default | |
|---|---|---|
| `-display HOST:N` | `$DISPLAY` | the X server |
| `-geometry WxH` | 640x480 | the window size |
| `-images` | off | load images (toolbar picture icon or Ctrl+I toggles them) |
| `-noimages` | default | don't load images |
| `-imgkb N` | 200 | the largest image download, in KB |
| `-imgsize WxH` | 480x360 | the largest an image is shown |
| `-imgmem N` | 1024 | the memory an image's decoder may use, in KB |
| `-pagekb N` | 512 | the most of a page kept, in KB; the rest is cut off |
| `-imgkeep N` | 8192 | the most a page's images may take on the X server, in KB |
| `-imgnear` | | load only the images within a screen of the view, and let go of those far from it when `-imgkeep` is full |
| `-imgall` | default | load every image of a page |
| `-ua STRING` | `xweb/0.1 (X11; RP2350 Linux; Mobile)` | the User-Agent |
| `-dump URL` | | print the page as text, with its memory use, and exit (no X needed) |
| `-get URL FILE` | | save what URL gives in FILE, written as it arrives so it can be bigger than memory, following redirects, and exit (no X needed). The board's busybox `wget` has no HTTPS: the extras' `fetch-shareware.sh` scripts download with this |
| `-dumpimages URL` | | the same, and load and measure every image |

On a palette screen (the board's HDMI display, where the X server and xweb
share a few MB) the options not given default to less: `-imgkb 128
-imgsize 320x240 -imgmem 448 -imgkeep 256 -pagekb 256 -imgnear`.

The User-Agent says "Mobile" so that sites send their small-screen pages,
which suit the window better and are smaller. Wikipedia's desktop page,
without its style sheet, starts with a long list of languages.

## What it does with a page

- **HTML only.** `<script>`, `<style>`, `<svg>` and style sheets are
  skipped, and `<noscript>` is shown instead. Elements marked hidden (the
  `hidden` attribute or an inline `display:none`) are left out. Other
  styles and classes are ignored. Headings, paragraphs, lists, block quotes, `<pre>`,
  rules, bold, italic, underline, strike and monospace get a fixed style.
  Tables are read row by row, with the cells of a row on one line. That
  works well for layout tables like Hacker News's, and less well for wide
  data tables.
- **Text** is shown in Latin-1, the character set of the core X fonts.
  UTF-8, Windows-1252 and Latin-1 pages are read (from the header or a
  `<meta charset>`), and other characters become the nearest Latin-1
  letters or `?`.
- **HTTP/1.1** with keep-alive (up to 4 idle connections), chunked bodies,
  gzip and deflate, redirects, `<meta http-equiv=refresh>` of up to 5
  seconds, and `data:` URLs.
- **HTTPS** with rustls and pure-Rust cryptography (RustCrypto), checked
  against the Mozilla roots built into the program. TLS 1.2 and 1.3.

## Images

Images use memory both while they are decoded and while they are shown. So:

- Only PNG, JPEG and GIF (the first frame). SVG, WebP and AVIF show their
  alt text. From a `srcset`, the smallest picture that is still big enough
  is fetched.
- A download over `-imgkb` is stopped and not shown.
- Before decoding, the decoder's memory is worked out from the header, and
  an image that needs more than `-imgmem` is skipped. JPEGs are decoded at
  1/2, 1/4 or 1/8 of their size when that is enough, which is much cheaper.
  PNG is read a row at a time and shrunk as it goes, so a whole full-size
  PNG is never in memory.
- Each image is shrunk to the `width`/`height` the page gives, then to fit
  `-imgsize` and the window. The shrink averages the pixels. Transparency
  is put over white. Then the picture is dithered (Floyd-Steinberg) to
  16-bit RGB565, or on a palette screen straight to the screen's colours,
  a byte a pixel. A JPEG is reduced in the decoder's own buffer, and its
  file is let go as soon as it is decoded.
- The picture is sent to the X server once, into a pixmap there, and
  the program frees its copy. So a page full of pictures costs the board
  little memory; it costs the X server's machine (with `-imgnear`, only
  the pictures near the view are there).
- Images load one at a time, the nearest to the view first, after the page
  is shown. As each arrives the page is laid out again, keeping the same
  text in view. Ctrl+I or Escape stops
  them.

## Memory

`-dump` prints how much heap a page takes. Measured with the board build
under qemu:

| Page | Kept | Heap once shown | Most while loading | Most with its images |
|---|---|---|---|---|
| Hacker News front page | 32 KB | 110 KB | 130 KB | 190 KB |
| Wikipedia, RP2350 (mobile) | 114 KB | 390 KB | 400 KB | 850 KB |
| Wikipedia, Cat (mobile), cut at 512 KB | 512 KB | 780 KB | 1.4 MB | 1.4 MB |

While a page loads, its text, the document made from it and the old page
are all in memory. That's what `-pagekb` limits. Images are decoded one at
a time. Each may add its download (up to `-imgkb`) and its decoder's memory,
worked out from the header (up to about `-imgmem`), to the page's.

## The clock

TLS certificates are checked against the time. The board has no clock
that survives a reset, and may not have set the time from the network. When
the clock is earlier than the time the program was built, xweb asks the
first HTTPS site it visits for its `Date` header once, over plain HTTP on
port 80, and uses that. If that
fails, it uses the build time. A certificate that expired since the build
can then still be accepted, and one issued after it may be refused. Setting
the board's clock avoids both.

## Files

| File | What it is |
|---|---|
| `src/main.rs` | options, and the counting allocator behind `-dump`'s memory figures (dlmalloc on Linux) |
| `src/app.rs` | the window: toolbar, page drawing and scrolling, input, history, loading |
| `src/net.rs` | HTTP/1.1 and TLS, without blocking, keep-alive, cookies, decompression, the clock |
| `src/url.rs` | parsing and joining URLs, form encoding |
| `src/html.rs` | the tokenizer, character sets, entities, and the fixed stylesheet that makes a `Doc` |
| `src/doc.rs` | the document: blocks of text runs, images and form fields |
| `src/layout.rs` | word wrapping and positions |
| `src/image.rs` | PNG, JPEG and GIF decoding, shrinking and dithering to RGB565 or a palette |
| `src/x11.rs` | the X11 client (from the x11-direct library), with a 16-bit image upload added |
| `vendor/jpeg-decoder/` | jpeg-decoder 0.3.2, patched never to start threads (`PATCHED.md`) |
| `build.sh` | the board build (uses `atrans/atrans-v3-lld.ld` and `atrans/thumbv7em-atrans-linux-musleabi.json`) |
