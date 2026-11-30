//@ milestone: M6
//@ std-lite: oracle-only
// G53: collect into Result<V, E> and Option<V>: the first error stops
// it, and the items before are pulled exactly once.
fn parse_all(line: &str) -> Result<Vec<i32>, std::num::ParseIntError> {
    line.split(',').map(|s| s.trim().parse::<i32>()).collect()
}
fn main() {
    let ok = parse_all("1, 2, 30");
    println!("{:?} {}", ok, ok.as_ref().map_or(0, |v| v.capacity()));
    match parse_all("4, x, 6") {
        Ok(v) => println!("ok {:?}", v),
        Err(e) => println!("err {}", e),
    }
    let mut pulled = Vec::new();
    let r: Result<Vec<u8>, String> = vec![Ok(1u8), Ok(2), Err(String::from("bad")), Ok(4)]
        .into_iter()
        .inspect(|x| pulled.push(x.is_ok()))
        .collect();
    println!("{:?} {:?}", r, pulled);
    let some: Option<Vec<u32>> = vec![Some(1), Some(2)].into_iter().collect();
    let none: Option<Vec<u32>> = vec![Some(1), None, Some(3)].into_iter().collect();
    let s: Option<String> = vec![Some('h'), Some('i')].into_iter().collect();
    println!("{:?} {:?} {:?} {}", some, none, s, some.as_ref().map_or(0, |v| v.capacity()));
    let e: Result<Vec<i32>, ()> = Vec::new().into_iter().collect();
    println!("{:?}", e);
}
