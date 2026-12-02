//@ milestone: M2
fn is_vowel(c: char) -> bool {
    match c {
        'a' | 'e' | 'i' | 'o' | 'u' => true,
        _ => false,
    }
}

fn main() {
    let c = 'z';
    let d = '\u{3bb}';
    println!("{} {} {:?} {:?}", c, d, c, d);
    println!("{} {}", 'a' < 'b', 'Z' < 'a');
    println!("{}", (b'a' + 2) as char);
    let word = "education";
    let b = word.as_bytes();
    let mut vowels = 0;
    for i in 0..b.len() {
        if is_vowel(b[i] as char) {
            vowels += 1;
        }
    }
    println!("{} vowels", vowels);
    println!("{} {}", '9' as u32 - '0' as u32, '\n' as u8);
    let tab = '\t';
    println!("[{}] {:?}", tab, tab);
    println!("{}", 'A' as u8 + 25);
}
