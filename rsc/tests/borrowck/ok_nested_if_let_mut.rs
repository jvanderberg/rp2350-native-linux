//@ milestone: M3
//@ expect: accept
// Nested `if let` on `&mut` options.
struct Node {
    val: i32,
    next: Option<i32>,
}

fn bump(n: &mut Option<Node>) {
    if let Some(node) = n {
        node.val += 1;
        if let Some(x) = &mut node.next {
            *x += node.val;
        }
    }
}

fn main() {
    let mut n = Some(Node { val: 1, next: Some(10) });
    bump(&mut n);
    bump(&mut n);
    if let Some(node) = &n {
        println!("{} {:?}", node.val, node.next);
    }
}
