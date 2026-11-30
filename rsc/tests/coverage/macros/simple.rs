//@ rank: 3
//@ item: a macro_rules! with one $x:expr arm
//@ src: Book 19.5
//@ by-design: macro_rules (out of scope; decided 2026-11-29)
macro_rules! square {
    ($x:expr) => {
        $x * $x
    };
}
fn main() {
    println!("{}", square!(7));
    println!("{}", square!(2 + 1));
}
