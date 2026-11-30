//@ milestone: M6
// 3.4.12 (C): a Vec<Box<dyn Tr>> whose elements have drop glue, truncated
// (the tail dropped through the vtable) and then dropped.
trait Tr { fn n(&self) -> usize; }
struct S { name: String, parts: Vec<u32> }
impl Tr for S { fn n(&self) -> usize { self.name.len() + self.parts.len() } }
impl Drop for S { fn drop(&mut self) { println!("drop {} {:?}", self.name, self.parts); } }
struct T(Vec<String>);
impl Tr for T { fn n(&self) -> usize { self.0.len() } }
fn main() {
    let mut v: Vec<Box<dyn Tr>> = Vec::new();
    for i in 0..4u32 {
        v.push(Box::new(S { name: format!("s{}", i), parts: (0..i).collect() }));
        v.push(Box::new(T(vec![String::from("t"); i as usize])));
    }
    println!("{}", v.iter().map(|x| x.n()).sum::<usize>());
    v.truncate(3);
    println!("after truncate {}", v.len());
    let last = v.pop();
    println!("popped {}", last.map_or(0, |x| x.n()));
    drop(v);
    println!("end");
}
