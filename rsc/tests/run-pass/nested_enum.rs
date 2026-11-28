//@ milestone: M2
enum Leaf {
    Num(i64),
    Flag(bool),
    Pair(u8, u16),
    Nothing,
}

enum Node {
    One(Leaf),
    Two(Leaf, Leaf),
    Tagged { tag: u32, inner: Leaf },
    Empty,
}

enum Outer {
    A(Node),
    B(Option<Node>),
    C(Result<Node, i32>),
}

fn leaf(l: &Leaf) -> i64 {
    match l {
        Leaf::Num(n) => *n,
        Leaf::Flag(true) => 1,
        Leaf::Flag(false) => 0,
        Leaf::Pair(a, b) => *a as i64 * 1000 + *b as i64,
        Leaf::Nothing => -1,
    }
}

fn node(n: &Node) -> i64 {
    match n {
        Node::One(Leaf::Nothing) => -100,
        Node::One(l) => leaf(l),
        Node::Two(Leaf::Num(a), Leaf::Num(b)) => a * b,
        Node::Two(x, y) => leaf(x) + leaf(y),
        Node::Tagged { tag: 7, inner } => 7_000_000 + leaf(inner),
        Node::Tagged { tag, inner: Leaf::Pair(a, _) } => *tag as i64 + *a as i64,
        Node::Tagged { tag, .. } => -(*tag as i64),
        Node::Empty => 0,
    }
}

fn outer(o: Outer) -> i64 {
    match o {
        Outer::A(n) => node(&n),
        Outer::B(Some(n)) => 2 * node(&n),
        Outer::B(None) => -2,
        Outer::C(Ok(n)) => 3 * node(&n),
        Outer::C(Err(e)) => e as i64,
    }
}

fn build(i: i32) -> Outer {
    let l = match i % 4 {
        0 => Leaf::Num(i as i64 * 1_000_000_000_000),
        1 => Leaf::Flag(i % 3 == 0),
        2 => Leaf::Pair(i as u8, (i * 300) as u16),
        _ => Leaf::Nothing,
    };
    match i % 7 {
        0 => Outer::A(Node::One(l)),
        1 => Outer::A(Node::Two(l, Leaf::Num(i as i64))),
        2 => Outer::B(Some(Node::Tagged { tag: i as u32, inner: l })),
        3 => Outer::B(None),
        4 => Outer::C(Ok(Node::Tagged { tag: 7, inner: l })),
        5 => Outer::C(Err(-i)),
        _ => Outer::C(Ok(Node::Empty)),
    }
}

fn main() {
    let mut total: i64 = 0;
    for i in 0..40 {
        let v = outer(build(i));
        println!("{} {}", i, v);
        total += v;
    }
    println!("total {}", total);
}
