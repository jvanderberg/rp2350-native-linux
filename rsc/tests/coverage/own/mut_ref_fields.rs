//@ rank: 2
//@ item: &mut to a struct field, to a Vec element
//@ src: Book 4.2
struct P { x: i32, y: i32 }
fn main() {
    let mut p = P { x: 1, y: 2 };
    let rx = &mut p.x;
    *rx += 10;
    let ry = &mut p.y;
    *ry *= 3;
    println!("{} {}", p.x, p.y);
    let mut v = vec![1, 2, 3];
    if let Some(last) = v.last_mut() {
        *last = 99;
    }
    let e = &mut v[0];
    *e = -1;
    println!("{:?}", v);
}
