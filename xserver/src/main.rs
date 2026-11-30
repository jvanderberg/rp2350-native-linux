// SPDX-License-Identifier: MIT
//! crystalX on the board: the core X11 protocol of crystalX
//! (github.com/jvanderberg/crystalx), cut down for the RP2350's glass
//! display. No RENDER, XKEYBOARD or HIDPI, one X pixel to a device pixel,
//! and a screen of depth 2 or 4 (or 24 for tests). Linux's consoles do the
//! rest: one server per console, with its own display number.

mod colors;
mod control;
mod draw;
mod face;
mod font;
mod keymap;
mod mem;
mod net;
mod png;
mod proto;
mod raster;
mod screen;
mod server;
mod visual;
mod window;

use net::{Msg, Notify};
use server::Server;
use std::sync::{mpsc, Arc, Mutex};

#[global_allocator]
static HEAP: mem::Counting = mem::Counting;

const USAGE: &str = "usage: crystalx [:N] [--tcp [ADDR]] [--depth N] [--size WxH] [--verbose]
  :N              display number: the socket /tmp/.X11-unix/XN (default :0)
  --tcp [ADDR]    also listen on TCP port 6000+N at ADDR (default 127.0.0.1)
  --depth N       the screen's depth: 4 (the 16 VGA colours, the default),
                  2 (four greys) or 24 (TrueColor)
  --size WxH      the screen (default 640x480)
  --verbose       log clients, fonts and errors
  --trace         and every request
Commands on stdin drive it for tests (list, dump DIR, move, click, key, type, quit).";

struct Args {
    display: u32,
    tcp: Option<String>,
    size: (i32, i32),
    verbose: bool,
    trace: bool,
}

fn die<T>(m: &str) -> T {
    eprintln!("{m}");
    std::process::exit(2)
}

fn parse_args() -> Args {
    let mut a = Args { display: 0, tcp: None, size: (640, 480), verbose: false, trace: false };
    let mut depth = 4;
    let v: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < v.len() {
        let s = v[i].as_str();
        let next = |i: &mut usize| -> Option<String> {
            if *i + 1 < v.len() && !v[*i + 1].starts_with('-') && !v[*i + 1].starts_with(':') {
                *i += 1;
                Some(v[*i].clone())
            } else {
                None
            }
        };
        match s {
            _ if s.starts_with(':') => a.display = s[1..].parse().unwrap_or_else(|_| die(USAGE)),
            "--tcp" => a.tcp = Some(next(&mut i).unwrap_or_else(|| "127.0.0.1".into())),
            "--depth" => depth = next(&mut i).and_then(|x| x.parse::<u8>().ok()).unwrap_or_else(|| die(USAGE)),
            "--size" => {
                let t = next(&mut i).unwrap_or_default();
                let p: Vec<i32> = t.split('x').filter_map(|x| x.parse().ok()).collect();
                if p.len() != 2 || p[0] < 1 || p[1] < 1 {
                    die::<()>(USAGE);
                }
                a.size = (p[0], p[1]);
            }
            "--verbose" | "-v" => a.verbose = true,
            "--trace" => {
                a.verbose = true;
                a.trace = true
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                std::process::exit(0)
            }
            _ => die(USAGE),
        }
        i += 1;
    }
    if let Err(e) = visual::set(depth) {
        die::<()>(&format!("crystalx: {e}"));
    }
    a
}

/// Handle one message from the network or stdin; false to quit.
fn handle(srv: &mut Server, msg: Msg, notify: &Notify) -> bool {
    match msg {
        Msg::Accept(serial, stream, display) => match srv.free_client_id() {
            Some(cid) => match net::start(serial, stream, notify.clone()) {
                Ok((tx, s)) => {
                    srv.connect(cid, tx, s, display);
                    srv.conns.insert(serial, cid);
                    if srv.verbose {
                        eprintln!("crystalx: client {cid} connected");
                    }
                }
                Err(e) => eprintln!("crystalx: {e}"),
            },
            None => eprintln!("crystalx: too many clients"),
        },
        Msg::Data(serial, b) => {
            if let Some(&cid) = srv.conns.get(&serial) {
                srv.data(cid, &b);
            }
        }
        Msg::Closed(serial) => {
            if let Some(cid) = srv.conns.remove(&serial) {
                srv.close_client(cid);
            }
        }
        Msg::Cmd(line) => {
            if !control::run(srv, &line) {
                return false;
            }
        }
    }
    srv.flush();
    true
}

fn main() {
    let args = parse_args();
    let (tx, rx) = mpsc::channel::<Msg>();
    let tx = Mutex::new(tx);
    let notify: Notify = Arc::new(move |m| {
        let _ = tx.lock().unwrap().send(m);
    });
    // millimetres as if 96 pixels made an inch
    let mm = (args.size.0 * 254 / 960, args.size.1 * 254 / 960);
    let mut srv = Server::new(1, args.size, mm);
    if args.verbose {
        let (now, peak) = mem::usage();
        eprintln!("crystalx: heap {} KiB at start (peak {} KiB)", now / 1024, peak / 1024);
    }
    srv.verbose = args.verbose;
    srv.trace = args.trace;
    match net::listen(args.display, args.tcp.clone(), notify.clone()) {
        Ok(at) => eprintln!(
            "crystalx: display :{} at {} ({}x{}, depth {})",
            args.display,
            at.join(" and "),
            args.size.0,
            args.size.1,
            visual::get().depth
        ),
        Err(e) => die::<()>(&format!("crystalx: can't listen: {e}")),
    }
    let cmds = notify.clone();
    std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(move || {
            let mut line = String::new();
            while std::io::stdin().read_line(&mut line).is_ok_and(|n| n > 0) {
                cmds(Msg::Cmd(line.trim().to_string()));
                line.clear();
            }
        })
        .expect("can't start a thread");
    for m in rx {
        if !handle(&mut srv, m, &notify) {
            break;
        }
        screen::handle(&mut srv);
        srv.fe.clear();
        srv.dirty.clear();
    }
}

/// No MMU on the board: mprotect is ENOSYS, and std's guard pages (for its
/// stack overflow handler) can't exist anyway. Succeed and do nothing.
#[cfg(all(target_os = "linux", target_arch = "arm", target_env = "musl"))]
#[no_mangle]
pub extern "C" fn mprotect(_addr: *mut u8, _len: usize, _prot: i32) -> i32 {
    0
}
