//@ rank: 1
//@ item: define a trait, implement it for a struct
//@ src: Book 10.2
trait Summary {
    fn summarize(&self) -> String;
}
struct Tweet { username: String, content: String }
struct Article { title: String }
impl Summary for Tweet {
    fn summarize(&self) -> String { format!("{}: {}", self.username, self.content) }
}
impl Summary for Article {
    fn summarize(&self) -> String { format!("[{}]", self.title) }
}
fn main() {
    let t = Tweet { username: "horse".into(), content: "neigh".into() };
    let a = Article { title: "News".into() };
    println!("{} {}", t.summarize(), a.summarize());
}
