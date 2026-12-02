//@ milestone: M6
// std's `LockResult<MutexGuard<'a, T>>` (a type alias) in a signature keeps
// the guard's lifetime: with two input lifetimes (no elision to pick), and
// next to `&self` (whose lifetime the output must not take); and
// `Mutex::lock`'s own `LockResult<MutexGuard<'_, T>>`
use std::sync::{LockResult, Mutex, MutexGuard};

fn lock_it<'a, T>(m: &'a Mutex<T>, tag: &str) -> LockResult<MutexGuard<'a, T>> {
    print!("{} ", tag);
    m.lock()
}

struct Picker {
    which: usize,
}

impl Picker {
    fn pick<'a>(&self, ms: &'a [Mutex<i32>]) -> LockResult<MutexGuard<'a, i32>> {
        ms[self.which].lock()
    }
}

fn main() {
    let m = Mutex::new(vec![1, 2]);
    {
        let tag = String::from("a");
        let mut g = lock_it(&m, &tag).unwrap();
        g.push(3);
    }
    println!("{:?}", *m.lock().unwrap());

    let ms = [Mutex::new(10), Mutex::new(20)];
    let g;
    {
        let p = Picker { which: 1 };
        g = p.pick(&ms);
    }
    let mut g = g.unwrap();
    *g += 1;
    println!("{}", *g);
    drop(g);
    println!("{}", *ms[1].lock().unwrap());
}
