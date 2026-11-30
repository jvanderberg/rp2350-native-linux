//@ rank: 1
//@ item: vec![0; n], vec![vec![0; w]; h] 2D grids
//@ src: std
fn main() {
    let n = 4;
    let zeros = vec![0; n];
    let mut grid = vec![vec!['.'; 3]; 2];
    grid[1][2] = '#';
    for row in &grid {
        let s: String = row.iter().collect();
        println!("{s}");
    }
    let strs = vec![String::from("x"); 2];
    println!("{:?} {:?} {}", zeros, strs, grid.len() * grid[0].len());
}
