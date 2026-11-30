//@ rank: 3
//@ item: Vec<Rc<RefCell<Node>>> adjacency
//@ src: std
use std::cell::RefCell;
use std::rc::Rc;
struct Node { id: u32, edges: Vec<Rc<RefCell<Node>>>, visited: bool }
fn main() {
    let nodes: Vec<Rc<RefCell<Node>>> = (0..4).map(|id| Rc::new(RefCell::new(Node { id, edges: vec![], visited: false }))).collect();
    nodes[0].borrow_mut().edges.push(nodes[1].clone());
    nodes[0].borrow_mut().edges.push(nodes[2].clone());
    nodes[2].borrow_mut().edges.push(nodes[3].clone());
    let mut stack = vec![nodes[0].clone()];
    while let Some(n) = stack.pop() {
        if n.borrow().visited { continue; }
        n.borrow_mut().visited = true;
        print!("{} ", n.borrow().id);
        for e in n.borrow().edges.iter().rev() { stack.push(e.clone()); }
    }
    println!();
}
