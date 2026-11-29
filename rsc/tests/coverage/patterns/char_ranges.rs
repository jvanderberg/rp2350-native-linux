//@ rank: 2
//@ item: 'a'..='z' patterns
//@ src: Book 18.3
fn kind(c: char) -> &'static str {
    match c {
        'a'..='z' => "lower",
        'A'..='Z' => "upper",
        '0'..='9' => "digit",
        ' ' | '\t' | '\n' => "space",
        _ => "other",
    }
}
fn main() {
    for c in "aZ5 !".chars() {
        print!("{} ", kind(c));
    }
    println!();
}
