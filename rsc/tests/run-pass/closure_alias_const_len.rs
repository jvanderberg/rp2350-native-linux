//@ milestone: M6
// G33 (stackfall): a const as an array length inside a type alias, the
// alias used in a const's, a static's, a struct field's and a local's type.
const W: usize = 4;
const H: usize = W - 1;
type Row = [u8; W];
type Grid = [Row; H];
const EMPTY: Row = [0; W];
static START: Grid = [EMPTY; H];

struct Board {
    cells: Grid,
}

fn main() {
    let mut b = Board { cells: START };
    b.cells[1][2] = 7;
    let r: Row = b.cells[1];
    println!("{} {} {:?} {}", W, H, r, b.cells.len());
}
