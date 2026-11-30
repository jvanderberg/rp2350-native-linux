//@ rank: 2
//@ item: a struct holding &'a str, with an impl
//@ src: Book 10.3
struct ImportantExcerpt<'a> {
    part: &'a str,
}
impl<'a> ImportantExcerpt<'a> {
    fn level(&self) -> i32 {
        3
    }
    fn announce(&self, a: &str) -> &str {
        println!("Attention please: {a}");
        self.part
    }
}
fn main() {
    let novel = String::from("Call me Ishmael. Some years ago...");
    let first_sentence = novel.split('.').next().unwrap();
    let i = ImportantExcerpt { part: first_sentence };
    println!("{} {}", i.level(), i.announce("x"));
}
