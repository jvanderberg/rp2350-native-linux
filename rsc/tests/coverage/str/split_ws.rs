//@ rank: 1
//@ item: split_whitespace
//@ src: std
fn main() {
    let text = "  the quick\tbrown \n fox  ";
    let words: Vec<&str> = text.split_whitespace().collect();
    println!("{:?} {}", words, words.len());
    let mut total = 0;
    for w in "1 2   3".split_whitespace() {
        total += w.parse::<i32>().unwrap();
    }
    println!("{total}");
}
