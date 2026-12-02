//@ milestone: M5
//@ std-lite: oracle-only
// str::parse and FromStr for the integer types: signs, bounds, overflow
// either way, empty and invalid input, ParseIntError's Display, Debug and
// kind(), turbofish and inference. Under rustc these reach core's parse;
// std-tests/host/ext_check.rs checks std-lite's.
use std::num::{IntErrorKind, ParseIntError};
use std::str::FromStr;

fn show(r: Result<i64, ParseIntError>) {
    match r {
        Ok(n) => println!("ok {}", n),
        Err(e) => println!("err {} / {:?}", e, e),
    }
}

fn main() {
    let a: i32 = "42".parse().unwrap();
    let b = "-17".parse::<i32>().unwrap();
    let c = "+8".parse::<u8>().unwrap();
    println!("{} {} {}", a, b, c);
    println!("{:?} {:?}", "127".parse::<i8>(), "-128".parse::<i8>());
    println!("{:?} {:?}", "128".parse::<i8>(), "-129".parse::<i8>());
    println!("{:?} {:?} {:?}", "255".parse::<u8>(), "256".parse::<u8>(), "-1".parse::<u8>());
    println!("{:?} {:?}", "65535".parse::<u16>(), "-32768".parse::<i16>());
    println!("{:?}", "4294967295".parse::<u32>());
    println!("{:?}", "18446744073709551615".parse::<u64>());
    println!("{:?}", "18446744073709551616".parse::<u64>());
    println!("{:?} {:?}", "9223372036854775807".parse::<i64>(), "-9223372036854775808".parse::<i64>());
    println!("{:?}", "-9223372036854775809".parse::<i64>());
    println!("{:?} {:?}", "0".parse::<usize>(), "-0".parse::<isize>());
    println!("{:?} {:?}", "007".parse::<u32>(), "+0".parse::<i32>());
    show("".parse());
    show("+".parse());
    show("-".parse());
    show(" 1".parse());
    show("1 ".parse());
    show("12a".parse());
    show("99999999999999999999x".parse());
    show("x99999999999999999999".parse());
    show("-99999999999999999999".parse());
    show("1_000".parse());
    show("١".parse());
    let e = "abc".parse::<u16>().unwrap_err();
    println!("[{}] [{:>32}] [{:<5}]", e, e, e);
    println!("{}", *e.kind() == IntErrorKind::InvalidDigit);
    println!("{:?}", "".parse::<u8>().unwrap_err().kind());
    println!("{:?} {:?}", i32::from_str("-5"), u64::from_str("x"));
    let n: u16 = " 31 ".trim().parse().unwrap_or(0);
    println!("{}", n);
    let total: i32 = "3".parse::<i32>().unwrap() + "4".parse::<i32>().unwrap();
    println!("{}", total);
}
