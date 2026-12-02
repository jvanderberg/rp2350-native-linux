//@ rank: 3
//@ item: `[[T; N]].concat()`, `Vec<[T; N]>` flatten, sort and dedup (G3)
//@ src: std
fn main() {
    let grid = [[1, 2], [3, 4]];
    let flat: Vec<i32> = grid.concat();
    println!("{:?}", flat);
    let mut pts: Vec<[i32; 2]> = vec![[2, 1], [1, 5], [2, 1], [1, 2]];
    pts.sort();
    pts.dedup();
    println!("{:?}", pts);
    let all: Vec<i32> = pts.iter().flatten().copied().collect();
    println!("{:?} {:?}", all, pts.iter().max());
}
