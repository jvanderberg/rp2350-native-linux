//@ rank: 2
//@ item: match (a, b) on a tuple of values or enums
//@ src: RBE 8.5
#[derive(Clone, Copy)]
enum Hand { Rock, Paper, Scissors }
fn winner(a: Hand, b: Hand) -> &'static str {
    match (a, b) {
        (Hand::Rock, Hand::Scissors) | (Hand::Paper, Hand::Rock) | (Hand::Scissors, Hand::Paper) => "a",
        (Hand::Rock, Hand::Rock) | (Hand::Paper, Hand::Paper) | (Hand::Scissors, Hand::Scissors) => "draw",
        _ => "b",
    }
}
fn main() {
    println!("{} {} {}", winner(Hand::Rock, Hand::Scissors), winner(Hand::Paper, Hand::Paper), winner(Hand::Rock, Hand::Paper));
    for n in 1..=15 {
        let s = match (n % 3, n % 5) { (0, 0) => "FizzBuzz".to_string(), (0, _) => "Fizz".to_string(), (_, 0) => "Buzz".to_string(), _ => n.to_string() };
        print!("{s} ");
    }
    println!();
}
