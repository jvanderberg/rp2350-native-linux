//@ milestone: M5
//@ expect: E0382
// A `T` passed to a generic function twice in a generic body.
fn consume<T>(_x: T) {}

fn twice<T>(x: T) {
    consume(x);
    consume(x);
}

fn main() {
    twice(1);
}
