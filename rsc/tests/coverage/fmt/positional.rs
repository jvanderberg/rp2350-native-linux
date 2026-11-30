//@ rank: 3
//@ item: {0} {1} {0}
//@ src: RBE 1.2
fn main() {
    println!("{0}, this is {1}. {1}, this is {0}", "Alice", "Bob");
    println!("{1} {} {0} {}", "a", "b");
    println!("{0:?} {0}", "q");
}
