//@ rank: 1
//@ item: io::stdin().read_line(&mut s)
//@ src: Book 2
use std::io;
fn main() {
    let mut guess = String::new();
    io::stdin().read_line(&mut guess).expect("Failed to read line");
    let guess: u32 = guess.trim().parse().expect("Please type a number!");
    println!("You guessed: {guess}");
    let mut rest = String::new();
    let n = io::stdin().read_line(&mut rest).unwrap();
    println!("{n} {:?}", rest);
}
