//@ rank: 3
//@ item: is_power_of_two, next_power_of_two
//@ src: std
fn main() {
    println!("{} {} {}", 16u32.is_power_of_two(), 17u32.is_power_of_two(), 0u32.is_power_of_two());
    println!("{} {}", 17u32.next_power_of_two(), 1u64.next_power_of_two());
    println!("{:?}", 200u8.checked_next_power_of_two());
}
