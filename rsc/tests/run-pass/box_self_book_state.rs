//@ milestone: M6
// G139: `self: Box<Self>` receivers (A's a03_book_state)
//@ rank: 2
//@ item: the Book's 17.3 state pattern: `self: Box<Self>` -> Box<dyn State>, through Box<dyn State>
trait State {
    fn request_review(self: Box<Self>) -> Box<dyn State>;
    fn approve(self: Box<Self>) -> Box<dyn State>;
    fn content<'a>(&self, _post: &'a Post) -> &'a str { "" }
}
struct Draft;
struct Pending;
struct Published;
impl State for Draft {
    fn request_review(self: Box<Self>) -> Box<dyn State> { Box::new(Pending) }
    fn approve(self: Box<Self>) -> Box<dyn State> { self }
}
impl State for Pending {
    fn request_review(self: Box<Self>) -> Box<dyn State> { self }
    fn approve(self: Box<Self>) -> Box<dyn State> { Box::new(Published) }
}
impl State for Published {
    fn request_review(self: Box<Self>) -> Box<dyn State> { self }
    fn approve(self: Box<Self>) -> Box<dyn State> { self }
    fn content<'a>(&self, post: &'a Post) -> &'a str { &post.content }
}
pub struct Post { state: Option<Box<dyn State>>, content: String }
impl Post {
    fn new() -> Post { Post { state: Some(Box::new(Draft)), content: String::new() } }
    fn add_text(&mut self, t: &str) { self.content.push_str(t); }
    fn content(&self) -> &str { self.state.as_ref().unwrap().content(self) }
    fn request_review(&mut self) { if let Some(s) = self.state.take() { self.state = Some(s.request_review()) } }
    fn approve(&mut self) { if let Some(s) = self.state.take() { self.state = Some(s.approve()) } }
}
fn main() {
    let mut post = Post::new();
    post.add_text("I ate a salad for lunch today");
    println!("[{}]", post.content());
    post.request_review();
    println!("[{}]", post.content());
    post.approve();
    println!("[{}]", post.content());
}
