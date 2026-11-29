//@ rank: 2
//@ item: abs_diff, unsigned_abs
//@ src: std
fn main() {
    println!("{} {}", 3u32.abs_diff(10), (-5i32).abs_diff(5));
    println!("{} {}", i32::MIN.unsigned_abs(), (-3i64).unsigned_abs());
}
