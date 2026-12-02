//@ milestone: M5
// PartialOrd and Ord for String, Vec<T> and Box<T>: lexicographic for
// String (bytes) and Vec (elements, then length), the contents' own for
// Box; `<` and friends, partial_cmp, cmp, max, min.
use std::cmp::Ordering;

// (`std::option::Option`: the one PartialOrd names in std-tests' host
// build too, where the prelude's Option is std-lite's)
#[derive(PartialEq, Eq, Debug)]
struct W(i32);
impl PartialOrd for W {
    fn partial_cmp(&self, o: &W) -> std::option::Option<Ordering> {
        println!("pcmp {} {}", self.0, o.0);
        self.0.partial_cmp(&o.0)
    }
}
impl Ord for W {
    fn cmp(&self, o: &W) -> Ordering {
        println!("cmp {} {}", self.0, o.0);
        self.0.cmp(&o.0)
    }
}

fn main() {
    let a = String::from("apple");
    let b = String::from("apricot");
    let c = String::from("app");
    println!("{} {} {} {}", a < b, a > c, c <= a, b >= b);
    println!("{:?} {:?} {:?}", a.cmp(&b), b.cmp(&a), a.cmp(&a));
    println!("{:?}", c.partial_cmp(&a));
    let m = a.clone().max(b.clone());
    println!("{} {}", m, std::cmp::min(a.clone(), c.clone()));

    let v1 = vec![1, 2, 3];
    let v2 = vec![1, 2, 4];
    let v3 = vec![1, 2];
    println!("{} {} {} {}", v1 < v2, v1 > v3, v3 <= v1, v2 >= v2);
    println!("{:?} {:?} {:?}", v1.cmp(&v2), v1.cmp(&v3), v3.cmp(&v3));
    let e: Vec<i32> = Vec::new();
    println!("{} {:?}", e < v3, e.cmp(&e));
    let vs = vec![String::from("b"), String::from("a")];
    let ws = vec![String::from("b"), String::from("c")];
    println!("{}", vs < ws);

    let x = vec![W(1), W(5), W(2)];
    let y = vec![W(1), W(3), W(9)];
    println!("lt {}", x < y);
    println!("{:?}", x.cmp(&y));

    let b1 = Box::new(3);
    let b2 = Box::new(7);
    println!("{} {} {:?}", b1 < b2, b1 >= b2, b1.cmp(&b2));
    let bw1 = Box::new(W(4));
    let bw2 = Box::new(W(4));
    println!("le {}", bw1 <= bw2);
    println!("{:?}", bw1.cmp(&bw2));
    let bs = Box::new(String::from("z"));
    println!("{}", bs > Box::new(String::from("y")));
}
