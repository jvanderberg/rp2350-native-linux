//@ rank: 1
//@ item: for over a..b, a..=b, (a..b).rev()
//@ src: Book 3.5
fn main() {
    for i in 0..3 {
        print!("{i} ");
    }
    for i in 1..=3 {
        print!("{i} ");
    }
    for i in (1..4).rev() {
        print!("{i} ");
    }
    let n = 5;
    for i in n - 2..n {
        print!("{i} ");
    }
    println!();
}
