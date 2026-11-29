//@ rank: 1
//@ item: tuple construct, .0 index, destructure, unit ()
//@ src: Book 3.2
fn main() {
    let tup: (i32, f64, u8) = (500, 6.4, 1);
    let (x, y, z) = tup;
    println!("{x} {y} {z}");
    println!("{} {} {}", tup.0, tup.1, tup.2);
    let mut p = (1, "a");
    p.0 += 10;
    println!("{:?}", p);
    let unit = ();
    println!("{:?}", unit);
    let nested = ((1, 2), (3, 4));
    println!("{}", (nested.1).0);
}
