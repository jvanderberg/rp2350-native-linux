//@ rank: 3
//@ item: ? on Option in a fn returning Option
//@ src: Book 9.2
fn last_char_of_first_line(text: &str) -> Option<char> {
    text.lines().next()?.chars().last()
}
fn add_first_two(v: &[i32]) -> Option<i32> {
    let a = v.get(0)?;
    let b = v.get(1)?;
    Some(a + b)
}
fn main() {
    println!("{:?} {:?}", last_char_of_first_line("Hello, world\nHow are you"), last_char_of_first_line(""));
    println!("{:?} {:?}", add_first_two(&[1, 2, 3]), add_first_two(&[1]));
}
