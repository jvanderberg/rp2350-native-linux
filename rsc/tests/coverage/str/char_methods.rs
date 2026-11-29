//@ rank: 2
//@ item: is_alphabetic, is_numeric, is_alphanumeric, is_whitespace, to_digit, is_ascii_digit
//@ src: std
fn main() {
    for c in ['a', 'Z', '7', ' ', '!', 'é', '٣'] {
        println!("{:?} {} {} {} {} {:?} {}", c, c.is_alphabetic(), c.is_numeric(), c.is_alphanumeric(), c.is_whitespace(), c.to_digit(10), c.is_ascii_digit());
    }
    println!("{:?} {:?}", 'f'.to_digit(16), 'z'.to_digit(36));
    println!("{} {}", 'q'.is_ascii_lowercase(), ','.is_ascii_punctuation());
}
