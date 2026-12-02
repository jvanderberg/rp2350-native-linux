//@ milestone: M2
struct Node {
    value: i32,
    next: Option<usize>,
}

fn get(nodes: &[Node], i: Option<usize>) -> Option<&Node> {
    let i = i?;
    if i < nodes.len() { Some(&nodes[i]) } else { None }
}

fn third_value(nodes: &[Node], start: usize) -> Option<i32> {
    let a = get(nodes, Some(start))?;
    let b = get(nodes, a.next)?;
    let c = get(nodes, b.next)?;
    Some(c.value)
}

fn main() {
    let nodes = [
        Node { value: 10, next: Some(2) },
        Node { value: 20, next: None },
        Node { value: 30, next: Some(1) },
        Node { value: 40, next: Some(9) },
    ];
    for s in 0..5 {
        match third_value(&nodes, s) {
            Some(v) => println!("from {}: {}", s, v),
            None => println!("from {}: none", s),
        }
    }
}
