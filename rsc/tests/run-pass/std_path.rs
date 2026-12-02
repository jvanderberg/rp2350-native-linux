//@ milestone: M6
//@ std-lite: oracle-only
// G171: std::path's Path, PathBuf, Component and Components on unix, the
// coverage probe's calls and std's edge cases: repeated and trailing `/`,
// `.` and `..`, dot files, push of an absolute path, pop, set_extension,
// comparisons by components, Display and Debug, and fs taking a Path.
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};

fn show(s: &str) {
    let p = Path::new(s);
    println!(
        "{:?}: name {:?} stem {:?} ext {:?} parent {:?} abs {}",
        s,
        p.file_name(),
        p.file_stem(),
        p.extension(),
        p.parent(),
        p.is_absolute()
    );
}

fn main() {
    let p = Path::new("/tmp/dir/file.txt");
    println!("{:?} {:?} {:?}", p.file_name(), p.extension(), p.parent());
    let mut b = PathBuf::from("a");
    b.push("b.rs");
    println!("{} {:?}", b.display(), b.file_stem());
    let j = Path::new("x").join("y");
    println!("{} {}", j.display(), p.is_absolute());

    for s in ["", "/", "a", "a/", "a//b//", "./a", ".", "..", "a/..", "/a/./b/.", ".bashrc", "a.tar.gz", "a.", "../x.y/", "//x"] {
        show(s);
    }
    let comps: Vec<Component> = Path::new("/usr//./lib/../x/").components().collect();
    println!("{:?}", comps);
    let rev: Vec<&OsStr> = Path::new("./a/b").components().rev().map(|c| c.as_os_str()).collect();
    println!("{:?} {:?}", rev, Path::new("a/b/c").components());

    let mut q = PathBuf::from("/etc/");
    q.push("hosts");
    println!("{:?}", q);
    q.push("/abs");
    println!("{:?}", q);
    let (p1, p2) = (q.pop(), q.pop());
    println!("{} {}", p1, p2);
    println!("{:?}", q);
    let mut r = PathBuf::from("dir/name.tar.gz");
    println!("{} {:?}", r.set_extension("zip"), r);
    println!("{} {:?}", r.set_extension(""), r);
    r.set_file_name("other.txt");
    println!("{:?} {:?} {:?}", r, r.with_extension("md"), r.with_file_name("z"));
    let mut e = PathBuf::new();
    println!("{} {:?}", e.set_extension("x"), e.pop());

    println!("{} {}", Path::new("a//b/") == Path::new("a/b"), Path::new("a/b") == Path::new("a/c"));
    println!("{} {}", Path::new("/a/b/c").starts_with("/a/b"), Path::new("/a/bc").starts_with("/a/b"));
    println!("{} {}", Path::new("/a/b/c").ends_with("b/c"), Path::new("a/b").ends_with("/a/b"));
    let mut v = vec![PathBuf::from("b/a"), PathBuf::from("a/z"), PathBuf::from("a"), PathBuf::from("/x")];
    v.sort();
    println!("{:?}", v);
    let mut m: HashMap<PathBuf, u32> = HashMap::new();
    m.insert(PathBuf::from("a/b"), 1);
    println!("{:?} {:?}", m.get(Path::new("a//b/")), m.get(Path::new("a")));

    let built: PathBuf = ["usr", "local", "bin"].iter().collect();
    println!("[{:>16}] [{:<4}] {}", built.display(), Path::new("a").display(), built.to_str().unwrap());
    let os: OsString = built.clone().into_os_string();
    println!("{:?} {} {:?}", os, os.len(), os.to_str());
    let owned: PathBuf = Path::new("x/y").to_path_buf();
    let back: &Path = &owned;
    println!("{} {:?}", back == Path::new("x/y"), back.to_string_lossy());

    std::fs::create_dir("std_path.d").unwrap();
    let f = Path::new("std_path.d").join("f.txt");
    std::fs::write(&f, "hi").unwrap();
    println!("{:?}", std::fs::read_to_string(&f));
    for e in std::fs::read_dir(Path::new("std_path.d")).unwrap() {
        let e = e.unwrap();
        println!("{:?} {:?}", e.path(), e.path().extension());
    }
    std::fs::remove_file(f.as_path()).unwrap();
    std::fs::remove_dir(PathBuf::from("std_path.d")).unwrap();
}
