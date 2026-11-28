//@ milestone: M3
//@ expect: accept
// Replacing an `Option` through `&mut`, without mem::take.
fn take(o: &mut Option<i32>) -> Option<i32> {
    let v = *o;
    *o = None;
    v
}

fn main() {
    let mut o = Some(4);
    let t = take(&mut o);
    println!("{:?} {:?}", t, o);
}
