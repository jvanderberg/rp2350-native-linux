//@ milestone: M6
//@ expect: E0502
// A borrow kept by `break` out of the loop, then the Vec mutated while it is live.

fn main() {
    let mut v = vec![1, 2, 3];
    let mut hit = None;
    for x in v.iter() {
        if *x > 1 {
            hit = Some(x);
            break;
        }
    }
    v.push(9);
    println!("{:?}", hit);
}
