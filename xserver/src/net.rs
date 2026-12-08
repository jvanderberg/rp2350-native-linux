// SPDX-License-Identifier: MIT
//! Listening sockets and client threads. Each client has a thread that
//! reads and one that writes; everything they get goes to the server's one
//! thread as a Msg, so the server never blocks on a socket.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};

pub enum Stream {
    Tcp(TcpStream),
    #[cfg(unix)]
    Unix(UnixStream),
}

impl Stream {
    /// Its file descriptor (-1 where there are none).
    fn fd(&self) -> i32 {
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            match self {
                Stream::Tcp(s) => s.as_raw_fd(),
                Stream::Unix(s) => s.as_raw_fd(),
            }
        }
        #[cfg(not(unix))]
        -1
    }

    fn try_clone(&self) -> io::Result<Stream> {
        Ok(match self {
            Stream::Tcp(s) => Stream::Tcp(s.try_clone()?),
            #[cfg(unix)]
            Stream::Unix(s) => Stream::Unix(s.try_clone()?),
        })
    }
    /// Stop reading: the reader thread sees the end and says so.
    pub fn shutdown(&self) {
        let _ = match self {
            Stream::Tcp(s) => s.shutdown(Shutdown::Read),
            #[cfg(unix)]
            Stream::Unix(s) => s.shutdown(Shutdown::Read),
        };
    }
    fn close(&self) {
        let _ = match self {
            Stream::Tcp(s) => s.shutdown(Shutdown::Both),
            #[cfg(unix)]
            Stream::Unix(s) => s.shutdown(Shutdown::Both),
        };
    }
}

impl Read for Stream {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        match self {
            Stream::Tcp(s) => s.read(b),
            #[cfg(unix)]
            Stream::Unix(s) => s.read(b),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        match self {
            Stream::Tcp(s) => s.write(b),
            #[cfg(unix)]
            Stream::Unix(s) => s.write(b),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub enum Msg {
    /// a new connection, with its serial number
    Accept(u64, Stream),
    Data(u64, Vec<u8>),
    Closed(u64),
    /// a line of the control language (stdin)
    Cmd(String),
    /// a signal (`glass::signals`)
    #[cfg(target_os = "linux")]
    Signal(i32),
    /// an input device's event: type, code, value (`input`)
    #[cfg(target_os = "linux")]
    Input(u16, u16, i32),
}

pub type Notify = Arc<dyn Fn(Msg) + Send + Sync>;

// a connection's serial number (no 64-bit atomics on the board)
static SERIAL: AtomicUsize = AtomicUsize::new(1);

/// A thread with a small stack: std's default is 2 MiB, and on the board
/// each stack is part of the process's one block, which must fit in the
/// pool whole (to start, grow or come back from swap). These threads only
/// read and pass messages on.
pub fn spawn<F: FnOnce() + Send + 'static>(f: F) {
    thread::Builder::new()
        .stack_size(16 * 1024)
        .spawn(f)
        .expect("can't start a thread");
}

fn accepted(s: Stream, notify: &Notify) {
    notify(Msg::Accept(
        SERIAL.fetch_add(1, Ordering::Relaxed) as u64,
        s,
    ));
}

/// The local socket of display n.
#[cfg(unix)]
pub fn socket_path(n: u32) -> String {
    format!("/tmp/.X11-unix/X{n}")
}

/// Display n's socket and a first client on it, handed over by the
/// process that listened (glassterm: the console's display, which starts
/// its server when a client connects).
#[derive(Default, Clone, Copy)]
pub struct Inherited {
    /// a listening Unix socket, for display n's
    pub listener: Option<i32>,
    /// a connection accepted on it
    pub conn: Option<i32>,
}

/// Held while an inherited socket's accept thread takes a connection and
/// passes it on; true once the server is ending, so it takes no more. What
/// is still queued then stays on the socket for glassterm, which listens
/// again when this process has ended.
static ACCEPT_GATE: Mutex<bool> = Mutex::new(false);

/// The gate (`ACCEPT_GATE`): with it held, no connection is being taken
/// that hasn't been sent on as a Msg::Accept.
pub fn accept_gate() -> MutexGuard<'static, bool> {
    ACCEPT_GATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Take connections on an inherited listener, through the gate.
#[cfg(target_os = "linux")]
fn accept_inherited(l: UnixListener, nt: Notify) {
    use std::os::fd::AsRawFd;
    if l.set_nonblocking(true).is_err() {
        // without it an accept could block holding the gate: no gate
        spawn(move || {
            for s in l.incoming().flatten() {
                accepted(Stream::Unix(s), &nt);
            }
        });
        return;
    }
    spawn(move || loop {
        let mut p = libc::pollfd {
            fd: l.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one pollfd, alive for the call.
        if unsafe { libc::poll(&mut p, 1, -1) } < 0 {
            if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return;
        }
        let g = accept_gate();
        if *g {
            // ending: leave it for glassterm
            drop(g);
            thread::sleep(std::time::Duration::from_millis(50));
            continue;
        }
        if let Ok((s, _)) = l.accept() {
            let _ = s.set_nonblocking(false);
            accepted(Stream::Unix(s), &nt);
        }
    });
}

#[cfg(all(unix, not(target_os = "linux")))]
fn accept_inherited(l: UnixListener, nt: Notify) {
    spawn(move || {
        for s in l.incoming().flatten() {
            accepted(Stream::Unix(s), &nt);
        }
    });
}

/// Listen on display n's local socket (on Windows, TCP on 127.0.0.1).
fn listen_local(n: u32, inherited: Inherited, notify: &Notify) -> io::Result<String> {
    #[cfg(unix)]
    {
        use std::os::fd::FromRawFd;
        if let Some(fd) = inherited.conn {
            // SAFETY: the parent gave this process the descriptor, a
            // connected Unix socket, and nothing else here owns it.
            let s = unsafe { UnixStream::from_raw_fd(fd) };
            accepted(Stream::Unix(s), notify);
        }
        if let Some(fd) = inherited.listener {
            // SAFETY: as above, a listening Unix socket.
            let l = unsafe { UnixListener::from_raw_fd(fd) };
            accept_inherited(l, notify.clone());
            return Ok(socket_path(n));
        }
        let dir = "/tmp/.X11-unix";
        if std::fs::metadata(dir).is_err() {
            std::fs::create_dir_all(dir)?;
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o1777));
        }
        let path = socket_path(n);
        if UnixStream::connect(&path).is_ok() {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                format!("display :{n} is in use ({path})"),
            ));
        }
        let _ = std::fs::remove_file(&path);
        let l = UnixListener::bind(&path)?;
        let nt = notify.clone();
        spawn(move || {
            for s in l.incoming().flatten() {
                accepted(Stream::Unix(s), &nt);
            }
        });
        Ok(path)
    }
    #[cfg(not(unix))]
    {
        let _ = inherited;
        listen_tcp(n, "127.0.0.1", notify)
    }
}

