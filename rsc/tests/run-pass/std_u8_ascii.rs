//@ milestone: M6
//@ std-lite: oracle-only
// G37: u8's ASCII methods, as a word counter's tokenizer uses them.
fn main() {
    let text = b"Hello, World! 42 apples\tand 7 Pears.";
    let mut words = Vec::new();
    let mut cur = Vec::new();
    let mut digits = 0;
    for b in text.iter() {
        if b.is_ascii_alphabetic() {
            cur.push(b.to_ascii_lowercase());
        } else {
            if !cur.is_empty() {
                words.push(String::from_utf8(cur.clone()).unwrap());
                cur.clear();
            }
            if b.is_ascii_digit() {
                digits += 1;
            }
        }
    }
    println!("{:?} {}", words, digits);
    let flags: Vec<bool> = [b'a', b'Z', b'5', b' ', b'!', b'\n', 0xe9u8, b'f']
        .iter()
        .map(|b| b.is_ascii_alphanumeric() || b.is_ascii_punctuation() || b.is_ascii_whitespace())
        .collect();
    println!("{:?}", flags);
    println!("{} {} {} {}", b'q'.to_ascii_uppercase() as char, b'Q'.eq_ignore_ascii_case(&b'q'), b'F'.is_ascii_hexdigit(), 0x80u8.is_ascii());
    println!("{} {}", b'a'.is_ascii_uppercase(), b'a'.is_ascii_lowercase());
}
