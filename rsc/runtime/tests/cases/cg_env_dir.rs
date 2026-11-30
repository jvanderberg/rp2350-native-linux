// The runtime's rs_setenv/rs_unsetenv, rs_mkdir/rs_rmdir,
// rs_opendir/rs_getdents, rs_readlink and rs_fcntl (contract 3.5.1, G195),
// as std's env::set_var/remove_var, fs::create_dir/remove_dir, read_dir
// and Debug for File use them. Errors print as raw os errors where macOS
// and Linux share the number (2, 17, 20), else only that one happened
// (a directory not empty: 39 on Linux, 66 on macOS).
use std::fs;
fn main() {
    let show = |k: &str| match std::env::var(k) {
        Ok(v) => println!("env {}: {:?}", k, v),
        Err(_) => println!("env {}: unset", k),
    };
    std::env::set_var("RS_SET", "one");
    show("RS_SET");
    std::env::set_var("RS_SET", "two");
    show("RS_SET");
    std::env::set_var("RS_EMPTY", "");
    show("RS_EMPTY");
    std::env::remove_var("RS_SET");
    show("RS_SET");
    std::env::remove_var("RS_NEVER");
    show("RS_NEVER");
    let code = |r: std::io::Result<()>| match r {
        Ok(()) => String::from("ok"),
        Err(e) => match e.raw_os_error() {
            Some(n @ (2 | 17 | 20)) => format!("err {}", n),
            _ => String::from("err"),
        },
    };
    println!("mkdir d: {}", code(fs::create_dir("d")));
    println!("mkdir d again: {}", code(fs::create_dir("d")));
    println!("mkdir x/y: {}", code(fs::create_dir("x/y")));
    fs::write("d/b.txt", "b").unwrap();
    fs::write("d/a.txt", "a").unwrap();
    println!("mkdir d/sub: {}", code(fs::create_dir("d/sub")));
    let mut names: Vec<String> = fs::read_dir("d").unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    println!("read_dir d: {:?}", names);
    println!("read_dir nope: {}", code(fs::read_dir("nope").map(|_| ())));
    println!("read_dir d/a.txt: {}", code(fs::read_dir("d/a.txt").map(|_| ())));
    println!("rmdir d (full): {}", code(fs::remove_dir("d")));
    fs::remove_file("d/a.txt").unwrap();
    fs::remove_file("d/b.txt").unwrap();
    println!("rmdir d/sub: {}", code(fs::remove_dir("d/sub")));
    println!("rmdir d: {}", code(fs::remove_dir("d")));
    println!("rmdir d again: {}", code(fs::remove_dir("d")));
    let f = fs::File::create("t.txt").unwrap();
    let d = format!("{:?}", f);
    println!("file: path t.txt {}, read: {}, write: {}", d.contains("/t.txt\""), d.contains("read: true"), d.contains("write: true"));
    let f = fs::File::open("t.txt").unwrap();
    let d = format!("{:?}", f);
    println!("file: path t.txt {}, read: {}, write: {}", d.contains("/t.txt\""), d.contains("read: true"), d.contains("write: true"));
}
