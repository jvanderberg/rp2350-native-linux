//@ milestone: M5
// std-lite's Clone impls: String, Vec<T: Clone>, Box<T: Clone>. Deep
// copies (changing a clone leaves the original), clones through derive
// (Option, a struct), `vec![x; n]` of a non-Copy x, and the order of
// clone calls and drops.

#[derive(Clone, Debug)]
struct Named {
    name: String,
    tags: Vec<String>,
}

// a Clone that says when it runs, and a Drop that says when it drops
struct C(u32);

impl Clone for C {
    fn clone(&self) -> C {
        println!("clone {}", self.0);
        C(self.0 + 10)
    }
}

impl Drop for C {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn strings() {
    let a = String::from("hello");
    let mut b = a.clone();
    b.push_str(", world");
    println!("{} | {} ({} {})", a, b, a.len(), b.len());
    let e = String::new().clone();
    println!("[{}] {}", e, e.is_empty());
    let v = vec![String::new(); 3];
    println!("{} {:?}", v.len(), v);
    let mut w = vec![String::from("ab"); 2];
    w[1].push('c');
    println!("{:?}", w);
}

fn vecs() {
    let mut m = vec![vec![0u8; 2]; 2];
    m[0][1] = 5;
    println!("{:?}", m);
    let names = vec![String::from("x"), String::from("yz")];
    let mut copy = names.clone();
    copy.push(String::from("new"));
    copy[0].push('!');
    println!("{:?} {:?}", names, copy);
    let empty: Vec<String> = Vec::new();
    let e2 = empty.clone();
    println!("{} {}", e2.len(), e2.is_empty());
    let nested = vec![vec![String::from("a")], vec![], vec![String::from("b"), String::from("c")]];
    let n2 = nested.clone();
    println!("{:?}", n2);
}

fn boxes() {
    let b = Box::new(vec![1, 2, 3]);
    let mut c = b.clone();
    c.push(4);
    println!("{:?} {:?}", b, c);
    let s = Box::new(String::from("boxed"));
    let t = s.clone();
    println!("{} {}", s, t);
    let vb = vec![Box::new(String::from("p")), Box::new(String::from("q"))];
    let vb2 = vb.clone();
    println!("{} {}", vb2[0], vb2[1]);
    let bb = Box::new(Box::new(7u32));
    let bb2 = bb.clone();
    println!("{}", bb2);
}

fn derives() {
    let o = Some(String::from("opt"));
    let p = o.clone();
    println!("{:?} {:?}", o, p);
    let r: Result<Vec<String>, String> = Ok(vec![String::from("r")]);
    println!("{:?}", r.clone());
    let n = Named { name: String::from("n"), tags: vec![String::from("t1"), String::from("t2")] };
    let mut m = n.clone();
    m.tags.push(String::from("t3"));
    println!("{:?}", n);
    println!("{:?}", m);
}

// `vec![x; n]` clones x n - 1 times and moves x in last; a clone of a
// Vec clones its elements in order
fn order() {
    let v = vec![C(1); 3];
    println!("made {}", v.len());
    let w = v.clone();
    println!("cloned {}", w.len());
    drop(v);
    println!("dropped v");
    let b = Box::new(C(2));
    let b2 = b.clone();
    println!("boxes {} {}", b.0, b2.0);
}

fn main() {
    strings();
    vecs();
    boxes();
    derives();
    order();
    println!("end");
}
