//@ rank: 1
//@ item: Copy types stay usable after assignment
//@ src: Book 4.1
#[derive(Clone, Copy, Debug)]
struct P { x: i32 }
fn main() {
    let x = 5;
    let y = x;
    println!("{x} {y}");
    let a = P { x: 1 };
    let b = a;
    println!("{:?} {:?}", a, b);
    let t = (1, 2.0, 'c');
    let u = t;
    println!("{:?} {:?}", t, u);
}
