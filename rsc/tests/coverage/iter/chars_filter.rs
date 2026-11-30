//@ rank: 1
//@ item: s.chars().filter(..).count()
//@ src: std
fn main() {
    let s = "Hello World 123";
    let vowels = s.chars().filter(|c| "aeiouAEIOU".contains(*c)).count();
    let digits = s.chars().filter(|c| c.is_ascii_digit()).count();
    let upper = s.chars().filter(char::is_ascii_uppercase).count();
    println!("{vowels} {digits} {upper}");
}
