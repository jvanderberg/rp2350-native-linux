//@ rank: 2
//@ item: fn longest<'a>(x: &'a str, y: &'a str) -> &'a str
//@ src: Book 10.3
fn longest<'a>(x: &'a str, y: &'a str) -> &'a str {
    if x.len() > y.len() { x } else { y }
}
fn first<'a, 'b>(x: &'a str, _y: &'b str) -> &'a str {
    x
}
fn main() {
    let s1 = String::from("long string is long");
    let result;
    {
        let s2 = String::from("xyz");
        result = longest(s1.as_str(), s2.as_str()).to_string();
    }
    println!("{result} {}", first("a", "b"));
}
