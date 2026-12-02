//@ milestone: M6
// A crate's statics holding an UnsafeCell are writable, and the entry runs
// their initializers (a struct literal around a call, and a `const fn`'s),
// std's left to its `.init_array`
use std::cell::UnsafeCell;

struct Counter(UnsafeCell<usize>);
unsafe impl Sync for Counter {}

impl Counter {
    const fn new(n: usize) -> Counter {
        Counter(UnsafeCell::new(n))
    }
    fn bump(&self) -> usize {
        unsafe {
            *self.0.get() += 1;
            *self.0.get()
        }
    }
}

static LIT: Counter = Counter(UnsafeCell::new(5));
static CALLED: Counter = Counter::new(10);

fn main() {
    LIT.bump();
    println!("{} {}", LIT.bump(), CALLED.bump());
    println!("{}", CALLED.bump() + LIT.bump());
}
