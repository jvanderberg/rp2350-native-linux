//@ rank: 1
//@ item: #[derive(Clone, Copy)]
//@ src: Book 5.2
#[derive(Debug, Clone, Copy, PartialEq)]
struct V2 { x: f32, y: f32 }
#[derive(Debug, Clone)]
struct Named { name: String, v: V2 }
fn main() {
    let a = V2 { x: 1.0, y: 2.0 };
    let b = a;
    let n = Named { name: "n".into(), v: a };
    let mut m = n.clone();
    m.name.push('2');
    println!("{:?} {:?} {:?} {:?}", a, b, n, m);
}
