//@ milestone: M6
// B-hunt (G204): a Box<Self> receiver after a borrow ends; &mut [u8; 4] from split_at_mut + try_into, written in place
// borrows through Box<Self> receivers and slice try_into
use std::convert::TryInto;
trait Node { fn take(self: Box<Self>) -> Vec<String>; fn peek(&self) -> &str; }
struct Leaf { items: Vec<String> }
impl Node for Leaf {
    fn take(self: Box<Self>) -> Vec<String> { self.items }
    fn peek(&self) -> &str { self.items.first().map(|s| s.as_str()).unwrap_or("") }
}
fn main() {
    let b: Box<dyn Node> = Box::new(Leaf { items: vec!["a".into(), "b".into()] });
    let p = b.peek().to_string();
    let all = b.take();
    println!("{} {:?}", p, all);
    let mut buf = [0u8; 8];
    buf[2] = 5;
    let (head, tail) = buf.split_at_mut(4);
    let h: &mut [u8; 4] = head.try_into().unwrap();
    h[0] = tail[0] + 1;
    let t: [u8; 4] = tail[..].try_into().unwrap();
    println!("{:?} {:?}", t, buf);
}
