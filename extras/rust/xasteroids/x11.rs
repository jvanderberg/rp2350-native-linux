//! x11.rs - a small X11 client: the part of ../../lib/x11.h this game needs,
//! in Rust. It speaks the protocol over a socket, so there is no Xlib.
//!
//! - **Connecting.** DISPLAY is HOST:N (TCP port 6000+N), :N or unix:N
//!   (the local socket), or a socket path. A MIT-MAGIC-COOKIE-1 for it in
//!   $XAUTHORITY (default ~/.Xauthority) is sent if there is one, so
//!   `ssh -Y` works. With no DISPLAY, on a console of the board's glass
//!   (HDMI) display, a program on console N is display :N and starts that
//!   console's server (`crystalx :N --glass N`, or $CRYSTALX) if none
//!   answers; $GLASS (WxH or WxHxDEPTH) picks its screen.
//! - **Drawing** goes to a back buffer the window's size, shown by
//!   `present`; on a paletted screen (the glass display, depth 2 or 4) the
//!   program draws in the window itself, whose pixels the server keeps
//!   (`frame() == window`), and nothing is copied.
//! - **Colours:** `rgb` gives a pixel value; on a StaticGray or
//!   StaticColor screen the nearest of its colours.
//! - **Input:** key presses and releases (`key` is ASCII for printable
//!   keys, else an X keysym, `K_*`), resizes and the close button.
//! - **Fences:** `fence` after a frame, so the program is never more than
//!   one frame ahead of the server.
#![allow(dead_code)]

use crate::os;
use std::fs::File;
use std::io::Read;

pub const EV_KEY_DOWN: i32 = 1;
pub const EV_KEY_UP: i32 = 2;
pub const EV_RESIZE: i32 = 3;
pub const EV_CLOSE: i32 = 4;

pub const K_RETURN: i32 = 0xff0d;
pub const K_ESCAPE: i32 = 0xff1b;
pub const K_LEFT: i32 = 0xff51;
pub const K_UP: i32 = 0xff52;
pub const K_RIGHT: i32 = 0xff53;
pub const K_DOWN: i32 = 0xff54;
pub const K_KP_ENTER: i32 = 0xff8d;
pub const K_CONTROL_L: i32 = 0xffe3;
pub const K_CONTROL_R: i32 = 0xffe4;

/// GC functions, for `function`
pub const GX_COPY: u32 = 3;
pub const GX_OR: u32 = 7;

#[derive(Clone, Copy)]
pub struct Event {
    pub kind: i32,
    pub key: i32,
}

const OUT_MAX: usize = 16384;

pub struct X {
    fd: i32,
    dead: bool,
    out: Vec<u8>,
    seq: u32,
    /// bytes sent to the server so far
    pub sent: u64,
    id_base: u32,
    id_next: u32,
    root: u32,
    depth: u32,
    bpp: u32,
    cmap: u32,
    pub screen_w: i32,
    pub screen_h: i32,
    masks: [u32; 3],
    pal: Vec<u32>,
    win: u32,
    back: u32,
    gc: u32,
    color: u32,
    target: u32,
    bg: u32,
    wm_protocols: u32,
    wm_delete: u32,
    min_kc: u32,
    kc_count: u32,
    syms_per: u32,
    keysyms: Vec<u32>,
    queue: Vec<Event>,
    expose: bool,
    fence_seq: u32,
    fence_on: bool,
    /// the window's size now
    pub width: i32,
    pub height: i32,
}

fn get16(b: &[u8], i: usize) -> u32 {
    b[i] as u32 | (b[i + 1] as u32) << 8
}

fn get32(b: &[u8], i: usize) -> u32 {
    get16(b, i) | get16(b, i + 2) << 16
}

/// A NUL-terminated copy of s, for C.
fn cstr(s: &str) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::new();
    v.extend_from_slice(s.as_bytes());
    v.push(0);
    v
}

/// The bytes of a C char array up to its NUL.
fn until_nul(b: &[u8]) -> &[u8] {
    let mut n = 0;
    while n < b.len() && b[n] != 0 {
        n += 1;
    }
    &b[..n]
}

fn parse_int(b: &[u8]) -> i32 {
    let mut v = 0;
    let mut i = 0;
    while i < b.len() && b[i] >= b'0' && b[i] <= b'9' {
        v = v * 10 + (b[i] - b'0') as i32;
        i += 1;
    }
    v
}

fn connect_unix(path: &str) -> i32 {
    let mut sa = os::SockaddrUn::new();
    let p = path.as_bytes();
    if p.len() >= sa.path.len() {
        return -1;
    }
    let mut i = 0;
    while i < p.len() {
        sa.path[i] = p[i];
        i += 1;
    }
    let s = unsafe { os::socket(os::AF_UNIX, os::SOCK_STREAM, 0) };
    if s < 0 {
        return -1;
    }
    let size = std::mem::size_of::<os::SockaddrUn>() as u32;
    let sp = &sa as *const os::SockaddrUn as *const u8;
    if unsafe { os::connect(s, sp, size) } < 0 {
        unsafe { os::close(s) };
        return -1;
    }
    s
}

