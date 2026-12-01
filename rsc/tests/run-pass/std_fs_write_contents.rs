//@ milestone: M6
//@ std-lite: oracle-only
// G250: fs::write takes std's `C: AsRef<[u8]>`: a byte array, a b".."
// literal (`&[u8; N]`), &str, String, &String, a slice, Vec<u8>, &Vec<u8>.
use std::fs;

fn main() {
    let p = "std_fs_write_contents.tmp";
    let s = String::from("string");
    let v = vec![1u8, 2, 3];
    fs::write(p, [7u8; 4]).unwrap();
    println!("{:?}", fs::read(p).unwrap());
    fs::write(p, b"abc").unwrap();
    println!("{:?}", fs::read(p).unwrap());
    fs::write(p, "str").unwrap();
    println!("{:?}", fs::read_to_string(p));
    fs::write(p, &s).unwrap();
    println!("{:?}", fs::read_to_string(p));
    fs::write(p, s).unwrap();
    fs::write(p, &v[1..]).unwrap();
    println!("{:?}", fs::read(p).unwrap());
    fs::write(p, &v).unwrap();
    fs::write(p, v).unwrap();
    println!("{}", fs::read(p).unwrap().len());
    fs::remove_file(p).unwrap();
}
