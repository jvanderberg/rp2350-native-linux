//@ milestone: M5
//@ expect: reject
// From rustc's tests/ui/lifetimes/issue-103582-hint-for-missing-lifetime-bound-on-trait-object-using-type-alias.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
trait Greeter0 {
    fn greet(&self);
}

trait Greeter1 {
    fn greet(&self);
}

type BoxedGreeter = (Box<dyn Greeter0>, Box<dyn Greeter1>);

struct FixedGreeter<'a>(pub &'a str);

impl Greeter0 for FixedGreeter<'_> {
    fn greet(&self) {
        println!("0 {}", self.0)
    }
}

impl Greeter1 for FixedGreeter<'_> {
    fn greet(&self) {
        println!("1 {}", self.0)
    }
}

struct Greetings(pub Vec<String>);

impl Greetings {
    #[expect(mismatched_lifetime_syntaxes)]
    pub fn get(&self, i: usize) -> BoxedGreeter {
        (Box::new(FixedGreeter(&self.0[i])), Box::new(FixedGreeter(&self.0[i])))
    }
}

fn main() {
    let mut g = Greetings {0 : vec!()};
    g.0.push("a".to_string());
    g.0.push("b".to_string());
    g.get(0).0.greet();
    g.get(0).1.greet();
    g.get(1).0.greet();
    g.get(1).1.greet();
}