fn connect_tcp(host: &str, port: i32) -> i32 {
    let h = cstr(host);
    let service = cstr(&port.to_string());
    let hints = os::Addrinfo {
        flags: 0,
        family: 0,
        socktype: os::SOCK_STREAM,
        protocol: 0,
        addrlen: 0,
        addr: 0 as *mut u8,
        canonname: 0 as *mut u8,
        next: 0 as *mut os::Addrinfo,
    };
    let mut res: *mut os::Addrinfo = 0 as *mut os::Addrinfo;
    if unsafe { os::getaddrinfo(h.as_ptr(), service.as_ptr(), &hints, &mut res) } != 0 {
        return -1;
    }
    let mut s = -1;
    let mut ai = res;
    while !ai.is_null() {
        let a = unsafe { &*ai };
        let fd = unsafe { os::socket(a.family, a.socktype, a.protocol) };
        if fd >= 0 {
            if unsafe { os::connect(fd, a.addr, a.addrlen) } == 0 {
                s = fd;
                break;
            }
            unsafe { os::close(fd) };
        }
        ai = a.next;
    }
    unsafe { os::freeaddrinfo(res) };
    if s >= 0 {
        let one: i32 = 1;
        unsafe { os::setsockopt(s, os::IPPROTO_TCP, os::TCP_NODELAY, &one, 4) };
    }
    s
}

/// DISPLAY's host and number: "host:N.S" gives ("host", N).
fn split_display(d: &str) -> Option<(String, i32)> {
    let b = d.as_bytes();
    let mut colon = b.len();
    while colon > 0 && b[colon - 1] != b':' {
        colon -= 1;
    }
    if colon == 0 {
        return None;
    }
    let host = String::from_utf8_lossy(&b[..colon - 1]).to_string();
    Some((host, parse_int(&b[colon..])))
}

fn connect_display(d: &str) -> i32 {
    if d.as_bytes()[0] == b'/' {
        return connect_unix(d);
    }
    match split_display(d) {
        None => -1,
        Some((host, n)) => {
            if host.len() == 0 || host == "unix" {
                connect_unix(&format!("/tmp/.X11-unix/X{}", n))
            } else {
                connect_tcp(&host, 6000 + n)
            }
        }
    }
}

/// The console whose glassterm has this terminal (a pty): its
/// /run/glassterm.N says "PID PTY". 0 if none.
fn glassterm_vt(tty: &str) -> i32 {
    let mut n = 1;
    while n < 64 {
        let path = format!("/run/glassterm.{}", n);
        if let Ok(mut f) = File::open(&path) {
            let mut s = String::new();
            if f.read_to_string(&mut s).is_ok() {
                let mut it = s.split_whitespace();
                let pid = parse_int(it.next().unwrap_or("").as_bytes());
                let pts = it.next().unwrap_or("");
                if pid > 0 && pts == tty && unsafe { os::kill(pid, 0) } == 0 {
                    return n;
                }
            }
        }
        n += 1;
    }
    0
}

/// On the glass display with no DISPLAY: console N is display :N, and
/// its server is started if none answers. The connection and the
/// display's name, or None.
fn glass_display() -> Option<(i32, String)> {
    let mut buf = [0u8; 64];
    if unsafe { os::ttyname_r(0, buf.as_mut_ptr(), buf.len()) } != 0 {
        return None;
    }
    let tty = String::from_utf8_lossy(until_nul(&buf)).to_string();
    let mut n = 0;
    if tty.starts_with("/dev/tty") {
        n = parse_int(&tty.as_bytes()[8..]);
    }
    if n <= 0 {
        n = glassterm_vt(&tty);
    }
    if n <= 0 {
        return None;
    }
    let d = format!(":{}", n);
    let fd = connect_display(&d);
    if fd >= 0 {
        return Some((fd, d));
    }
    let mut size = String::from("640x480");
    let mut depth = String::from("4");
    if let Ok(g) = std::env::var("GLASS") {
        let parts: Vec<&str> = g.split('x').collect();
        if parts.len() >= 2 {
            size = format!("{}x{}", parse_int(parts[0].as_bytes()), parse_int(parts[1].as_bytes()));
        }
        if parts.len() >= 3 {
            depth = format!("{}", parse_int(parts[2].as_bytes()));
        }
    }
    let server = match std::env::var("CRYSTALX") {
        Ok(s) if s.len() > 0 => s,
        _ => String::from("crystalx"),
    };
    let a0 = cstr(&server);
    let a1 = cstr(&d);
    let a2 = cstr("--glass");
    let a3 = cstr(&format!("{}", n));
    let a4 = cstr("--size");
    let a5 = cstr(&size);
    let a6 = cstr("--depth");
    let a7 = cstr(&depth);
    let argv: [*const u8; 9] = [
        a0.as_ptr(),
        a1.as_ptr(),
        a2.as_ptr(),
        a3.as_ptr(),
        a4.as_ptr(),
        a5.as_ptr(),
        a6.as_ptr(),
        a7.as_ptr(),
        0 as *const u8,
    ];
    let null = cstr("/dev/null");
    let pid = unsafe { os::fork() };
    if pid < 0 {
        return None;
    }
    if pid == 0 {
        unsafe {
            let fd = os::open(null.as_ptr(), os::O_RDWR, 0);
            os::setsid();
            if fd >= 0 {
                os::dup2(fd, 0);
            }
            os::execvp(a0.as_ptr(), argv.as_ptr());
            os::_exit(127);
        }
    }
    // up to 10 s for it to listen
    let mut i = 0;
    while i < 200 {
        let fd = connect_display(&d);
        if fd >= 0 {
            return Some((fd, d));
        }
        sleep_ms(50);
        i += 1;
    }
    None
}

