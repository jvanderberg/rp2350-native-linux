//@ milestone: M6
//@ std-lite: oracle-only
// G186: Debug for File as rustc's (`File { fd, path, read, write }`), for
// files opened read-only, write-only, read-write and append; the path is
// absolute (the test's directory), so only its end is printed.
use std::fs::{self, File, OpenOptions};

fn show(what: &str, f: &File) {
    let d = format!("{:?}", f);
    let i = d.find("path: \"").unwrap() + 7;
    let p = &d[i..];
    let end = p.find('"').unwrap();
    let name = &p[..end];
    println!("{}: {} | {} | {}", what, &d[..d.find(", path").unwrap()], name.rsplit('/').next().unwrap(), &p[end + 1..]);
    let alt = format!("{:#?}", f);
    println!("{} lines, abs {}", alt.lines().count(), name.starts_with('/'));
}

fn main() {
    let w = File::create("std_file_debug.txt").unwrap();
    show("create", &w);
    let r = File::open("std_file_debug.txt").unwrap();
    show("open", &r);
    let rw = OpenOptions::new().read(true).write(true).open("std_file_debug.txt").unwrap();
    show("read+write", &rw);
    let a = OpenOptions::new().append(true).open("std_file_debug.txt").unwrap();
    show("append", &a);
    drop((w, r, rw, a));
    fs::remove_file("std_file_debug.txt").unwrap();
}
