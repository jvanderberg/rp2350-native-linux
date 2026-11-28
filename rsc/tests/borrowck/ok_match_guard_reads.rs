//@ milestone: M3
//@ expect: accept
// In a guard the scrutinee may be read, and parts of it the match didn't
// test may be written; in the arm it may be assigned.
fn main() {
    let mut p = (1, 2);
    match p {
        (1, _) if {
            p.1 = 3;
            p.0 == 1
        } => {}
        _ => {}
    }
    let mut z = Some(1);
    match z {
        Some(n) if {
            let _copy = z;
            n > 0
        } => {
            z = None;
        }
        _ => {}
    }
    println!("{} {} {:?}", p.0, p.1, z);
}
