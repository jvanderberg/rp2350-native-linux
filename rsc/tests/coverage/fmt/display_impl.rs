//@ rank: 2
//@ item: impl fmt::Display, used with {}, to_string(), {:>10}
//@ src: Book 10.2
use std::fmt;
struct Point { x: i32, y: i32 }
impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}
struct Matrix(Vec<Vec<i32>>);
impl fmt::Display for Matrix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for row in &self.0 {
            writeln!(f, "{}", row.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" "))?;
        }
        Ok(())
    }
}
fn main() {
    let p = Point { x: 1, y: -2 };
    println!("{} {}", p, p.to_string().len());
    println!("[{:>10}]", p.to_string());
    print!("{}", Matrix(vec![vec![1, 2], vec![3, 4]]));
}