pub fn now_ms() -> i64 {
    let mut ts = os::Timespec { sec: 0, nsec: 0 };
    unsafe { os::clock_gettime(os::CLOCK_MONOTONIC, &mut ts) };
    ts.sec * 1000 + ts.nsec as i64 / 1000000
}

pub fn sleep_ms(ms: i64) {
    let ts = os::Timespec { sec: ms / 1000, nsec: (ms % 1000 * 1000000) as os::CLong };
    let mut rem = os::Timespec { sec: 0, nsec: 0 };
    unsafe { os::nanosleep(&ts, &mut rem) };
}

/// The MIT-MAGIC-COOKIE-1 for display d, connected on fd, from the
/// authority file, looked up as Xlib does: a local connection matches
/// family Local (256) with this host's name, a TCP one family Internet
/// (0) with the server's IPv4 address; family Wild (65535) matches any.
fn cookie(d: &str, fd: i32) -> Vec<u8> {
    let none: Vec<u8> = Vec::new();
    let num = match split_display(d) {
        Some((_, n)) => n.to_string(),
        None => return none,
    };
    let host = match split_display(d) {
        Some((h, _)) => h,
        None => String::new(),
    };
    let mut peer = [0u8; 4];
    let mut have_peer = false;
    let mut local = true;
    let mut sa = [0u8; 128];
    let mut sl: u32 = 128;
    if unsafe { os::getpeername(fd, sa.as_mut_ptr(), &mut sl) } == 0 {
        let fam = os::sa_family(&sa);
        if fam == os::AF_INET {
            peer = [sa[4], sa[5], sa[6], sa[7]];
            have_peer = true;
            local = sa[4] == 127;
        } else if fam == os::AF_INET6 {
            // ::1 is local; ::ffff:a.b.c.d is IPv4
            let mut zero10 = true;
            let mut i = 8;
            while i < 18 {
                if sa[i] != 0 {
                    zero10 = false;
                }
                i += 1;
            }
            if zero10 && sa[18] == 0xff && sa[19] == 0xff {
                peer = [sa[20], sa[21], sa[22], sa[23]];
                have_peer = true;
                local = sa[20] == 127;
            } else {
                let mut lo = true;
                let mut i = 8;
                while i < 23 {
                    if sa[i] != 0 {
                        lo = false;
                    }
                    i += 1;
                }
                local = lo && sa[23] == 1;
            }
        }
    }
    let mut hn = [0u8; 256];
    unsafe { os::gethostname(hn.as_mut_ptr(), 255) };
    let me = until_nul(&hn).to_vec();
    if !local && host.as_bytes() == &me[..] {
        local = true;
    }
    let file = match std::env::var("XAUTHORITY") {
        Ok(f) if f.len() > 0 => f,
        _ => match std::env::var("HOME") {
            Ok(h) => format!("{}/.Xauthority", h),
            Err(_) => return none,
        },
    };
    let mut data: Vec<u8> = Vec::new();
    match File::open(&file) {
        Ok(mut f) => {
            if f.read_to_end(&mut data).is_err() {
                return none;
            }
        }
        Err(_) => return none,
    }
    // entries: family, then address, number, name and data, each a
    // 16-bit big-endian length and its bytes
    let mut p = 0;
    while p + 2 <= data.len() {
        let family = (data[p] as u32) << 8 | data[p + 1] as u32;
        p += 2;
        let mut f: [(usize, usize); 4] = [(0, 0); 4];
        let mut ok = true;
        let mut i = 0;
        while i < 4 {
            if p + 2 > data.len() {
                ok = false;
                break;
            }
            let n = (data[p] as usize) << 8 | data[p + 1] as usize;
            p += 2;
            if p + n > data.len() {
                ok = false;
                break;
            }
            f[i] = (p, n);
            p += n;
            i += 1;
        }
        if !ok {
            break;
        }
        let addr = &data[f[0].0..f[0].0 + f[0].1];
        let number = &data[f[1].0..f[1].0 + f[1].1];
        let name = &data[f[2].0..f[2].0 + f[2].1];
        let value = &data[f[3].0..f[3].0 + f[3].1];
        if number != num.as_bytes() || name != b"MIT-MAGIC-COOKIE-1" || value.len() > 64 {
            continue;
        }
        if family == 65535
            || (local && family == 256 && addr == &me[..])
            || (!local && have_peer && family == 0 && addr == &peer[..])
        {
            return value.to_vec();
        }
    }
    none
}

