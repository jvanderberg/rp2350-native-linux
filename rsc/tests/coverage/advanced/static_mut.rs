//@ rank: 4
//@ item: static mut COUNTER
//@ src: Book 19.1
static mut COUNTER: u32 = 0;
fn add_to_count(inc: u32) {
    unsafe { COUNTER += inc; }
}
fn main() {
    add_to_count(3);
    add_to_count(4);
    let c = unsafe { COUNTER };
    println!("COUNTER: {c}");
}
