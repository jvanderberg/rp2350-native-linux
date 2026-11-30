//@ milestone: M6
// 3.4.12 (C): `Box<dyn Fn(u64) -> u64>` in a struct field, called as
// `(self.op)(x)` through `&self` and `&mut self`, and kept in a Vec (AoC's
// monkeys).
struct Monkey { items: Vec<u64>, op: Box<dyn Fn(u64) -> u64>, div: u64, seen: u64 }
impl Monkey {
    fn inspect(&self, x: u64) -> u64 { (self.op)(x) / 3 }
    fn turn(&mut self) -> Vec<(bool, u64)> {
        let mut out = Vec::new();
        for i in 0..self.items.len() {
            let w = (self.op)(self.items[i]) / 3;
            self.seen += 1;
            out.push((w % self.div == 0, w));
        }
        self.items.clear();
        out
    }
}
fn main() {
    let k = 19;
    let mut ms = vec![
        Monkey { items: vec![79, 98], op: Box::new(move |x| x * k), div: 23, seen: 0 },
        Monkey { items: vec![54, 65, 75], op: Box::new(|x| x + 6), div: 19, seen: 0 },
        Monkey { items: vec![79], op: Box::new(|x| x * x), div: 13, seen: 0 },
    ];
    println!("{}", ms[2].inspect(4));
    for m in ms.iter_mut() {
        println!("{:?}", m.turn());
    }
    println!("{:?}", ms.iter().map(|m| m.seen).collect::<Vec<_>>());
}