impl X {
    /// Connect to display (None: $DISPLAY). Prints why and gives None on failure.
    pub fn open(display: Option<String>) -> Option<X> {
        let mut d = match display {
            Some(d) => d,
            None => std::env::var("DISPLAY").unwrap_or(String::new()),
        };
        let fd;
        if d.len() == 0 {
            match glass_display() {
                Some((f, name)) => {
                    fd = f;
                    d = name;
                }
                None => {
                    eprintln!("x11: set DISPLAY to the X server, e.g. DISPLAY=192.168.1.2:0");
                    return None;
                }
            }
        } else {
            fd = connect_display(&d);
            if fd < 0 {
                eprintln!("x11: can't connect to the X server at {}", d);
                return None;
            }
        }
        let mut x = X {
            fd,
            dead: false,
            out: Vec::with_capacity(OUT_MAX),
            seq: 0,
            sent: 0,
            id_base: 0,
            id_next: 1,
            root: 0,
            depth: 0,
            bpp: 0,
            cmap: 0,
            screen_w: 0,
            screen_h: 0,
            masks: [0; 3],
            pal: Vec::new(),
            win: 0,
            back: 0,
            gc: 0,
            color: 0xffffffff,
            target: 0,
            bg: 0,
            wm_protocols: 0,
            wm_delete: 0,
            min_kc: 0,
            kc_count: 0,
            syms_per: 1,
            keysyms: Vec::new(),
            queue: Vec::new(),
            expose: false,
            fence_seq: 0,
            fence_on: false,
            width: 0,
            height: 0,
        };
        let ck = cookie(&d, fd);
        x.put8(b'l' as u32); // little-endian, protocol 11.0
        x.put8(0);
        x.put16(11);
        x.put16(0);
        x.put16(if ck.len() > 0 { 18 } else { 0 });
        x.put16(ck.len() as u32);
        x.put16(0);
        if ck.len() > 0 {
            for &c in b"MIT-MAGIC-COOKIE-1" {
                x.put8(c as u32);
            }
            x.put8(0); // 18 bytes, padded to 20
            x.put8(0);
            for &c in &ck {
                x.put8(c as u32);
            }
            while x.out.len() & 3 != 0 {
                x.put8(0);
            }
        }
        x.flush();
        let mut head = [0u8; 8];
        if !x.read_exact(&mut head) {
            eprintln!("x11: the X server at {} hung up", d);
            return None;
        }
        let len = get16(&head, 6) as usize * 4;
        let mut setup = vec![0u8; len];
        if !x.read_exact(&mut setup) {
            eprintln!("x11: no set-up reply from {}", d);
            return None;
        }
        if head[0] != 1 {
            let n = if head[0] == 0 { head[1] as usize } else { len };
            let why = String::from_utf8_lossy(&setup[..if n < len { n } else { len }]).to_string();
            eprintln!("x11: {} refused the connection: {}", d, why);
            eprintln!("x11: log in with ssh -Y, or on that machine try: xhost +ADDRESS-OF-THIS-ONE");
            return None;
        }
        if !x.parse_setup(&setup) {
            eprintln!(
                "x11: {} is neither a 24/32-bit TrueColor display nor a StaticGray or StaticColor one of 8 bits or fewer",
                d
            );
            return None;
        }

        // everything asked for in one batch: one round trip on a slow link
        x.req(101, 0, 2); // GetKeyboardMapping
        let (mk, kc) = (x.min_kc, x.kc_count);
        x.put8(mk);
        x.put8(kc);
        x.put16(0);
        let s_map = x.seq;
        let s_proto = x.atom_ask("WM_PROTOCOLS");
        let s_delete = x.atom_ask("WM_DELETE_WINDOW");
        let ncolors = x.pal.len() as u32;
        let mut s_colors = 0;
        if ncolors != 0 {
            x.req(91, 0, 2 + ncolors); // QueryColors: the whole palette
            let cm = x.cmap;
            x.put32(cm);
            let mut i = 0;
            while i < ncolors {
                x.put32(i);
                i += 1;
            }
            s_colors = x.seq;
        }
        let mut b = [0u8; 32];
        let mut extra: Vec<u8> = Vec::new();
        if x.reply(s_map, &mut b, &mut extra) {
            x.syms_per = b[1] as u32;
            let n = get32(&b, 4) as usize;
            let mut i = 0;
            while i < n && i * 4 + 4 <= extra.len() {
                x.keysyms.push(get32(&extra, i * 4));
                i += 1;
            }
        }
        if x.reply(s_proto, &mut b, &mut extra) {
            x.wm_protocols = get32(&b, 8);
        }
        if x.reply(s_delete, &mut b, &mut extra) {
            x.wm_delete = get32(&b, 8);
        }
        if ncolors != 0 && x.reply(s_colors, &mut b, &mut extra) {
            let n = get16(&b, 8) as usize;
            let mut i = 0;
            while i < n && i < x.pal.len() && 8 * i + 6 <= extra.len() {
                x.pal[i] = (get16(&extra, 8 * i) >> 8) << 16
                    | (get16(&extra, 8 * i + 2) >> 8) << 8
                    | get16(&extra, 8 * i + 4) >> 8;
                i += 1;
            }
        }
        if x.dead {
            return None;
        }
        Some(x)
    }

