//@ milestone: M5
// Vec::resize (clones, then the value itself; or a truncate, the value
// dropped last), Vec::dedup (each element == the last kept, a repeat
// dropped at once) and Vec::append (moves, the other left empty), traced
// by an element that prints its clones, comparisons and drops.
#[derive(Debug)]
struct D(i32);
impl Clone for D {
    fn clone(&self) -> D {
        println!("clone {}", self.0);
        D(self.0 + 10)
    }
}
impl PartialEq for D {
    fn eq(&self, o: &D) -> bool {
        println!("eq {} {}", self.0, o.0);
        self.0 % 10 == o.0 % 10
    }
}
impl Drop for D {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn main() {
    let mut v = vec![1, 2];
    v.resize(5, 7);
    println!("{:?}", v);
    v.resize(1, 0);
    println!("{:?}", v);
    v.resize(1, 3);
    println!("{:?} {}", v, v.capacity() >= 5);

    let mut d = vec![D(1)];
    d.resize(3, D(2));
    println!("{:?}", d);
    d.resize(1, D(3));
    println!("{:?}", d);
    d.resize(1, D(4));
    println!("-- dedup");

    let mut n = vec![1, 1, 2, 3, 3, 3, 1, 4, 4];
    n.dedup();
    println!("{:?}", n);
    let mut e: Vec<i32> = Vec::new();
    e.dedup();
    let mut one = vec![5];
    one.dedup();
    println!("{:?} {:?}", e, one);
    let mut s = vec![String::from("a"), String::from("a"), String::from("b")];
    s.dedup();
    println!("{:?}", s);
    let mut ds = vec![D(1), D(11), D(2), D(12), D(22), D(3)];
    ds.dedup();
    println!("{:?}", ds);
    println!("-- append");

    let mut a = vec![1, 2];
    let mut b = vec![3, 4, 5];
    a.append(&mut b);
    println!("{:?} {:?} {}", a, b, b.is_empty());
    b.push(6);
    a.append(&mut b);
    let mut c: Vec<i32> = Vec::new();
    a.append(&mut c);
    println!("{:?} {:?}", a, b);
    let mut x = vec![D(1)];
    let mut y = vec![D(2), D(3)];
    x.append(&mut y);
    println!("{:?} {}", x, y.len());
    drop(y);
    println!("-- end");
}
