// SPDX-License-Identifier: MIT
//! crystalX on the board: the core X11 protocol of crystalX
//! (github.com/jvanderberg/crystalx), cut down for the RP2350's glass
//! display. No RENDER, XKEYBOARD or HIDPI, one X pixel to a device pixel,
//! and a screen of depth 2 or 4 (or 24 for tests). Linux's consoles do the
//! rest: one server per console, with its own display number.

mod bitmap_font;
mod colors;
mod control;
mod draw;
mod face;
mod font;
#[cfg(target_os = "linux")]
mod glass;
#[cfg(target_os = "linux")]
mod input;
mod keymap;
mod layout;
mod mem;
mod net;
mod png;
mod proto;
mod raster;
mod region;
mod screen;
mod server;
mod visual;
mod window;

use net::{Msg, Notify};
use server::Server;
use std::sync::{mpsc, Arc, Mutex};

#[global_allocator]
static HEAP: mem::Counting = mem::Counting;

const USAGE: &str =
    "usage: crystalx [:N] [--glass [VT]] [--tcp [ADDR]] [--depth N] [--size WxH] [--verbose]
  :N              display number: the socket /tmp/.X11-unix/XN (default :0)
  --glass [VT]    show it on the glass display, as console VT (default: the
                  console stdin is), input from /dev/input; ends with its
                  last client
  --once          end with the last client
  --listen-fd FD  the display's socket, already listening (from glassterm)
                  instead of binding /tmp/.X11-unix/XN
  --conn-fd FD    a client already accepted on it: the first
  --tcp [ADDR]    also listen on TCP port 6000+N at ADDR (default 127.0.0.1)
  --depth N       the screen's depth: 4 (the 16 VGA colours, the default),
                  2 (four greys) or 24 (TrueColor)
  --size WxH      the screen (default 640x480)
  --verbose       log clients, fonts and errors
  --trace         and every request
Commands on stdin drive it for tests (list, dump DIR, move, click, key, type, quit).";

struct Args {
    display: u32,
    /// The glass display: Some(0) for stdin's console.
    glass: Option<u32>,
    once: bool,
    tcp: Option<String>,
    /// The display's socket and a first client, handed over (`net::Inherited`).
    inherited: net::Inherited,
    size: (i32, i32),
    verbose: bool,
    trace: bool,
}

fn die<T>(m: &str) -> T {
    eprintln!("{m}");
    std::process::exit(2)
}

