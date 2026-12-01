//@ milestone: M6
//@ std-lite: oracle-only
// G170: fs::create_dir, read_dir (DirEntry's file_name and Debug; `.`
// and `..` skipped), remove_dir and their errors, and OpenOptions'
// append with writeln! (the coverage probe's).
use std::fs::{self, OpenOptions};
use std::io::Write;

fn code<T>(r: std::io::Result<T>) -> String {
    match r {
        Ok(_) => String::from("ok"),
        Err(e) => match e.raw_os_error() {
            Some(n @ (2 | 17 | 20)) => format!("err {} {:?}", n, e.kind()),
            _ => format!("err {:?}", e.kind()),
        },
    }
}

fn main() {
    fs::write("std_fs_dir.log", "one\n").unwrap();
    let mut f = OpenOptions::new().append(true).open("std_fs_dir.log").unwrap();
    writeln!(f, "two").unwrap();
    drop(f);
    print!("{}", fs::read_to_string("std_fs_dir.log").unwrap());
    fs::remove_file("std_fs_dir.log").unwrap();
    let _ = fs::remove_dir("std_fs_dir.d/sub");
    let _ = fs::remove_file("std_fs_dir.d/a");
    let _ = fs::remove_file("std_fs_dir.d/b");
    let _ = fs::remove_dir("std_fs_dir.d");
    println!("{}", code(fs::create_dir("std_fs_dir.d")));
    println!("{}", code(fs::create_dir("std_fs_dir.d")));
    println!("{}", code(fs::create_dir("std_fs_dir.none/x")));
    println!("{}", fs::read_dir("std_fs_dir.d").unwrap().count());
    fs::write("std_fs_dir.d/b", "x").unwrap();
    fs::write("std_fs_dir.d/a", "yy").unwrap();
    fs::create_dir("std_fs_dir.d/sub").unwrap();
    let mut names: Vec<String> = fs::read_dir("std_fs_dir.d")
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    println!("{:?}", names);
    let mut dbg: Vec<String> = fs::read_dir("std_fs_dir.d/").unwrap().map(|e| format!("{:?}", e.unwrap())).collect();
    dbg.sort();
    println!("{:?}", dbg);
    for e in fs::read_dir("std_fs_dir.d").unwrap() {
        let e = e.unwrap();
        if e.file_name().into_string().unwrap() == "a" {
            println!("{:#?}", e);
        }
    }
    println!("{}", code(fs::read_dir("std_fs_dir.none")));
    println!("{}", code(fs::read_dir("std_fs_dir.d/a")));
    println!("{}", code(fs::read_dir("bad\0path")));
    println!("{}", code(fs::remove_dir("std_fs_dir.d")));
    fs::remove_file("std_fs_dir.d/a").unwrap();
    fs::remove_file("std_fs_dir.d/b").unwrap();
    println!("{}", code(fs::remove_dir("std_fs_dir.d/sub")));
    println!("{}", code(fs::remove_dir("std_fs_dir.d")));
    println!("{}", code(fs::remove_dir("std_fs_dir.d")));
}
