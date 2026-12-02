//@ milestone: M3
//@ expect: accept
// A borrow alive across a labeled break out of nested loops.
fn main() {
    let grid = [[1, 2], [3, 4]];
    let mut found = &grid[0][0];
    'outer: for i in 0..2 {
        for j in 0..2 {
            if grid[i][j] == 3 {
                found = &grid[i][j];
                break 'outer;
            }
        }
    }
    println!("{}", found);
}
