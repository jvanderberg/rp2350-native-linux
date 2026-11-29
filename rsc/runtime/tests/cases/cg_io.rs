// The runtime's I/O (contract 3.5.1): stdin through fill_buf and consume
// (lines across buffer refills, a last line without a newline), files
// (create, append, truncate, a path over 256 bytes, unlink, errors), a
// bad fd, io::Stdout's writes in order with print! and stderr, errno text.
use std::io::{BufRead, Read, Write};
use std::os::unix::io::FromRawFd;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "lines" => {
            let stdin = std::io::stdin();
            let mut lock = stdin.lock();
            let mut line = String::new();
            let mut n = 0;
            loop {
                line.clear();
                let k = lock.read_line(&mut line).unwrap();
                if k == 0 {
                    break;
                }
                n += 1;
                if k > 40 {
                    println!("{} {}: {}...", n, k, &line[..10]);
                } else {
                    print!("{} {}: {}", n, k, line);
                }
            }
            println!("lines: {}", n);
        }
        "bytes" => {
            let stdin = std::io::stdin();
            let mut lock = stdin.lock();
            let (mut total, mut sum) = (0usize, 0u32);
            loop {
                let b = lock.fill_buf().unwrap();
                if b.is_empty() {
                    break;
                }
                let k = b.len().min(100);
                for &x in &b[..k] {
                    sum = sum.wrapping_add(x as u32);
                }
                total += k;
                lock.consume(k);
            }
            println!("bytes: {} sum: {}", total, sum);
        }
        "files" => {
            let mut f = std::fs::File::create("t.txt").unwrap();
            f.write_all(b"one\n").unwrap();
            drop(f);
            let mut f = std::fs::OpenOptions::new().append(true).create(true).open("t.txt").unwrap();
            f.write_all(b"two\n").unwrap();
            drop(f);
            let mut s = String::new();
            std::fs::File::open("t.txt").unwrap().read_to_string(&mut s).unwrap();
            print!("{}", s);
            let mut f = std::fs::File::create("t.txt").unwrap();
            f.write_all(b"three\n").unwrap();
            drop(f);
            println!("{:?}", std::fs::read_to_string("t.txt").unwrap());
            let long = format!("{}t.txt", "./".repeat(300));
            println!("long: {:?}", std::fs::read_to_string(&long).unwrap());
            std::fs::remove_file("t.txt").unwrap();
            match std::fs::File::open("t.txt") {
                Err(e) => println!("open: {}", e),
                Ok(_) => println!("open: ok"),
            }
            match std::fs::remove_file("t.txt") {
                Err(e) => println!("unlink: {}", e),
                Ok(_) => println!("unlink: ok"),
            }
            let mut bad = unsafe { std::fs::File::from_raw_fd(99) };
            let mut b = [0u8; 4];
            match bad.read(&mut b) {
                Err(e) => println!("read: {}", e),
                Ok(n) => println!("read: {}", n),
            }
            match bad.write(b"x") {
                Err(e) => println!("write: {}", e),
                Ok(n) => println!("write: {}", n),
            }
            std::mem::forget(bad);
        }
        "order" => {
            print!("a");
            std::io::stdout().write_all(b"b\nc").unwrap();
            eprint!("E1 ");
            std::io::stderr().write_all(b"E2 ").unwrap();
            println!("d");
            std::io::stdout().write_all(b"e").unwrap();
            std::io::stdout().flush().unwrap();
            eprintln!("E3");
            std::io::stdout().write_all(b"f\n").unwrap();
            print!("g");
        }
        "errors" => {
            for c in [1, 2, 9, 13, 17, 21, 22] {
                println!("{}", std::io::Error::from_raw_os_error(c));
            }
        }
        _ => {}
    }
}
