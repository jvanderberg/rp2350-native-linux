//@ milestone: M3
//@ expect: E0510
// Borrowing the scrutinee mutably inside a match guard.
fn clear(o: &mut Option<i32>) -> bool {
    *o = None;
    false
}

fn main() {
    let mut y = Some(1);
    match y {
        Some(_) if clear(&mut y) => {}
        _ => {}
    }
    println!("{:?}", y);
}
