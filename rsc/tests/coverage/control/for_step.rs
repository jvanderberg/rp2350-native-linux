//@ rank: 2
//@ item: (0..n).step_by(k)
//@ src: std
fn main() {
    for i in (0..10).step_by(3) {
        print!("{i} ");
    }
    for i in (0..=20).rev().step_by(5) {
        print!("{i} ");
    }
    println!();
}
