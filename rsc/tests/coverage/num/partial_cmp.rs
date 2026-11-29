//@ rank: 2
//@ item: partial_cmp, total_cmp on floats
//@ src: std
use std::cmp::Ordering;
fn main() {
    println!("{:?} {:?}", 1.0f64.partial_cmp(&2.0), f64::NAN.partial_cmp(&1.0));
    println!("{:?} {:?}", 2.0f64.total_cmp(&-1.0), (-0.0f64).total_cmp(&0.0));
    let mut v = [2.0, f64::NAN, -1.0];
    v.sort_by(|a, b| a.total_cmp(b));
    println!("{:?}", v);
    println!("{}", 3.partial_cmp(&3) == Some(Ordering::Equal));
}
