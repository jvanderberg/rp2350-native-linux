//@ rank: 1
//@ item: ==, <, etc. on ints, floats, chars, bools, tuples
//@ src: Book 3.2
fn main() {
    println!("{} {} {}", 1 < 2, 2.5 >= 2.5, 'a' != 'b');
    println!("{} {}", true > false, (1, 2) < (1, 3));
    println!("{}", ("b", 1) > ("a", 9));
    println!("{}", 1.0 / 0.0 > f64::MAX);
}
