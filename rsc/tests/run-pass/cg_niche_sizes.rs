//@ milestone: M6
// G57: enums laid out in a niche have rustc's sizes (32-bit target).
use std::cmp::Ordering;
use std::mem::size_of;
use std::rc::Rc;

#[allow(dead_code)]
enum Two {
    A(Box<i32>),
    B,
}

#[allow(dead_code)]
enum Three {
    A(bool),
    B,
    C,
}

#[allow(dead_code)]
enum Mid {
    B,
    A(&'static u8),
    C,
}

fn main() {
    println!("&T {} {}", size_of::<&u32>(), size_of::<Option<&u32>>());
    println!("&str {}", size_of::<Option<&str>>());
    println!("&[u8] {}", size_of::<Option<&[u8]>>());
    println!("&mut {}", size_of::<Option<&mut u64>>());
    println!("fn {}", size_of::<Option<fn(u32) -> u32>>());
    println!("Box {}", size_of::<Option<Box<i32>>>());
    println!("Vec {} {}", size_of::<Vec<u8>>(), size_of::<Option<Vec<u8>>>());
    println!("String {}", size_of::<Option<String>>());
    println!("Rc {}", size_of::<Option<Rc<u32>>>());
    println!("bool {} {}", size_of::<Option<bool>>(), size_of::<Option<Option<bool>>>());
    println!("char {} {}", size_of::<Option<char>>(), size_of::<Option<Option<char>>>());
    println!("Ordering {}", size_of::<Option<Ordering>>());
    println!("u8 {} {}", size_of::<Option<u8>>(), size_of::<Option<Option<u8>>>());
    println!("u32 {}", size_of::<Option<u32>>());
    println!("tuple {} {}", size_of::<Option<(u8, bool)>>(), size_of::<Option<(u32, &u8)>>());
    println!("array {}", size_of::<Option<[&u8; 2]>>());
    println!("Two {} Three {} Mid {}", size_of::<Two>(), size_of::<Three>(), size_of::<Mid>());
    println!("Result {}", size_of::<Result<(), Box<i32>>>());
}
