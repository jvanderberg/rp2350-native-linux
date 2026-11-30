//@ rank: 3
//@ item: several arms, ident, ty, tt designators
//@ src: RBE 17.1
//@ by-design: macro_rules (out of scope; decided 2026-11-29)
macro_rules! make_struct {
    ($name:ident { $($field:ident : $ty:ty),* }) => {
        #[derive(Debug)]
        struct $name { $($field: $ty),* }
    };
}
macro_rules! op {
    (add $a:expr, $b:expr) => { $a + $b };
    (mul $a:expr, $b:expr) => { $a * $b };
    ($other:tt) => { stringify!($other) };
}
make_struct!(Point { x: i32, y: i32 });
fn main() {
    let p = Point { x: 1, y: 2 };
    println!("{:?} {} {} {}", p, op!(add 2, 3), op!(mul 2, 3), op!(neg));
}
