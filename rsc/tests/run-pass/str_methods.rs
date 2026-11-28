//@ milestone: M2
fn count_byte(s: &str, b: u8) -> usize {
    let bs = s.as_bytes();
    let mut n = 0;
    for i in 0..bs.len() {
        if bs[i] == b {
            n += 1;
        }
    }
    n
}

fn first_word(s: &str) -> &str {
    let bs = s.as_bytes();
    for i in 0..bs.len() {
        if bs[i] == b' ' {
            return &s[..i];
        }
    }
    s
}

fn main() {
    let s = "hello wide world";
    println!("{} {}", s.len(), s.is_empty());
    println!("{}", "".is_empty());
    println!("{}", count_byte(s, b'o'));
    println!("[{}]", first_word(s));
    println!("[{}]", first_word("single"));
    println!("[{}] [{}] [{}]", &s[6..10], &s[11..], &s[..5]);
    println!("{} {}", s == "hello wide world", first_word(s) != "hello");
    println!("{}", "é".len());
    let bytes = "AZ".as_bytes();
    println!("{} {}", bytes[0], bytes[1]);
    let t: &str = &s[0..0];
    println!("[{}] {}", t, t.len());
}
