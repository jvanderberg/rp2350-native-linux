//@ milestone: M6
//@ expect: accept
// The borrow-heavy core of P's rc_graph port (rsc6/ports
// tests/ports/rc_graph.rs): Rc<RefCell<Node>> with Weak back edges,
// RefCell guards as statement temporaries, a RefMut live across
// `continue`, `cur = p.parent.borrow().upgrade()` with `p` bound from
// `cur`, and the Rust book's Weak-parent tree. (The text parser is
// replaced by direct edge calls.)

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    None,
    Visiting,
    Done,
}

struct Node {
    name: String,
    deps: Vec<Rc<RefCell<Node>>>,
    users: Vec<Weak<RefCell<Node>>>,
    mark: Mark,
    cost: u32,
}

type NodeRef = Rc<RefCell<Node>>;

#[derive(Default)]
struct Graph {
    nodes: Vec<NodeRef>,
    by_name: HashMap<String, NodeRef>,
}

impl Graph {
    fn node(&mut self, name: &str) -> NodeRef {
        if let Some(n) = self.by_name.get(name) {
            return Rc::clone(n);
        }
        let n = Rc::new(RefCell::new(Node {
            name: name.to_string(),
            deps: Vec::new(),
            users: Vec::new(),
            mark: Mark::None,
            cost: name.len() as u32,
        }));
        self.nodes.push(n.clone());
        self.by_name.insert(name.to_string(), n.clone());
        n
    }

    fn edge(&mut self, from: &str, to: &str) {
        let a = self.node(from);
        let b = self.node(to);
        a.borrow_mut().deps.push(Rc::clone(&b));
        b.borrow_mut().users.push(Rc::downgrade(&a));
    }

    fn reset(&self) {
        for n in &self.nodes {
            n.borrow_mut().mark = Mark::None;
        }
    }

    fn visit(n: &NodeRef, order: &mut Vec<String>, path: &mut Vec<String>) -> Result<(), Vec<String>> {
        let mark = n.borrow().mark;
        match mark {
            Mark::Done => return Ok(()),
            Mark::Visiting => {
                let name = n.borrow().name.clone();
                let start = path.iter().position(|p| *p == name).unwrap();
                let mut cycle: Vec<String> = path[start..].iter().cloned().collect();
                cycle.push(name);
                return Err(cycle);
            }
            Mark::None => {}
        }
        n.borrow_mut().mark = Mark::Visiting;
        path.push(n.borrow().name.clone());
        let deps: Vec<NodeRef> = n.borrow().deps.iter().cloned().collect();
        for d in &deps {
            Self::visit(d, order, path)?;
        }
        path.pop();
        let mut node = n.borrow_mut();
        node.mark = Mark::Done;
        order.push(node.name.clone());
        Ok(())
    }

    fn build_order(&self) -> Result<Vec<String>, Vec<String>> {
        self.reset();
        let mut order = Vec::new();
        for n in &self.nodes {
            Self::visit(n, &mut order, &mut Vec::new())?;
        }
        Ok(order)
    }

    /// Total cost of building `name` and everything it depends on, each once.
    fn closure_cost(&self, name: &str) -> u32 {
        self.reset();
        let mut total = 0;
        let mut stack = vec![self.by_name[name].clone()];
        while let Some(n) = stack.pop() {
            let mut node = n.borrow_mut();
            if node.mark == Mark::Done {
                continue;
            }
            node.mark = Mark::Done;
            total += node.cost;
            stack.extend(node.deps.iter().cloned());
        }
        total
    }

    fn users_of(&self, name: &str) -> Vec<String> {
        let n = self.by_name[name].borrow();
        let mut v: Vec<String> = n
            .users
            .iter()
            .filter_map(|w| w.upgrade())
            .map(|u| u.borrow().name.clone())
            .collect();
        v.sort();
        v
    }
}

// The book's tree: children own their nodes, parents are Weak.
#[derive(Debug)]
struct TreeNode {
    value: i32,
    parent: RefCell<Weak<TreeNode>>,
    children: RefCell<Vec<Rc<TreeNode>>>,
    visits: Cell<u32>,
}

impl TreeNode {
    fn new(value: i32) -> Rc<TreeNode> {
        Rc::new(TreeNode {
            value,
            parent: RefCell::new(Weak::new()),
            children: RefCell::new(vec![]),
            visits: Cell::new(0),
        })
    }

    fn adopt(parent: &Rc<TreeNode>, child: Rc<TreeNode>) {
        *child.parent.borrow_mut() = Rc::downgrade(parent);
        parent.children.borrow_mut().push(child);
    }

    fn path_to_root(node: &Rc<TreeNode>) -> Vec<i32> {
        let mut out = vec![node.value];
        let mut cur = node.parent.borrow().upgrade();
        while let Some(p) = cur {
            p.visits.set(p.visits.get() + 1);
            out.push(p.value);
            cur = p.parent.borrow().upgrade();
        }
        out
    }

    fn sum(node: &Rc<TreeNode>) -> i32 {
        node.value + node.children.borrow().iter().map(TreeNode::sum).sum::<i32>()
    }
}

fn main() {
    let mut g = Graph::default();
    for (a, b) in [("app", "ui"), ("app", "net"), ("ui", "log"), ("net", "log"), ("log", "fmt")] {
        g.edge(a, b);
    }
    println!("{} nodes", g.nodes.len());
    match g.build_order() {
        Ok(order) => println!("build order: {:?}", order),
        Err(cycle) => println!("cycle: {:?}", cycle),
    }
    for name in ["app", "net", "fmt"] {
        println!("cost({}) = {}", name, g.closure_cost(name));
    }
    println!("{:?}", g.users_of("log"));
    g.edge("fmt", "app");
    println!("{}", g.build_order().is_err());
    let root = TreeNode::new(1);
    let mid = TreeNode::new(2);
    let leaf = TreeNode::new(3);
    TreeNode::adopt(&mid, leaf.clone());
    TreeNode::adopt(&root, mid.clone());
    println!("{:?} {} {}", TreeNode::path_to_root(&leaf), TreeNode::sum(&root), Rc::strong_count(&mid));
}