fn listen_tcp(n: u32, addr: &str, notify: &Notify) -> io::Result<String> {
    let l = TcpListener::bind((addr, 6000 + n as u16))?;
    let nt = notify.clone();
    spawn(move || {
        for s in l.incoming().flatten() {
            let _ = s.set_nodelay(true);
            accepted(Stream::Tcp(s), &nt);
        }
    });
    Ok(format!("{}:{}", addr, 6000 + n))
}

/// Listen for display n: the local socket, and TCP if addr is given.
pub fn listen(
    n: u32,
    tcp: Option<String>,
    inherited: Inherited,
    notify: Notify,
) -> io::Result<Vec<String>> {
    let mut said = vec![listen_local(n, inherited, &notify)?];
    if let Some(addr) = tcp {
        #[cfg(unix)]
        said.push(listen_tcp(n, &addr, &notify)?);
        #[cfg(not(unix))]
        if addr != "127.0.0.1" {
            said.push(listen_tcp(n, &addr, &notify)?);
        }
    }
    Ok(said)
}

/// Whether the clients are held: their requests aren't passed on (the
/// server's console isn't on view, `glass`), so they and the server sleep
/// and the kernel can swap them out. A held reader waits in poll() for its
/// client to hang up or for the hold to end (a byte in `WAKE`, left there
/// while not held), never waking on its own.
static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_os = "linux")]
static WAKE: std::sync::OnceLock<[libc::c_int; 2]> = std::sync::OnceLock::new();

#[cfg(target_os = "linux")]
fn wake() -> [libc::c_int; 2] {
    *WAKE.get_or_init(|| {
        let mut p = [-1; 2];
        // SAFETY: two ints for pipe2.
        unsafe { libc::pipe2(p.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) };
        p
    })
}

/// Hold the clients' requests, or let them go on.
#[cfg(target_os = "linux")]
pub fn hold(on: bool) {
    HELD.store(on, std::sync::atomic::Ordering::SeqCst);
    let [r, w] = wake();
    let mut b = [0u8; 16];
    // SAFETY: reads into and writes from local bytes, on our pipe.
    unsafe {
        if on {
            while libc::read(r, b.as_mut_ptr() as *mut libc::c_void, b.len()) > 0 {}
        } else {
            libc::write(w, b.as_ptr() as *const libc::c_void, 1);
        }
    }
}

/// Until the clients aren't held; false if the client on `fd` hung up
/// meanwhile.
fn unheld(_fd: i32) -> bool {
    while HELD.load(std::sync::atomic::Ordering::SeqCst) {
        #[cfg(target_os = "linux")]
        {
            let mut p = [
                libc::pollfd {
                    fd: _fd,
                    events: libc::POLLRDHUP,
                    revents: 0,
                },
                libc::pollfd {
                    fd: wake()[0],
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            // SAFETY: two pollfds.
            unsafe { libc::poll(p.as_mut_ptr(), 2, -1) };
            if p[0].revents & (libc::POLLRDHUP | libc::POLLHUP | libc::POLLERR) != 0 {
                return false;
            }
        }
        #[cfg(not(target_os = "linux"))]
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    true
}

/// Start a client's reader and writer; returns where to send its bytes and
/// a handle to shut it down with.
pub fn start(serial: u64, s: Stream, notify: Notify) -> io::Result<(Sender<Vec<u8>>, Stream)> {
    let mut rd = s.try_clone()?;
    let mut wr = s.try_clone()?;
    let (tx, rx) = channel::<Vec<u8>>();
    spawn(move || {
        let mut buf = vec![0u8; 16 * 1024];
        let fd = rd.fd();
        loop {
            match rd.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    // held: these bytes wait, and the client once its
                    // socket is full; a client that hangs up is seen
                    if !unheld(fd) {
                        break;
                    }
                    notify(Msg::Data(serial, buf[..n].to_vec()))
                }
            }
        }
        notify(Msg::Closed(serial));
    });
    spawn(move || {
        for b in rx {
            if wr.write_all(&b).is_err() {
                break;
            }
        }
        wr.close();
    });
    Ok((tx, s))
}
