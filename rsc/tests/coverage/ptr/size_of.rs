//@ rank: 4
//@ item: mem::size_of::<T>()
//@ src: std
use std::mem::size_of;
fn main() {
    println!("{} {} {} {}", size_of::<u8>(), size_of::<u64>(), size_of::<char>(), size_of::<(u8, u32)>());
    println!("{} {}", size_of::<Option<Box<i32>>>(), size_of::<[u16; 5]>());
}
