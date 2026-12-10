// SPDX-License-Identifier: MIT
//! xweb: a small web browser in an X11 window, for a board with a few
//! megabytes of memory. It reads HTML over HTTP and HTTPS itself, never
//! fetches scripts or style sheets, and lays pages out with its own simple
//! style. Images are optional, limited in size, and kept as dithered 16-bit
//! pictures. See README.md.

mod app;
mod doc;
mod html;
mod image;
mod layout;
mod net;
mod url;
mod x11;

#[cfg(target_os = "linux")]
use dlmalloc::GlobalDlmalloc as System;
#[cfg(not(target_os = "linux"))]
use std::alloc::System;
use std::alloc::{GlobalAlloc, Layout};
use std::process::exit;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The heap allocator, counting the bytes in use and the most ever in use,
/// for -dump's report. On Linux it is dlmalloc rather than musl's mallocng:
/// on the board a process's heap is one block that grows and shrinks only
/// at its top, and mallocng (a mapping per group, groups part-used across
/// its size classes) made it about twice what the page held; dlmalloc's
/// best fit with coalescing keeps it within about a third more.
struct Counting;
static IN_USE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

/// An allocation that fails is tried again for a while before giving up
/// (Rust ends a program whose allocation fails): on the board the kernel
/// makes room by swapping idle programs out to the SD card, which takes a
/// moment (its own wait gives up after 3 s).
const RETRY_FOR_MS: u32 = 4000;
const RETRY_STEP_MS: u32 = 50;

