//@ milestone: M5
//@ expect: E0382
// From rustc's tests/ui/borrowck/borrowck-issue-48962.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Node {
    elem: i32,
    next: Option<Box<Node>>,
}

fn a() {
    let mut node = Node {
        elem: 5,
        next: None,
    };

    let mut src = &mut node;
    {src};
    src.next = None;
}

fn b() {
    let mut src = &mut (22, 44);
    {src};
    src.0 = 66;
}

fn main() {
    a();
    b();
}