    /// Pick what we need out of the set-up reply.
    fn parse_setup(&mut self, b: &[u8]) -> bool {
        if b.len() < 32 {
            return false;
        }
        let nformats = b[21] as usize;
        self.id_base = get32(b, 4);
        self.min_kc = b[26] as u32;
        self.kc_count = b[27] as u32 - b[26] as u32 + 1;
        let p = 32 + ((get16(b, 16) as usize + 3) & !3); // after the vendor string
        let s = p + 8 * nformats; // the first screen
        if s + 40 > b.len() {
            return false;
        }
        self.root = get32(b, s);
        self.cmap = get32(b, s + 4);
        self.screen_w = get16(b, s + 20) as i32;
        self.screen_h = get16(b, s + 22) as i32;
        let visual = get32(b, s + 32);
        self.depth = b[s + 38] as u32;
        let mut i = 0;
        while i < nformats {
            if b[p + i * 8] as u32 == self.depth {
                self.bpp = b[p + i * 8 + 1] as u32;
            }
            i += 1;
        }
        // the root visual, among the screen's depths
        let mut q = s + 40;
        let mut ncolors = 0u32;
        let mut dd = 0;
        while dd < b[s + 39] as usize && q + 8 <= b.len() {
            let nv = get16(b, q + 2) as usize;
            q += 8;
            let mut v = 0;
            while v < nv && q + 24 <= b.len() {
                if get32(b, q) == visual {
                    let class = b[q + 4];
                    if class == 4 {
                        // TrueColor
                        self.masks = [get32(b, q + 8), get32(b, q + 12), get32(b, q + 16)];
                    } else if (class == 0 || class == 2) && self.depth <= 8 {
                        // StaticGray, StaticColor: the colormap's entries
                        ncolors = get16(b, q + 6);
                        if ncolors > 1 << self.depth {
                            ncolors = 1 << self.depth;
                        }
                    }
                }
                v += 1;
                q += 24;
            }
            dd += 1;
        }
        if ncolors != 0 {
            self.pal = vec![0u32; ncolors as usize];
            return self.bpp == 8;
        }
        self.masks[0] != 0 && self.bpp == 32
    }

    // ---- the connection ----

    fn lost(&mut self) {
        if !self.dead {
            self.dead = true;
            self.queue.push(Event { kind: EV_CLOSE, key: 0 });
        }
    }

    pub fn flush(&mut self) {
        let mut off = 0;
        while off < self.out.len() && !self.dead {
            let w = unsafe { os::write(self.fd, self.out[off..].as_ptr(), self.out.len() - off) };
            if w <= 0 {
                self.lost();
                break;
            }
            off += w as usize;
            self.sent += w as u64;
        }
        self.out.clear();
    }

    fn read_exact(&mut self, buf: &mut [u8]) -> bool {
        let mut off = 0;
        while off < buf.len() && !self.dead {
            let r = unsafe { os::read(self.fd, buf[off..].as_mut_ptr(), buf.len() - off) };
            if r <= 0 {
                self.lost();
                return false;
            }
            off += r as usize;
        }
        !self.dead
    }

    fn put8(&mut self, v: u32) {
        self.out.push(v as u8);
    }

    fn put16(&mut self, v: u32) {
        self.out.push(v as u8);
        self.out.push((v >> 8) as u8);
    }

    fn put32(&mut self, v: u32) {
        self.put16(v & 0xffff);
        self.put16(v >> 16);
    }

    /// Start a request len 4-byte words long.
    fn req(&mut self, opcode: u32, data: u32, len: u32) {
        if self.out.len() + len as usize * 4 > OUT_MAX {
            self.flush();
        }
        self.put8(opcode);
        self.put8(data);
        self.put16(len);
        self.seq = (self.seq + 1) & 0xffff;
    }

    fn new_id(&mut self) -> u32 {
        let id = self.id_base | self.id_next;
        self.id_next += 1;
        id
    }

    fn atom_ask(&mut self, name: &str) -> u32 {
        let n = name.len() as u32;
        self.req(16, 0, 2 + (n + 3) / 4); // InternAtom
        self.put16(n);
        self.put16(0);
        for &c in name.as_bytes() {
            self.put8(c as u32);
        }
        let mut k = n;
        while k & 3 != 0 {
            self.put8(0);
            k += 1;
        }
        self.seq
    }

    /// Read one message into b; a reply's extra data into extra. Its
    /// type, or -1.
    fn message(&mut self, b: &mut [u8; 32], extra: &mut Vec<u8>) -> i32 {
        if !self.read_exact(&mut b[..]) {
            return -1;
        }
        let t = (b[0] & 0x7f) as i32;
        let n = if t == 1 || t == 35 { get32(&b[..], 4) as usize * 4 } else { 0 };
        extra.clear();
        if n > 0 {
            extra.resize(n, 0);
            if !self.read_exact(&mut extra[..]) {
                return -1;
            }
        }
        t
    }

    /// Send what is buffered and wait for the reply to request `want`;
    /// events that come first are queued. False on an error or a lost link.
    fn reply(&mut self, want: u32, b: &mut [u8; 32], extra: &mut Vec<u8>) -> bool {
        self.flush();
        loop {
            let t = self.message(b, extra);
            if t < 0 {
                return false;
            }
            if (t == 0 || t == 1) && get16(&b[..], 2) == want {
                if t == 0 {
                    self.handle(b);
                    return false;
                }
                return true;
            }
            self.handle(b);
        }
    }

