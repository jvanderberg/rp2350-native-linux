//@ rank: 1
//@ item: if/else if/else
//@ src: Book 3.5
fn main() {
    for n in [3, 6, 15, 7] {
        if n % 15 == 0 {
            println!("fizzbuzz");
        } else if n % 3 == 0 {
            println!("fizz");
        } else if n % 5 == 0 {
            println!("buzz");
        } else {
            println!("{n}");
        }
    }
}
