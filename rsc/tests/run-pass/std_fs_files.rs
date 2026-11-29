//@ milestone: M6
//@ std-lite: oracle-only
// std-lite's fs: write, read_to_string, read, File::create/open with
// Read and Write, BufReader lines, remove_file, and the errors (missing
// file, a NUL in the name) as rustc shows them.
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};

fn show<T: std::fmt::Debug>(r: io::Result<T>) {
    match r {
        Ok(v) => println!("ok {:?}", v),
        Err(e) => println!("err {:?} / {} / {:?} / {:?}", e.kind(), e, e.raw_os_error(), e),
    }
}

fn main() -> io::Result<()> {
    fs::write("a.txt", "hello\nworld\n")?;
    println!("{:?}", fs::read_to_string("a.txt")?);
    let name = String::from("b.bin");
    fs::write(&name, &[0u8, 1, 255][..])?;
    println!("{:?}", fs::read(&name)?);
    {
        let mut f = File::create("c.txt")?;
        f.write_all(format!("line {}\n", 1).as_bytes())?;
        f.write_all(b"line 2\r\nline 3")?;
    }
    let f = File::open("c.txt")?;
    for line in BufReader::new(f).lines() {
        println!("{:?}", line?);
    }
    let mut f = File::open("c.txt")?;
    let mut buf = [0u8; 5];
    let n = f.read(&mut buf)?;
    println!("{} {:?}", n, &buf[..n]);
    let mut s = String::new();
    f.read_to_string(&mut s)?;
    println!("{:?}", s);
    File::create("c.txt")?;
    println!("truncated {:?}", fs::read_to_string("c.txt")?);
    fs::remove_file("a.txt")?;
    show(fs::read_to_string("a.txt"));
    show(fs::remove_file("a.txt"));
    show(File::open("no/such/dir.txt").map(|_| ()));
    show(fs::write("bad\0name", "x"));
    fs::write("bad.txt", vec![0xffu8, b'a'])?;
    show(fs::read_to_string("bad.txt"));
    show(fs::read("bad.txt"));
    let e = fs::read("a.txt").unwrap_err();
    println!("{}", e.kind() == ErrorKind::NotFound);
    Ok(())
}
