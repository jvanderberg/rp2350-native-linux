//@ rank: 2
//@ item: (i32, i32) keys (grid coordinates)
//@ src: std
use std::collections::HashMap;
fn main() {
    let mut grid: HashMap<(i32, i32), char> = HashMap::new();
    for (y, line) in ["#.", ".#"].iter().enumerate() {
        for (x, c) in line.chars().enumerate() {
            grid.insert((x as i32, y as i32), c);
        }
    }
    let walls = grid.values().filter(|&&c| c == '#').count();
    println!("{walls} {:?} {:?}", grid.get(&(1, 1)), grid.get(&(5, 5)));
}
