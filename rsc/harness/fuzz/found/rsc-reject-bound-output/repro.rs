// rsc-reject (sema): R, fixed only by the bound's associated type (F: Fn(A) -> R, or
// F: Tr<O = R>), stays open when F comes from an argument or self rather than a closure
// literal; an `as` cast (or a {:x} format) then fixes R wrongly. rustc accepts all three.
// rsc stops at the first; each of main's last three lines alone gives:
//   line 45:  `{closure}: Fn<(u8,), u64>` is not satisfied
//   line 46:  `_: fmt::LowerHex` is not satisfied
//   line 47:  `u8: Tr<u64>` is not satisfied
// call1(|x: u8| x as u16, 5) as u64 is fine: there F is the closure literal.
struct H<F> {
    f: F,
}

impl<F> H<F> {
    fn run<A, R>(&self, a: A) -> R
    where
        F: Fn(A) -> R,
    {
        (self.f)(a)
    }
}

fn run2<A, R, F: Fn(A) -> R>(f: &F, a: A) -> R {
    f(a)
}

trait Tr {
    type O;
    fn get(&self) -> Self::O;
}

impl Tr for u8 {
    type O = u16;
    fn get(&self) -> u16 {
        *self as u16
    }
}

fn run3<R, F: Tr<O = R>>(f: F) -> R {
    f.get()
}

fn main() {
    let h = H { f: |x: u8| x as u16 };
    let c = |x: u8| x as u16;
    println!("{}", h.run(5u8) as u64);
    println!("{:x}", run2(&c, 5u8));
    println!("{}", run3(5u8) as u64);
}
