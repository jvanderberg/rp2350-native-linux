// The runtime's rs_getenv and rs_open's OpenOptions modes (contract 3.5.1):
// env::var_os of names set, set empty, unset, empty, holding '=' or a NUL,
// and over 256 bytes; then every OpenOptions combination (read, write,
// append, truncate, create, create_new) on a file that exists and one
// that doesn't: the error (raw os error; std's own InvalidInput is 22,
// rs_open's EINVAL for the same combinations), or what a read and a write
// through it do and what the file holds after.
use std::fs::OpenOptions;
use std::io::{Read, Write};
fn main() {
    let long = "L".repeat(300);
    std::env::set_var("RS_A", "alpha");
    std::env::set_var("RS_EMPTY", "");
    std::env::set_var(&long, "long");
    for k in ["RS_A", "RS_EMPTY", "RS_UNSET", "RS_A=", "", "RS_\0A", long.as_str()] {
        match std::env::var_os(k) {
            Some(v) => println!("env {}: {:?}", k.len(), v),
            None => println!("env {}: unset", k.len()),
        }
    }
    // std's own InvalidInput for a combination it rejects (std raises it
    // before calling the runtime): rs_open's EINVAL
    let code = |e: std::io::Error| e.raw_os_error().unwrap_or(if e.kind() == std::io::ErrorKind::InvalidInput { 22 } else { -1 });
    for exists in [false, true] {
        for b in 0..64u32 {
            if exists {
                std::fs::write("t.txt", "old").unwrap();
            } else {
                let _ = std::fs::remove_file("t.txt");
            }
            let o = OpenOptions::new().read(b & 1 != 0).write(b & 2 != 0).append(b & 4 != 0).truncate(b & 8 != 0).create(b & 16 != 0).create_new(b & 32 != 0).open("t.txt");
            print!("{} {}: ", exists as u8, b);
            match o {
                Err(e) => println!("err {}", code(e)),
                Ok(mut f) => {
                    let mut buf = [0u8; 64];
                    match f.read(&mut buf) {
                        Ok(n) => print!("read {} ", n),
                        Err(e) => print!("read err {} ", code(e)),
                    }
                    match f.write(b"new") {
                        Ok(n) => print!("write {} ", n),
                        Err(e) => print!("write err {} ", code(e)),
                    }
                    drop(f);
                    match std::fs::read("t.txt") {
                        Ok(v) => println!("file {}", String::from_utf8(v).unwrap()),
                        Err(e) => println!("file err {}", code(e)),
                    }
                }
            }
        }
    }
}
