//@ milestone: M6
// std fns that take a closure (instantiated from std's .rmeta), given
// closures that capture a Box: by move (the closure owns and drops it)
// and by reference; the box's drop glue and the closure's are the user
// crate's, the generic bodies std's (G23).
use std::collections::HashMap;

struct Loud(i32);

impl Drop for Loud {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn main() {
    let b = Box::new(10);
    let r = Some(5).map(move |x| x + *b);
    println!("{:?}", r);

    let s = Box::new(String::from("seven"));
    let n = None.unwrap_or_else(|| s.len());
    println!("{} {}", n, s);

    let mut m: HashMap<i32, i32> = HashMap::new();
    let k = Box::new(Loud(3));
    let v = m.entry(1).or_insert_with(move || k.0 * 100);
    *v += 1;
    let k2 = Box::new(Loud(4));
    let w = m.entry(1).or_insert_with(move || k2.0 * 100);
    println!("{}", w);

    let add = Box::new(Loud(1));
    let total: i32 = [1, 2, 3].iter().map(|x| x + add.0).sum();
    println!("{}", total);

    let big = Box::new(Loud(2));
    let picked: Vec<i32> = (0..6).filter(move |x| x % big.0 == 0).collect();
    println!("{:?}", picked);

    let e: Result<i32, String> = Ok(2);
    let t = Box::new((3, String::from("x")));
    println!("{:?}", e.map(move |x| x * t.0));
    println!("end");
}
