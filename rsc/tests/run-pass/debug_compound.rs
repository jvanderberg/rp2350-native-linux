//@ milestone: M2
// {:?} on tuples, arrays, slices, Option and Result (built-in Debug, no derives).
fn main() {
    let t = (1, "two", 3.5, 'c', true);
    println!("{:?}", t);
    let a = [1, 2, 3];
    println!("{:?}", a);
    let s: &[i32] = &a[1..];
    println!("{:?}", s);
    let empty: [i32; 0] = [];
    println!("{:?}", empty);
    let o: Option<i32> = Some(5);
    let n: Option<i32> = None;
    println!("{:?} {:?}", o, n);
    let r: Result<i32, &str> = Err("bad");
    let k: Result<i32, &str> = Ok(1);
    println!("{:?} {:?}", r, k);
    println!("{:?}", ((1, 2), [3, 4]));
    println!("{:?}", ());
}