    fn keysym(&self, keycode: u32, state: u32) -> i32 {
        if keycode < self.min_kc || keycode >= self.min_kc + self.kc_count {
            return 0;
        }
        let i = ((keycode - self.min_kc) * self.syms_per) as usize;
        if i >= self.keysyms.len() {
            return 0;
        }
        let lo = self.keysyms[i];
        let mut hi = lo;
        if self.syms_per > 1 && i + 1 < self.keysyms.len() && self.keysyms[i + 1] != 0 {
            hi = self.keysyms[i + 1];
        }
        if lo >= b'a' as u32 && lo <= b'z' as u32 && hi == lo {
            hi = lo - b'a' as u32 + b'A' as u32;
        }
        if lo >= b'a' as u32 && lo <= b'z' as u32 && state & 2 != 0 {
            // Caps Lock
            return if state & 1 != 0 { lo as i32 } else { hi as i32 };
        }
        if state & 1 != 0 {
            hi as i32
        } else {
            lo as i32
        }
    }

    fn handle(&mut self, b: &[u8; 32]) {
        let t = b[0] & 0x7f;
        if self.fence_on && t <= 1 && get16(&b[..], 2) == self.fence_seq {
            self.fence_on = false; // the fence's reply (or error)
            return;
        }
        if t == 0 {
            eprintln!("x11: error {} from request {}", b[1], b[10]);
        } else if t == 2 || t == 3 {
            let key = self.keysym(b[1] as u32, get16(&b[..], 28));
            let kind = if t == 2 { EV_KEY_DOWN } else { EV_KEY_UP };
            self.queue.push(Event { kind, key });
        } else if t == 12 {
            // Expose: show the back buffer again, in event(), between
            // frames, not now, perhaps halfway through one
            self.expose = true;
        } else if t == 22 {
            // ConfigureNotify
            let w = get16(&b[..], 20) as i32;
            let h = get16(&b[..], 22) as i32;
            if w != self.width || h != self.height {
                self.width = w;
                self.height = h;
                self.make_back();
                self.queue.push(Event { kind: EV_RESIZE, key: 0 });
            }
        } else if t == 33 {
            // ClientMessage: the close button
            if b[1] == 32 && get32(&b[..], 8) == self.wm_protocols && get32(&b[..], 12) == self.wm_delete {
                self.queue.push(Event { kind: EV_CLOSE, key: 0 });
            }
        }
    }

    /// Handle what has arrived, without waiting.
    fn drain(&mut self) {
        let mut b = [0u8; 32];
        let mut extra: Vec<u8> = Vec::new();
        while !self.dead {
            let mut p = os::Pollfd { fd: self.fd, events: os::POLLIN, revents: 0 };
            if unsafe { os::poll(&mut p, 1, 0) } <= 0 {
                break;
            }
            if self.message(&mut b, &mut extra) < 0 {
                break;
            }
            self.handle(&b);
        }
    }

    // ---- the API ----

    /// A pixel value for a colour, each part 0-255: on a static visual,
    /// the nearest of the palette's colours.
    pub fn rgb(&self, r: i32, g: i32, b: i32) -> u32 {
        if self.pal.len() != 0 {
            let mut best = 0u32;
            let mut best_d = u32::MAX;
            let mut i = 0;
            while i < self.pal.len() {
                let c = self.pal[i];
                let dr = (c >> 16) as i32 - r;
                let dg = (c >> 8 & 255) as i32 - g;
                let db = (c & 255) as i32 - b;
                // weighted as the eye sees the channels' differences
                let dist = (2 * dr * dr + 4 * dg * dg + 3 * db * db) as u32;
                if dist < best_d {
                    best_d = dist;
                    best = i as u32;
                }
                i += 1;
            }
            return best;
        }
        let c = [r as u32 & 255, g as u32 & 255, b as u32 & 255];
        let mut v = 0u32;
        let mut i = 0;
        while i < 3 {
            let mut mask = self.masks[i];
            let mut shift = 0;
            let mut bits = 0;
            while mask != 0 && mask & 1 == 0 {
                mask >>= 1;
                shift += 1;
            }
            while mask & 1 != 0 {
                mask >>= 1;
                bits += 1;
            }
            let part = if bits >= 8 { c[i] << (bits - 8) } else { c[i] >> (8 - bits) };
            v |= part << shift;
            i += 1;
        }
        v
    }

    /// What the window shows where nothing is drawn; before `window`.
    pub fn background(&mut self, pixel: u32) {
        self.bg = pixel;
    }

    /// Open the program's one window and show it.
    pub fn window(&mut self, title: &str, w: i32, h: i32) -> u32 {
        self.width = w;
        self.height = h;
        self.win = self.new_id();
        self.req(1, 0, 8 + 3); // CreateWindow, depth from the parent
        let (win, root, bg) = (self.win, self.root, self.bg);
        self.put32(win);
        self.put32(root);
        self.put16(0);
        self.put16(0);
        self.put16(w as u32);
        self.put16(h as u32);
        self.put16(0); // border
        self.put16(1); // InputOutput
        self.put32(0); // visual from the parent
        self.put32(0x2 | 0x10 | 0x800); // background-pixel, bit-gravity, event-mask
        self.put32(bg);
        self.put32(1); // NorthWest
        self.put32(0x1 | 0x2 | 0x8000 | 0x20000); // keys, exposure, structure

        let n = title.len() as u32;
        self.req(18, 0, 6 + (n + 3) / 4); // ChangeProperty WM_NAME
        self.put32(win);
        self.put32(39); // WM_NAME
        self.put32(31); // STRING
        self.put32(8); // format 8
        self.put32(n);
        for &c in title.as_bytes() {
            self.put8(c as u32);
        }
        let mut k = n;
        while k & 3 != 0 {
            self.put8(0);
            k += 1;
        }
        if self.wm_protocols != 0 && self.wm_delete != 0 {
            self.req(18, 0, 6 + 1); // WM_PROTOCOLS = WM_DELETE_WINDOW
            let (p, del) = (self.wm_protocols, self.wm_delete);
            self.put32(win);
            self.put32(p);
            self.put32(4); // ATOM
            self.put32(32);
            self.put32(1);
            self.put32(del);
        }
        self.gc = self.new_id();
        self.req(55, 0, 4 + 2); // CreateGC
        let gc = self.gc;
        self.put32(gc);
        self.put32(win);
        self.put32(0x4 | 0x10000); // foreground, graphics-exposures
        self.put32(0);
        self.put32(0);
        self.color = 0;
        self.make_back();
        self.req(8, 0, 2); // MapWindow
        self.put32(win);
        self.flush();
        win
    }

