//@ milestone: M1
fn main() {
    let a = 3;
    let b = 7;
    println!("{} {} {} {} {} {}", a < b, a <= b, a > b, a >= b, a == b, a != b);
    println!("{}", a < b && b < 10);
    println!("{}", a > b || b == 7);
    println!("{}", !(a == 3));
    let t = true;
    let f = false;
    println!("{:?} {:?} {} {}", t, f, t && f, t || f);
    println!("{}", t == f);
    println!("{}", -1 < 0);
}
