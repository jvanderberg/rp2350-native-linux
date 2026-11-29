//@ rank: 4
//@ item: a manual impl fmt::Debug with debug_struct / debug_list
//@ src: std
use std::fmt;
struct P { x: i32, name: String }
impl fmt::Debug for P {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_struct("P").field("x", &self.x).field("name", &self.name).finish()
    }
}
struct L(Vec<i32>);
impl fmt::Debug for L {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_list().entries(self.0.iter()).finish()
    }
}
fn main() {
    let p = P { x: 1, name: "n".into() };
    println!("{:?}", p);
    println!("{:#?}", p);
    println!("{:?}", L(vec![1, 2]));
}
