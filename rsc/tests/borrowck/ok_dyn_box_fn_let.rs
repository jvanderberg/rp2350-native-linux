//@ milestone: M6
//@ expect: accept
//@ known: S: G126: a `Box<dyn ..>` written in a body (`let`, `as`) is ascribed `+ 'static`; rustc infers its object lifetime there
// The object lifetime default of a `Box<dyn Tr>` written in a body (a
// `let` type, an `as` cast) is inferred, not `'static` (the reference:
// "inferred in expressions"): a boxed closure borrowing a local, used
// while the local lives.
trait Get {
    fn get(&self) -> i32;
}

struct R<'a>(&'a i32);

impl<'a> Get for R<'a> {
    fn get(&self) -> i32 {
        *self.0
    }
}

fn main() {
    let mut v = vec![1, 2, 3];
    {
        let mut f: Box<dyn FnMut(i32)> = Box::new(|x| v.push(x));
        f(4);
    }
    println!("{:?}", v);

    let x = 5;
    let b: Box<dyn Get> = Box::new(R(&x));
    let c = Box::new(R(&x)) as Box<dyn Get>;
    println!("{} {}", b.get(), c.get());
}
