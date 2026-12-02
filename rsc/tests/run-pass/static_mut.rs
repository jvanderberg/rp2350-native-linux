//@ milestone: M6
// G169: `static mut`, read and written in `unsafe` (in .data, used
// through a `*mut T`): a counter (the Book's 19.1), an array's index
// writes, a struct's field writes, an `&mut self` method on one
#[derive(Debug)]
struct Stats { hits: u32, last: i64 }
impl Stats {
    fn bump(&mut self) { self.hits += 100; }
}
static mut COUNTER: u32 = 0;
static mut BUF: [u8; 4] = [0; 4];
static mut STATS: Stats = Stats { hits: 0, last: -1 };
static PLAIN: u32 = 5;
fn add_to_count(inc: u32) {
    unsafe { COUNTER += inc; }
}
fn record(i: usize, v: i64) {
    unsafe {
        BUF[i % 4] += 1;
        STATS.hits += 1;
        STATS.last = v;
    }
}
fn main() {
    add_to_count(3);
    add_to_count(4);
    let c = unsafe { COUNTER };
    println!("COUNTER: {c}");
    for i in 0..6 { record(i, i as i64 * 10); }
    unsafe {
        STATS.bump();
        let b = BUF;
        println!("{:?} {} {} {}", b, STATS.hits, STATS.last, PLAIN);
    }
}
