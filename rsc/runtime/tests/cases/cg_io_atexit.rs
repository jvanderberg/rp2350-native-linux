// atexit handlers (a C helper's terminal restore, say) run when the program
// ends: on process::exit, on main's return, and after a panic in main
// (panic=unwind returns 101 through libc's exit). stdout is flushed first.
extern "C" {
    fn atexit(f: extern "C" fn()) -> i32;
    fn write(fd: i32, p: *const u8, n: usize) -> isize;
}

extern "C" fn bye() {
    unsafe {
        write(1, b"[atexit ran]\n".as_ptr(), 13);
    }
}

fn main() {
    unsafe {
        atexit(bye);
    }
    let a: Vec<String> = std::env::args().collect();
    match a[1].as_str() {
        "exit" => {
            print!("partial ");
            std::process::exit(4);
        }
        "panic" => {
            println!("before");
            print!("buffered ");
            panic!("boom");
        }
        _ => print!("returned "),
    }
}
