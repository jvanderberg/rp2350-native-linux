//@ rank: 2
//@ item: drop(x) early, with a Drop impl
//@ src: Book 15.3
struct Guard(&'static str);
impl Drop for Guard {
    fn drop(&mut self) { println!("release {}", self.0); }
}
fn main() {
    let a = Guard("a");
    let b = Guard("b");
    println!("start");
    drop(a);
    println!("middle");
    let _ = Guard("temp");
    println!("end {}", b.0);
}
