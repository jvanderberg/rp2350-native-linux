//@ milestone: M3
//@ expect: accept
// `if let Some(x) = &mut opt` and then using the option again.
fn main() {
    let mut o: Option<i32> = Some(3);
    if let Some(x) = &mut o {
        *x += 1;
    }
    match &mut o {
        Some(x) => *x *= 2,
        None => {}
    }
    println!("{:?}", o);
}
