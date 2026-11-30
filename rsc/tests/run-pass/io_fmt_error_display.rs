//@ milestone: M6
// G135: fmt::Error's Display (core's text), directly, padded, through a
// generic `T: Display` and to_string, beside its Debug.
use std::fmt;
fn show<T: fmt::Display>(t: T) -> String { format!("[{}]", t) }
fn main() {
    let e = fmt::Error;
    println!("{}", e);
    println!("{:?} {}", e, show(fmt::Error));
    println!("<{:>50}>", fmt::Error);
    let s = e.to_string();
    println!("{} {}", s.len(), s == fmt::Error.to_string());
    let r: fmt::Result = Err(fmt::Error);
    if let Err(x) = r { println!("err: {}", x); }
}
