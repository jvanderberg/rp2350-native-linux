//@ rank: 1
//@ item: &s[0..5], &str params taking &String
//@ src: Book 4.3
fn first_word(s: &str) -> &str {
    let bytes = s.as_bytes();
    for (i, &item) in bytes.iter().enumerate() {
        if item == b' ' {
            return &s[0..i];
        }
    }
    &s[..]
}
fn main() {
    let s = String::from("hello world");
    println!("{} {}", &s[0..5], &s[6..]);
    println!("{}", first_word(&s));
    println!("{}", first_word("lit eral"));
}
