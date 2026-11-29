//@ rank: 2
//@ item: &s[i..j] by byte offsets, is_char_boundary
//@ src: Book 8.2
fn main() {
    let s = "hello wörld";
    println!("{} {}", &s[0..5], &s[6..]);
    println!("{} {}", s.is_char_boundary(8), s.is_char_boundary(9));
    println!("{}", &s[7..9]);
    let idx = s.find(' ').unwrap();
    println!("[{}] [{}]", &s[..idx], &s[idx + 1..]);
}
