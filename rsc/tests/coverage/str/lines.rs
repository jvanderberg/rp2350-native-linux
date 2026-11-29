//@ rank: 1
//@ item: lines()
//@ src: Book 12.3
fn main() {
    let text = "first line\nsecond line\r\n\nfourth";
    for (i, line) in text.lines().enumerate() {
        println!("{i}: [{line}]");
    }
    println!("{}", text.lines().count());
}
