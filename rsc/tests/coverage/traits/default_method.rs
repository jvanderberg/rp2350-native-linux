//@ rank: 1
//@ item: trait default methods
//@ src: Book 10.2
trait Summary {
    fn author(&self) -> String;
    fn summarize(&self) -> String {
        format!("(Read more from {}...)", self.author())
    }
    fn shout(&self) -> String { self.summarize().to_uppercase() }
}
struct Tweet { user: String }
struct Post;
impl Summary for Tweet {
    fn author(&self) -> String { format!("@{}", self.user) }
}
impl Summary for Post {
    fn author(&self) -> String { "anon".into() }
    fn summarize(&self) -> String { "post".into() }
}
fn main() {
    let t = Tweet { user: "x".into() };
    println!("{} {} {} {}", t.summarize(), t.shout(), Post.summarize(), Post.shout());
}
