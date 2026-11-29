//@ rank: 3
//@ item: Path::new, PathBuf, join, extension, file_name
//@ src: std
use std::path::{Path, PathBuf};
fn main() {
    let p = Path::new("/tmp/dir/file.txt");
    println!("{:?} {:?} {:?}", p.file_name(), p.extension(), p.parent());
    let mut b = PathBuf::from("a");
    b.push("b.rs");
    println!("{} {:?}", b.display(), b.file_stem());
    let j = Path::new("x").join("y");
    println!("{} {}", j.display(), p.is_absolute());
}
