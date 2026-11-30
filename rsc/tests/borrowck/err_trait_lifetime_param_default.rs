//@ milestone: M6
//@ expect: reject
//@ known: borrowck: a default body's call on `Self` gets a fresh trait lifetime, not its own (G154)
// a default body: the trait's lifetime is a universal one
trait Get<'a> { fn get(&self) -> &'a str; fn st(&self) -> &'static str { self.get() } }
fn main() {}
