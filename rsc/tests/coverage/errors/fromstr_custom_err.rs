//@ rank: 2
//@ item: `impl FromStr` with a custom `Err` (From<ParseIntError> for it, `?` inside), then `s.parse::<T>()?` and a typed `.parse()`
//@ src: std::str::FromStr
use std::str::FromStr;
#[derive(Debug, PartialEq)]
struct Point { x: i32, y: i32 }
#[derive(Debug)]
enum PointErr { Shape, Num(std::num::ParseIntError) }
impl From<std::num::ParseIntError> for PointErr { fn from(e: std::num::ParseIntError) -> Self { PointErr::Num(e) } }
impl FromStr for Point {
    type Err = PointErr;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (a, b) = s.split_once(',').ok_or(PointErr::Shape)?;
        Ok(Point { x: a.trim().parse()?, y: b.trim().parse()? })
    }
}
fn sum(s: &str) -> Result<i32, PointErr> {
    let p: Point = s.parse()?;
    let q = s.parse::<Point>()?;
    Ok(p.x + q.y)
}
fn main() { println!("{:?} {:?} {:?}", sum("1, 2"), sum("1 2"), sum("1,z")); }
