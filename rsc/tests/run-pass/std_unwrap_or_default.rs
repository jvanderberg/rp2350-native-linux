//@ milestone: M5
// Option::unwrap_or_default and Result::unwrap_or_default, over
// primitives, String, Vec, a derive(Default) struct and a user Default;
// a Result's error is dropped.
#[derive(Default, Debug)]
struct P {
    x: i32,
    name: String,
}

#[derive(Debug)]
struct Z(u8);
impl Default for Z {
    fn default() -> Z {
        println!("Z::default");
        Z(9)
    }
}

struct E(i32);
impl Drop for E {
    fn drop(&mut self) {
        println!("drop E{}", self.0);
    }
}

fn main() {
    let a: Option<i32> = None;
    let b = Some(5);
    println!("{} {}", a.unwrap_or_default(), b.unwrap_or_default());
    let s: Option<String> = None;
    println!("[{}] [{}]", s.unwrap_or_default(), Some(String::from("hi")).unwrap_or_default());
    let v: Option<Vec<u8>> = None;
    println!("{:?}", v.unwrap_or_default());
    let p: Option<P> = None;
    println!("{:?}", p.unwrap_or_default());
    println!("{:?}", Some(Z(1)).unwrap_or_default());
    let z: Option<Z> = None;
    let z = z.unwrap_or_default();
    println!("{:?} {}", z, z.0);
    let q: Option<P> = None;
    let q = q.unwrap_or_default();
    println!("{} {}", q.x, q.name.len());
    let f: Option<bool> = None;
    let c: Option<char> = None;
    println!("{} {:?}", f.unwrap_or_default(), c.unwrap_or_default());

    let r: Result<i32, E> = Err(E(1));
    println!("{}", r.unwrap_or_default());
    let o: Result<i32, E> = Ok(3);
    println!("{}", o.unwrap_or_default());
    let rs: Result<String, String> = Err(String::from("bad"));
    println!("[{}]", rs.unwrap_or_default());
    let rz: Result<Z, E> = Err(E(2));
    println!("{:?}", rz.unwrap_or_default());
}
