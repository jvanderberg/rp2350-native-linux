//@ rank: 2
//@ item: return from nested loops
//@ src: Book 3.3
fn find(grid: &[[i32; 3]; 3], target: i32) -> Option<(usize, usize)> {
    for r in 0..3 {
        for c in 0..3 {
            if grid[r][c] == target {
                return Some((r, c));
            }
        }
    }
    None
}
fn main() {
    let g = [[1, 2, 3], [4, 5, 6], [7, 8, 9]];
    println!("{:?} {:?}", find(&g, 6), find(&g, 10));
}
