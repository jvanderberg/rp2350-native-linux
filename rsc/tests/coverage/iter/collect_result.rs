//@ rank: 3
//@ item: collect::<Result<Vec<_>, _>>(), collect::<Option<Vec<_>>>()
//@ src: RBE 18.6
fn main() {
    let good: Result<Vec<i32>, _> = ["1", "2", "3"].iter().map(|s| s.parse::<i32>()).collect();
    let bad: Result<Vec<i32>, _> = ["1", "x", "3"].iter().map(|s| s.parse::<i32>()).collect();
    println!("{:?} {}", good, bad.is_err());
    let o: Option<Vec<u32>> = "123".chars().map(|c| c.to_digit(10)).collect();
    let n: Option<Vec<u32>> = "1a".chars().map(|c| c.to_digit(10)).collect();
    println!("{:?} {:?}", o, n);
}
