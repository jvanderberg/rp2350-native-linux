// armrun test (G259, run on a pty by onpty.py, which sends armrun SIGTERM
// after the first line): the terminal is raw when armrun dies, and is
// restored anyway (onpty.py's "after:" line); status 143
#[repr(C)]
struct Termios {
    iflag: u32, oflag: u32, cflag: u32, lflag: u32, line: u8, cc: [u8; 32], ispeed: u32, ospeed: u32,
}
extern "C" {
    fn tcgetattr(fd: i32, t: *mut Termios) -> i32;
    fn tcsetattr(fd: i32, how: i32, t: *const Termios) -> i32;
    fn cfmakeraw(t: *mut Termios);
}
fn main() {
    let mut t = Termios { iflag: 0, oflag: 0, cflag: 0, lflag: 0, line: 0, cc: [0; 32], ispeed: 0, ospeed: 0 };
    unsafe {
        tcgetattr(0, &mut t);
        cfmakeraw(&mut t);
        tcsetattr(0, 0, &t);
    }
    println!("raw");
    std::thread::sleep(std::time::Duration::from_secs(50));
    println!("not killed");
}
