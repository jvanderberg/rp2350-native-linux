//@ milestone: M5
//@ expect: E0597
// `T: 'static` in an impl's generics, and in a `where` clause, bound the
// method's instantiation too.
struct W<T>(T);

impl<T: 'static> W<T> {
    fn go(self) {}
}

fn also<U>(_: U)
where
    U: 'static,
{
}

fn main() {
    also(5u8);
    let x = 5;
    W(&x).go();
}