fn retry<F: FnMut() -> *mut u8>(mut f: F) -> *mut u8 {
    let mut p = f();
    let mut waited = 0;
    while p.is_null() && waited < RETRY_FOR_MS {
        // sleeping allocates nothing
        std::thread::sleep(std::time::Duration::from_millis(RETRY_STEP_MS as u64));
        waited += RETRY_STEP_MS;
        p = f();
    }
    p
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = retry(|| unsafe { System.alloc(l) });
        if !p.is_null() {
            let n = IN_USE.fetch_add(l.size(), Relaxed) + l.size();
            PEAK.fetch_max(n, Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        IN_USE.fetch_sub(l.size(), Relaxed);
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let q = retry(|| unsafe { System.realloc(p, l, new) });
        if !q.is_null() {
            if new >= l.size() {
                let n = IN_USE.fetch_add(new - l.size(), Relaxed) + new - l.size();
                PEAK.fetch_max(n, Relaxed);
            } else {
                IN_USE.fetch_sub(l.size() - new, Relaxed);
            }
        }
        q
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// On NOMMU Linux (RP2350), `mprotect` returns ENOSYS, which causes Rust's
/// `std` runtime startup (`stack_overflow::init`) to panic when it tries to
/// mark a guard page on the alternate signal stack. Override musl's weak
/// `mprotect` symbol as a no-op so startup succeeds.
#[cfg(all(target_os = "linux", target_env = "musl", target_arch = "arm"))]
#[no_mangle]
pub extern "C" fn mprotect(_addr: *mut u8, _len: usize, _prot: i32) -> i32 {
    0
}

/// Heap bytes in use now, and the most so far.
pub fn heap() -> (usize, usize) {
    (IN_USE.load(Relaxed), PEAK.load(Relaxed))
}

pub struct Opts {
    pub url: Option<String>,
    pub display: Option<String>,
    pub width: i32,
    pub height: i32,
    pub images: bool,
    /// The most bytes an image download may be
    pub img_bytes: usize,
    /// The largest an image is shown
    pub img_w: i32,
    pub img_h: i32,
    /// The most memory an image's decoder may use
    pub img_budget: usize,
    /// The most bytes of a page kept (the rest is cut off)
    pub page_bytes: usize,
    /// The most bytes a page's images may take on the X server
    pub img_keep: usize,
    /// Load only the images within a screen of the view (and give back
    /// those far from it when the server's share is full)
    pub img_near: bool,
    pub user_agent: String,
}

const USAGE: &str = "usage: xweb [options] [URL]
  -display HOST:N    the X server (default $DISPLAY)
  -geometry WxH      window size (default 640x480)
  -images            load images (off by default; Ctrl+I toggles)
  -noimages          don't load images (default)
  -imgkb N           largest image download, KB (default 200)
  -imgsize WxH       largest image shown (default 480x360)
  -imgmem N          memory an image's decoder may use, KB (default 1024)
  -imgkeep N         the most a page's images take on the X server, KB
                     (default 8192)
  -pagekb N          most of a page kept, KB (default 512)
  -imgnear           load only images within a screen of the view, and let
                     go of those far from it to make room
  -imgall            load every image of a page (default)
  -ua STRING         the User-Agent header
  -dump URL          print the page as text and exit (no X needed)
  -get URL FILE      save what URL gives in FILE, as it arrives (no X
                     needed; HTTPS certificates checked as for pages)
  -dumpimages URL    the same, and load and measure its images
On a palette display (the board's HDMI screen) the memory defaults are
smaller, and images load as they come near: -imgkb 128 -imgsize 320x240
-imgmem 448 -imgkeep 256 -pagekb 256 -imgnear";

fn num(a: Option<String>) -> usize {
    a.and_then(|s| s.parse().ok()).unwrap_or_else(|| {
        eprintln!("{USAGE}");
        exit(2)
    })
}

fn size(a: Option<String>) -> (i32, i32) {
    a.as_deref()
        .and_then(|s| s.split_once('x'))
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .unwrap_or_else(|| {
            eprintln!("{USAGE}");
            exit(2)
        })
}

fn main() {
    // The JPEG decoder runs a thread per colour component for bigger
    // pictures (the only threads here); Rust's default of 2 MiB of stack
    // each is far too much on the board, where every stack comes out of
    // the few MB all programs share. Their loops need little.
    if std::env::var_os("RUST_MIN_STACK").is_none() {
        std::env::set_var("RUST_MIN_STACK", "32768");
    }
    let mut o = Opts {
        url: None,
        display: None,
        width: 640,
        height: 480,
        images: false,
        img_bytes: 200 * 1024,
        img_w: 480,
        img_h: 360,
        img_budget: 1024 * 1024,
        page_bytes: 512 * 1024,
        img_keep: 8192 * 1024,
        img_near: false,
        // "Mobile": sites send their small-screen pages, which suit 640x480
        user_agent: "xweb/0.1 (X11; RP2350 Linux; Mobile)".into(),
    };
    let mut dump: Option<(String, bool)> = None;
    let mut get: Option<(String, String)> = None;
    // which of the memory options were given: the rest get frugal defaults
    // on a small server
    let (mut set_kb, mut set_size, mut set_mem, mut set_keep, mut set_page, mut set_near) =
        (false, false, false, false, false, false);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-display" => o.display = args.next(),
            "-geometry" | "-g" => (o.width, o.height) = size(args.next()),
            "-images" => o.images = true,
            "-noimages" => o.images = false,
            "-imgkb" => {
                o.img_bytes = num(args.next()) * 1024;
                set_kb = true;
            }
            "-imgsize" => {
                (o.img_w, o.img_h) = size(args.next());
                set_size = true;
            }
            "-imgmem" => {
                o.img_budget = num(args.next()) * 1024;
                set_mem = true;
            }
            "-imgkeep" => {
                o.img_keep = num(args.next()) * 1024;
                set_keep = true;
            }
            "-pagekb" => {
                o.page_bytes = num(args.next()) * 1024;
                set_page = true;
            }
            "-imgnear" | "-imgall" => {
                o.img_near = a == "-imgnear";
                set_near = true;
            }
            "-ua" => o.user_agent = args.next().unwrap_or_default(),
            "-dump" => dump = Some((args.next().unwrap_or_default(), false)),
            "-get" => match (args.next(), args.next()) {
                (Some(u), Some(f)) => get = Some((u, f)),
                _ => {
                    eprintln!("{USAGE}");
                    exit(2)
                }
            },
            "-dumpimages" => dump = Some((args.next().unwrap_or_default(), true)),
            "-h" | "-help" | "--help" => {
                println!("{USAGE}");
                return;
            }
            _ if !a.starts_with('-') => o.url = Some(a),
            _ => {
                eprintln!("{USAGE}");
                exit(2)
            }
        }
    }
    if let Some((u, f)) = get {
        exit(app::download(&o, &u, &f));
    }
    if let Some((u, imgs)) = dump {
        o.img_w = o.img_w.max(16);
        o.img_h = o.img_h.max(16);
        exit(app::dump(&o, &u, imgs));
    }
    let x = match x11::X11::open(o.display.as_deref()) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            exit(1)
        }
    };
    // A palette display is the board's own, whose server and this program
    // share a few MB: keep what the page holds, here and there, small.
    if x.palette_screen() {
        if !set_kb {
            o.img_bytes = 128 * 1024;
        }
        if !set_size {
            (o.img_w, o.img_h) = (320, 240);
        }
        if !set_mem {
            o.img_budget = 448 * 1024;
        }
        if !set_keep {
            o.img_keep = 256 * 1024;
        }
        if !set_near {
            o.img_near = true;
        }
        if !set_page {
            o.page_bytes = 256 * 1024;
        }
    }
    o.img_w = o.img_w.max(16);
    o.img_h = o.img_h.max(16);
    app::App::new(x, o).run();
}