    /// A back buffer the window's size now; on a paletted screen none:
    /// the window itself (a back buffer would cost a copy a frame).
    fn make_back(&mut self) {
        if self.depth <= 8 {
            self.back = self.win;
            return;
        }
        if self.back != 0 {
            let old = self.back;
            self.req(54, 0, 2); // FreePixmap
            self.put32(old);
        }
        self.back = self.canvas(self.width, self.height);
    }

    /// What drawing goes to when no canvas is the target: the back
    /// buffer, or the window itself on a paletted screen.
    pub fn frame(&self) -> u32 {
        self.back
    }

    fn change_gc(&mut self, mask: u32, value: u32) {
        self.req(56, 0, 3 + 1); // ChangeGC
        let gc = self.gc;
        self.put32(gc);
        self.put32(mask);
        self.put32(value);
    }

    /// The colour for the drawing calls.
    pub fn color(&mut self, pixel: u32) {
        if pixel != self.color {
            self.change_gc(0x4, pixel);
            self.color = pixel;
        }
    }

    /// How drawing combines with what is there: GX_COPY, or GX_OR (black
    /// in what is drawn leaves what is under it).
    pub fn function(&mut self, f: u32) {
        self.change_gc(0x1, f);
    }

    fn dst(&self) -> u32 {
        if self.target != 0 {
            self.target
        } else {
            self.back
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.req(70, 0, 3 + 2); // PolyFillRectangle
        let (d, gc) = (self.dst(), self.gc);
        self.put32(d);
        self.put32(gc);
        self.put16(x as u32 & 0xffff);
        self.put16(y as u32 & 0xffff);
        self.put16(w as u32);
        self.put16(h as u32);
    }

    /// Line segments: x1, y1, x2, y2 each, as many requests as they need.
    pub fn segments(&mut self, s: &[i16]) {
        let most = (OUT_MAX - 12) / 8;
        let mut at = 0;
        let n = s.len() / 4;
        while at < n {
            let k = if n - at < most { n - at } else { most };
            self.req(66, 0, 3 + 2 * k as u32); // PolySegment
            let (d, gc) = (self.dst(), self.gc);
            self.put32(d);
            self.put32(gc);
            let mut i = at * 4;
            while i < (at + k) * 4 {
                self.put16(s[i] as u32 & 0xffff);
                i += 1;
            }
            at += k;
        }
    }

    /// An off-screen image w x h; its contents start undefined.
    pub fn canvas(&mut self, w: i32, h: i32) -> u32 {
        let c = self.new_id();
        self.req(53, self.depth, 4); // CreatePixmap
        let win = self.win;
        self.put32(c);
        self.put32(win);
        self.put16(if w > 0 { w as u32 } else { 1 });
        self.put16(if h > 0 { h as u32 } else { 1 });
        c
    }

    pub fn free_canvas(&mut self, c: u32) {
        if c == 0 {
            return;
        }
        if self.target == c {
            self.target = 0;
        }
        self.req(54, 0, 2); // FreePixmap
        self.put32(c);
    }

    /// Where the drawing calls go: a canvas, or 0 for the frame.
    pub fn target(&mut self, c: u32) {
        self.target = c;
    }

    /// Copy w x h from (sx, sy) of canvas c to (dx, dy) of the target.
    pub fn blit(&mut self, c: u32, sx: i32, sy: i32, w: i32, h: i32, dx: i32, dy: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.req(62, 0, 7); // CopyArea
        let (d, gc) = (self.dst(), self.gc);
        self.put32(c);
        self.put32(d);
        self.put32(gc);
        self.put16(sx as u32 & 0xffff);
        self.put16(sy as u32 & 0xffff);
        self.put16(dx as u32 & 0xffff);
        self.put16(dy as u32 & 0xffff);
        self.put16(w as u32);
        self.put16(h as u32);
    }

    fn copy_back(&mut self) {
        if self.back == self.win {
            return;
        }
        let (back, win, w, h) = (self.back, self.win, self.width, self.height);
        let t = self.target;
        self.target = win;
        self.blit(back, 0, 0, w, h, 0, 0);
        self.target = t;
    }

    /// Show what has been drawn since the last present.
    pub fn present(&mut self) {
        self.copy_back();
        self.flush();
    }

    /// Wait until the server has dealt with everything up to the last
    /// fence.
    pub fn fence_wait(&mut self) {
        self.flush();
        let mut b = [0u8; 32];
        let mut extra: Vec<u8> = Vec::new();
        while self.fence_on && !self.dead {
            if self.message(&mut b, &mut extra) < 0 {
                break;
            }
            self.handle(&b);
        }
        self.fence_on = false;
    }

    /// Mark the point reached; the next fence first waits for this one,
    /// so the program is never more than a frame ahead of the server.
    pub fn fence(&mut self) {
        self.fence_wait();
        self.req(43, 0, 1); // GetInputFocus: any request with a reply
        self.fence_seq = self.seq;
        self.fence_on = true;
        self.flush();
    }

    /// The next event, if there is one; never blocks.
    pub fn event(&mut self) -> Option<Event> {
        if self.queue.len() == 0 {
            self.drain();
        }
        if self.expose {
            self.expose = false;
            self.copy_back();
            self.flush();
        }
        if self.queue.len() == 0 {
            return None;
        }
        Some(self.queue.remove(0))
    }

    /// Send what is buffered, then sleep until an event arrives or ms
    /// pass. It returns at once if events are waiting.
    pub fn wait(&mut self, ms: i64) {
        self.flush();
        if self.queue.len() > 0 || self.expose || self.dead {
            return;
        }
        let mut p = os::Pollfd { fd: self.fd, events: os::POLLIN, revents: 0 };
        unsafe { os::poll(&mut p, 1, ms as i32) };
    }

    pub fn close(&mut self) {
        if self.fd >= 0 {
            self.flush();
            unsafe { os::close(self.fd) }; // the server removes the window
        }
        self.fd = -1;
        self.dead = true;
    }
}

// ---- integer trigonometry ----

/// sin(a) in 16.16 fixed point, a quarter wave in 256 steps
/// (tools/x11-tables.py)
const SIN_Q: [i32; 257] = [
    0, 402, 804, 1206, 1608, 2010, 2412, 2814, 3216, 3617, 4019, 4420, 4821, 5222, 5623, 6023, 6424, 6824, 7224,
    7623, 8022, 8421, 8820, 9218, 9616, 10014, 10411, 10808, 11204, 11600, 11996, 12391, 12785, 13180, 13573,
    13966, 14359, 14751, 15143, 15534, 15924, 16314, 16703, 17091, 17479, 17867, 18253, 18639, 19024, 19409,
    19792, 20175, 20557, 20939, 21320, 21699, 22078, 22457, 22834, 23210, 23586, 23961, 24335, 24708, 25080,
    25451, 25821, 26190, 26558, 26925, 27291, 27656, 28020, 28383, 28745, 29106, 29466, 29824, 30182, 30538,
    30893, 31248, 31600, 31952, 32303, 32652, 33000, 33347, 33692, 34037, 34380, 34721, 35062, 35401, 35738,
    36075, 36410, 36744, 37076, 37407, 37736, 38064, 38391, 38716, 39040, 39362, 39683, 40002, 40320, 40636,
    40951, 41264, 41576, 41886, 42194, 42501, 42806, 43110, 43412, 43713, 44011, 44308, 44604, 44898, 45190,
    45480, 45769, 46056, 46341, 46624, 46906, 47186, 47464, 47741, 48015, 48288, 48559, 48828, 49095, 49361,
    49624, 49886, 50146, 50404, 50660, 50914, 51166, 51417, 51665, 51911, 52156, 52398, 52639, 52878, 53114,
    53349, 53581, 53812, 54040, 54267, 54491, 54714, 54934, 55152, 55368, 55582, 55794, 56004, 56212, 56418,
    56621, 56823, 57022, 57219, 57414, 57607, 57798, 57986, 58172, 58356, 58538, 58718, 58896, 59071, 59244,
    59415, 59583, 59750, 59914, 60075, 60235, 60392, 60547, 60700, 60851, 60999, 61145, 61288, 61429, 61568,
    61705, 61839, 61971, 62101, 62228, 62353, 62476, 62596, 62714, 62830, 62943, 63054, 63162, 63268, 63372,
    63473, 63572, 63668, 63763, 63854, 63944, 64031, 64115, 64197, 64277, 64354, 64429, 64501, 64571, 64639,
    64704, 64766, 64827, 64884, 64940, 64993, 65043, 65091, 65137, 65180, 65220, 65259, 65294, 65328, 65358,
    65387, 65413, 65436, 65457, 65476, 65492, 65505, 65516, 65525, 65531, 65535, 65536,
];

/// sin of a, in 65536ths of a turn, 16.16
pub fn sin(a: i32) -> i32 {
    let u = (a as u32) & 0xffff;
    let mut r = u & 0x3fff;
    if u & 0x4000 != 0 {
        r = 0x4000 - r; // the second and fourth quarters run back
    }
    let i = (r >> 6) as usize;
    let s = if i >= 256 {
        SIN_Q[256]
    } else {
        SIN_Q[i] + (((SIN_Q[i + 1] - SIN_Q[i]) * (r & 63) as i32) >> 6)
    };
    if u & 0x8000 != 0 {
        -s
    } else {
        s
    }
}

pub fn cos(a: i32) -> i32 {
    sin(a + 0x4000)
}
