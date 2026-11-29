//@ rank: 1
//@ item: while
//@ src: Book 3.5
fn main() {
    let mut number = 3;
    while number != 0 {
        println!("{number}!");
        number -= 1;
    }
    let a = [10, 20, 30];
    let mut i = 0;
    while i < a.len() {
        println!("{}", a[i]);
        i += 1;
    }
}
