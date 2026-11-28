//@ milestone: M2
fn neg(a: i64) -> i64 {
    -a
}

fn main() {
    println!("{}", neg(5));
    println!("{}", neg(i64::MIN));
}
