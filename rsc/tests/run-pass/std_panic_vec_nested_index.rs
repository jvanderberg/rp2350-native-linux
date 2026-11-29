//@ milestone: M5
// An out-of-bounds index on an inner Vec of a Vec<Vec<_>>.

fn main() {
    let mut m: Vec<Vec<i32>> = Vec::new();
    for i in 0..3 {
        let mut row = Vec::new();
        for j in 0..i + 1 {
            row.push(j);
        }
        m.push(row);
    }
    println!("{} {}", m[2][2], m[1].len());
    let x = m[1][5];
    println!("{}", x);
}
