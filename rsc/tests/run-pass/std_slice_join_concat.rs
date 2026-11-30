//@ milestone: M6
//@ std-lite: oracle-only
// G38: join and concat on [String], [&str] and [Vec<T>], with alloc's
// exact capacities.
fn main() {
    let words = vec![String::from("alpha"), String::from("beta"), String::from("gamma")];
    let j = words.join(", ");
    let c = words.concat();
    println!("{} {} | {} {}", j, j.capacity(), c, c.capacity());
    let parts = ["a", "bb", "", "ccc"];
    let pj = parts.join("-");
    println!("{:?} {} {:?}", pj, pj.capacity(), parts.concat());
    let none: Vec<&str> = Vec::new();
    let e = none.join("::");
    println!("{:?} {} {:?}", e, e.capacity(), none.concat());
    let one = [String::from("solo")];
    println!("{:?}", one.join(" and "));
    let grid = vec![vec![1, 2], vec![], vec![3], vec![4, 5, 6]];
    let flat = grid.concat();
    println!("{:?} {}", flat, flat.capacity());
    let names = vec![vec![String::from("x")], vec![String::from("y"), String::from("z")]];
    let all: Vec<String> = names.concat();
    println!("{:?} {}", all, all.capacity());
    let line: Vec<String> = (1..5).map(|i| i.to_string()).collect();
    println!("{}", line.join(" "));
}
