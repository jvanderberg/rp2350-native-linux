//@ milestone: M3
//@ expect: E0510
// Assigning the scrutinee inside a match guard.
fn main() {
    let mut x = Some(1);
    match x {
        Some(_) if {
            x = None;
            false
        } => {}
        _ => {}
    }
    println!("{:?}", x);
}
