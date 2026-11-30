//@ rank: 1
//@ item: for c in s.chars(), bytes()
//@ src: Book 8.2
fn main() {
    let s = "Зд a1";
    for c in s.chars() {
        print!("[{c}]");
    }
    println!();
    for b in "hi!".bytes() {
        print!("{b} ");
    }
    println!();
    let v: Vec<char> = "abc".chars().collect();
    println!("{:?} {:?}", v, "xyz".chars().nth(1));
}
