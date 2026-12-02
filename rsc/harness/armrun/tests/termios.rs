// armrun test (G259, run on a pty by onpty.py): tcgetattr/tcsetattr on a
// terminal, a non-terminal's ENOTTY, and an exit that leaves the terminal
// raw (armrun restores it: onpty.py's "after:" line)
#[repr(C)]
#[derive(Clone, Copy)]
struct Termios {
    iflag: u32, oflag: u32, cflag: u32, lflag: u32, line: u8, cc: [u8; 32], ispeed: u32, ospeed: u32,
}
extern "C" {
    fn tcgetattr(fd: i32, t: *mut Termios) -> i32;
    fn tcsetattr(fd: i32, how: i32, t: *const Termios) -> i32;
    fn cfmakeraw(t: *mut Termios);
    fn isatty(fd: i32) -> i32;
}
const ICANON: u32 = 2;
const ECHO: u32 = 8;
const ISIG: u32 = 1;
const ICRNL: u32 = 0o400;
const OPOST: u32 = 1;
const CS8: u32 = 0o60;
const VINTR: usize = 0;
const VEOF: usize = 4;
const VTIME: usize = 5;
const VMIN: usize = 6;
fn get(fd: i32) -> (i32, Termios) {
    let mut t = Termios { iflag: 0, oflag: 0, cflag: 0, lflag: 0, line: 0, cc: [0; 32], ispeed: 0, ospeed: 0 };
    let r = unsafe { tcgetattr(fd, &mut t) };
    (r, t)
}
fn show(what: &str, t: &Termios) {
    println!("{}: canonical {}, echo {}, isig {}, icrnl {}, opost {}, cs8 {}, VMIN {}, VTIME {}",
        what, t.lflag & ICANON != 0, t.lflag & ECHO != 0, t.lflag & ISIG != 0, t.iflag & ICRNL != 0,
        t.oflag & OPOST != 0, t.cflag & CS8 == CS8, t.cc[VMIN], t.cc[VTIME]);
}
fn main() {
    use std::os::unix::io::AsRawFd;
    println!("isatty: {}", unsafe { isatty(0) });
    let (r, orig) = get(0);
    println!("tcgetattr: {}", r);
    show("cooked", &orig);
    println!("VINTR {}, VEOF {}", orig.cc[VINTR], orig.cc[VEOF]);
    let mut raw = orig;
    unsafe { cfmakeraw(&mut raw) };
    raw.cc[VMIN] = 0;
    raw.cc[VTIME] = 5;
    println!("tcsetattr raw: {}", unsafe { tcsetattr(0, 0, &raw) });
    show("raw", &get(0).1);
    println!("tcsetattr restore: {}", unsafe { tcsetattr(0, 2, &orig) });
    show("restored", &get(0).1);
    let f = std::fs::File::open("/dev/null").unwrap();
    let (r, _) = get(f.as_raw_fd());
    println!("/dev/null: {} {:?}", r, std::io::Error::last_os_error().raw_os_error());
    println!("tcsetattr raw again: {}", unsafe { tcsetattr(0, 1, &raw) });
    std::process::exit(3); // armrun restores the terminal
}
