//@ milestone: M6
//@ std-lite: oracle-only
// G92: OpenOptions, every combination of its six flags, on a file that
// is there and one that isn't: rustc's InvalidInput errors (with its
// messages), the other errors' kinds, and what the file holds after a
// write through what opened. Then the builder's forms: File::options,
// chained setters, a reused OpenOptions.
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};

fn show(p: &str) -> String {
    match fs::read_to_string(p) {
        Ok(s) => s.replace('\n', "/"),
        Err(e) => format!("<{:?}>", e.kind()),
    }
}

fn main() {
    for bits in 0..64u32 {
        let mut line = format!("{:2}", bits);
        for there in [true, false] {
            let p = "f.txt";
            let _ = fs::remove_file(p);
            if there {
                fs::write(p, "keep\n").unwrap();
            }
            let mut o = OpenOptions::new();
            o.read(bits & 1 != 0).write(bits & 2 != 0).append(bits & 4 != 0);
            o.truncate(bits & 8 != 0).create(bits & 16 != 0).create_new(bits & 32 != 0);
            match o.open(p) {
                Ok(mut f) => {
                    let mut s = String::new();
                    let r = if bits & 1 != 0 { f.read_to_string(&mut s).is_ok() } else { false };
                    let w = if bits & 6 != 0 { f.write_all(b"new\n").is_ok() } else { false };
                    drop(f);
                    line.push_str(&format!(" | ok read {} {:?} wrote {} now {}", r, s, w, show(p)));
                }
                Err(e) => {
                    if e.kind() == std::io::ErrorKind::InvalidInput {
                        line.push_str(&format!(" | {}", e));
                    } else {
                        line.push_str(&format!(" | {:?}, {}", e.kind(), show(p)));
                    }
                }
            }
        }
        println!("{}", line);
    }

    let mut f = File::options().append(true).create(true).open("log.txt").unwrap();
    f.write_all(b"one\n").unwrap();
    drop(f);
    let mut o = OpenOptions::new();
    o.append(true);
    for w in ["two\n", "three\n"] {
        o.open("log.txt").unwrap().write_all(w.as_bytes()).unwrap();
    }
    let o2 = o.clone();
    o2.open("log.txt").unwrap().write_all(b"four\n").unwrap();
    println!("{}", show("log.txt"));
    match OpenOptions::new().write(true).create_new(true).open("log.txt") {
        Ok(_) => println!("opened"),
        Err(e) => println!("{:?}", e.kind()),
    }
}
