//@ milestone: M3
//@ expect: accept
// `if let` through a `&mut Option` parameter, then assigning it.
fn step(o: &mut Option<i32>) {
    if let Some(v) = o {
        *v -= 1;
        if *v == 0 {
            *o = None;
        }
    }
}

fn main() {
    let mut o = Some(2);
    step(&mut o);
    step(&mut o);
    step(&mut o);
    println!("{:?}", o);
}
