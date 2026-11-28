//@ milestone: M3
//@ expect: accept
// Mutating elements of an array of structs one at a time.
struct Cell {
    v: i32,
}

fn main() {
    let mut cells = [Cell { v: 1 }, Cell { v: 2 }, Cell { v: 3 }];
    for i in 0..3 {
        let c = &mut cells[i];
        c.v *= 2;
    }
    let total = cells[0].v + cells[1].v + cells[2].v;
    println!("{}", total);
}
