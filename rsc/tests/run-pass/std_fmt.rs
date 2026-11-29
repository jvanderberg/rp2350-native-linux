//@ milestone: M5
// Formatting std-lite's types. Depends on rsc's compiler-known
// Display/Debug for String, Vec<T>, Box<T> (rsc/std has no fmt impls).

fn main() {
    let s = String::from("hi \"there\"");
    println!("{} {:?}", s, s);
    println!("[{:>12}] [{:<6}] [{:^8}]", String::from("right"), String::from("left"), String::from("mid"));
    let mut v: Vec<i32> = Vec::new();
    println!("{:?}", v);
    v.push(1);
    v.push(-2);
    println!("{:?}", v);
    let mut vs: Vec<String> = Vec::new();
    vs.push(String::from("a"));
    vs.push(String::from("b\n"));
    println!("{:?}", vs);
    let mut vv: Vec<Vec<u8>> = Vec::new();
    vv.push(Vec::new());
    vv[0].push(3);
    vv.push(Vec::new());
    println!("{:?}", vv);
    let b = Box::new(5);
    println!("{} {:?}", b, b);
    let o: Option<String> = Some(String::from("x"));
    println!("{:?}", o);
    let r: Result<Vec<i32>, String> = Err(String::from("no"));
    println!("{:?}", r);
    println!("{:#?}", v);
}
