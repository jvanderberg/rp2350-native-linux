//@ rank: 2
//@ item: write!/writeln! into a String (fmt::Write)
//@ src: std
use std::fmt::Write;
fn main() {
    let mut s = String::new();
    write!(s, "{}-{}", 1, 2).unwrap();
    writeln!(s, " end").unwrap();
    write!(&mut s, "{:?}", vec![1]).unwrap();
    for i in 0..3 {
        let _ = write!(s, " {i}");
    }
    print!("{s}\n");
}