fn parse_args() -> Args {
    let mut a = Args {
        display: 0,
        glass: None,
        once: false,
        tcp: None,
        inherited: net::Inherited::default(),
        size: (640, 480),
        verbose: false,
        trace: false,
    };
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
            "--glass" => {
                a.glass = Some(
                    next(&mut i)
                        .map(|x| x.parse().unwrap_or_else(|_| die(USAGE)))
                        .unwrap_or(0),
                );
                a.once = true;
            }
            "--once" => a.once = true,
            "--listen-fd" => {
                a.inherited.listener = Some(
                    next(&mut i)
                        .and_then(|x| x.parse().ok())
                        .unwrap_or_else(|| die(USAGE)),
                )
            }
            "--conn-fd" => {
                a.inherited.conn = Some(
                    next(&mut i)
                        .and_then(|x| x.parse().ok())
                        .unwrap_or_else(|| die(USAGE)),
                )
            }
            "--tcp" => a.tcp = Some(next(&mut i).unwrap_or_else(|| "127.0.0.1".into())),
            "--depth" => {
                depth = next(&mut i)
                    .and_then(|x| x.parse::<u8>().ok())
                    .unwrap_or_else(|| die(USAGE))
            }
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

/// The glass display and its input, if the server is on it.
#[derive(Default)]
struct Board {
    #[cfg(target_os = "linux")]
    glass: Option<glass::Glass>,
    #[cfg(target_os = "linux")]
    input: input::State,
    /// End with the last client, once there was one.
    once: bool,
    had_client: bool,
    /// Quitting because the last client closed (not for a signal).
    last_closed: bool,
}

/// Handle one message from the network, stdin, a signal or an input
/// device; false to quit.
fn handle(srv: &mut Server, board: &mut Board, msg: Msg, notify: &Notify) -> bool {
    match msg {
        Msg::Accept(serial, stream) => match srv.free_client_id() {
            Some(cid) => match net::start(serial, stream, notify.clone()) {
                Ok((tx, s)) => {
                    srv.connect(cid, tx, s);
                    srv.conns.insert(serial, cid);
                    board.had_client = true;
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
            if board.once && srv.conns.is_empty() {
                board.last_closed = true;
                return false;
            }
        }
        #[cfg(target_os = "linux")]
        Msg::Signal(sig) => match (sig, board.glass.as_mut()) {
            (libc::SIGUSR1, Some(g)) => g.release(srv),
            (libc::SIGUSR2, Some(g)) => {
                g.acquire(srv);
                board.input.reset();
            }
            (libc::SIGUSR1 | libc::SIGUSR2, None) => {}
            _ => return false,
        },
        #[cfg(target_os = "linux")]
        Msg::Input(ty, code, value) => {
            if let Some(g) = board.glass.as_mut().filter(|g| g.active) {
                if let Some(vt) = board.input.event(srv, g, ty, code, value) {
                    g.switch_to(vt);
                }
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
        eprintln!(
            "crystalx: heap {} KiB at start (peak {} KiB)",
            now / 1024,
            peak / 1024
        );
    }
    srv.verbose = args.verbose;
    srv.trace = args.trace;
    match net::listen(
        args.display,
        args.tcp.clone(),
        args.inherited,
        notify.clone(),
    ) {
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
    net::spawn(move || {
        let mut line = String::new();
        while std::io::stdin().read_line(&mut line).is_ok_and(|n| n > 0) {
            cmds(Msg::Cmd(line.trim().to_string()));
            line.clear();
        }
    });
    let mut board = Board {
        once: args.once,
        ..Board::default()
    };
    #[cfg(target_os = "linux")]
    if let Some(vt) = args.glass {
        let vt = if vt == 0 {
            glass::stdin_vt().unwrap_or_else(|| die("crystalx: stdin isn't a console: --glass VT"))
        } else {
            vt
        };
        glass::signals(notify.clone());
        match glass::Glass::open(vt, &mut srv) {
            Ok(g) => {
                let active = g.active;
                board.glass = Some(g);
                input::start(notify.clone(), active);
                if active {
                    board.input.reset();
                }
            }
            Err(e) => die::<()>(&format!("crystalx: {e}")),
        }
    }
    let mut check = std::env::var_os("CRYSTALX_DAMAGECHECK").map(|_| (Vec::new(), 0u64));
    // held from the decision to end until the process exits (`accept_gate`)
    let mut gate = None;
    loop {
        // a draw waiting: no longer than until it's due
        let due = board_due(&board);
        let m = match due {
            Some(d) => match rx.recv_timeout(d) {
                Ok(m) => Some(m),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            },
            None => match rx.recv() {
                Ok(m) => Some(m),
                Err(_) => break,
            },
        };
        if let Some(m) = m {
            // a copy to the framebuffer reads the screen: only input (which
            // draws nothing) goes on while one is under way
            #[cfg(target_os = "linux")]
            if !matches!(m, Msg::Input(..)) {
                if let Some(g) = board.glass.as_ref() {
                    g.settle();
                }
            }
            if !handle(&mut srv, &mut board, m, &notify) {
                if board.last_closed && args.inherited.listener.is_some() {
                    // a client may have connected meanwhile: the gate
                    // held, every connection taken is in rx, and the rest
                    // are left for glassterm
                    let mut g = net::accept_gate();
                    *g = true;
                    let pending: Vec<Msg> = rx.try_iter().collect();
                    if pending.iter().any(|m| matches!(m, Msg::Accept(..))) {
                        *g = false;
                        drop(g);
                        board.last_closed = false;
                        for m in pending {
                            notify(m);
                        }
                        continue;
                    }
                    gate = Some(g);
                }
                break;
            }
        }
        #[cfg(target_os = "linux")]
        if !srv.fe.is_empty() || srv.layout_dirty {
            if let Some(g) = board.glass.as_ref() {
                g.settle();
            }
        }
        screen::handle(&mut srv);
        if srv.layout_dirty {
            srv.refresh();
        }
        #[cfg(target_os = "linux")]
        if let Some(g) = board.glass.as_mut() {
            g.note(&srv);
            g.draw(&mut srv);
        }
        if let Some(c) = check.as_mut() {
            damage_check(c, &srv);
        }
        srv.fe.clear();
        srv.dirty.clear();
        srv.dirty_rows.clear();
    }
    // the console back as it was (Glass's drop)
    #[cfg(target_os = "linux")]
    drop(board);
    if gate.is_some() {
        // exit with it held: no accept between here and the end
        std::process::exit(0);
    }
}

/// Debug: a copy of the screen kept by its noted rows only, checked
/// against it (a row drawn but not noted leaves the glass's framebuffers
/// different).
fn damage_check(c: &mut (Vec<u8>, u64), srv: &Server) {
    let scr = srv.screen.borrow();
    let raster::Buf::Packed { bits, v, .. } = &scr.d else {
        return;
    };
    let row = scr.pw as usize * *bits as usize / 8;
    c.1 += 1;
    if c.0.len() != v.len() {
        c.0 = v.to_vec();
        return;
    }
    for &(a, b) in &srv.dirty_rows {
        let (a, b) = (a.max(0) as usize, (b.max(0) as usize).min(scr.ph as usize));
        if a < b {
            c.0[a * row..b * row].copy_from_slice(&v[a * row..b * row]);
        }
    }
    let bad: Vec<usize> = (0..scr.ph as usize)
        .filter(|&y| c.0[y * row..(y + 1) * row] != v[y * row..(y + 1) * row])
        .collect();
    if !bad.is_empty() {
        eprintln!(
            "damage: loop {}: {} rows not noted, {}..{}",
            c.1,
            bad.len(),
            bad[0],
            bad[bad.len() - 1] + 1
        );
        c.0.copy_from_slice(v);
    }
}

fn board_due(board: &Board) -> Option<std::time::Duration> {
    #[cfg(target_os = "linux")]
    if let Some(g) = board.glass.as_ref() {
        return g.due();
    }
    let _ = board;
    None
}

/// No MMU on the board: mprotect is ENOSYS, and std's guard pages (for its
/// stack overflow handler) can't exist anyway. Succeed and do nothing.
#[cfg(all(target_os = "linux", target_arch = "arm", target_env = "musl"))]
#[no_mangle]
pub extern "C" fn mprotect(_addr: *mut u8, _len: usize, _prot: i32) -> i32 {
    0
}
