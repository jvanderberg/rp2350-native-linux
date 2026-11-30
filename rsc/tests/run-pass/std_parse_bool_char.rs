//@ milestone: M6
//@ std-lite: oracle-only
// G50: str::parse for bool and char (A's r1 items): the values, the
// errors' Display (padded too) and Debug, the error types by path, and
// parse in a map/collect.
fn main() {
    for s in ["true", "false", "True", "", " true", "truex"] {
        match s.parse::<bool>() {
            Ok(b) => println!("{:?} -> {}", s, b),
            Err(e) => println!("{:?} -> {} / {:?}", s, e, e),
        }
    }
    for s in ["x", "", "xy", "é", "😀", "é!"] {
        match s.parse::<char>() {
            Ok(c) => println!("{:?} -> {:?} {}", s, c, c as u32),
            Err(e) => println!("{:?} -> {} / {:?}", s, e, e),
        }
    }
    let b: bool = "true".parse().unwrap();
    let c: char = "q".parse().unwrap();
    let flags: Vec<bool> = "true false true".split(' ').map(|w| w.parse().unwrap()).collect();
    println!("{} {} {:?}", b, c, flags);
    let e: std::str::ParseBoolError = "no".parse::<bool>().unwrap_err();
    let f: std::char::ParseCharError = "".parse::<char>().unwrap_err();
    println!("[{:>45}] [{:.9}] {}", e, f, e == "x".parse::<bool>().unwrap_err());
}
