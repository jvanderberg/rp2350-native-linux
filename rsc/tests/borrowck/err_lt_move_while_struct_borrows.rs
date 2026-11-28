//@ milestone: M3
//@ expect: E0505
// Moving a value while a struct still borrows it.
struct Name {
    len: usize,
}

struct View<'a> {
    n: &'a Name,
}

fn sink(_n: Name) {}

fn main() {
    let name = Name { len: 3 };
    let view = View { n: &name };
    sink(name);
    println!("{}", view.n.len);
}
