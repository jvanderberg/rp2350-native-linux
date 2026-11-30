//@ rank: 1
//@ item: print!, eprintln!, eprint!
//@ src: Book 12.6
fn main() {
    print!("a");
    print!("b\n");
    eprintln!("to stderr");
    eprint!("also stderr\n");
    println!("c");
    println!();
    print!("{}-{}", 1, 2);
    println!();
}
