//@ milestone: M5
//@ expect: E0597
// A generic method's returned reference borrows its receiver, which goes
// out of scope before the reference's last use.
struct Wrap<T> {
    inner: T,
}

impl<T> Wrap<T> {
    fn get(&self) -> &T {
        &self.inner
    }
}

fn main() {
    let r;
    {
        let w = Wrap { inner: 5 };
        r = w.get();
    }
    println!("{}", r);
}
