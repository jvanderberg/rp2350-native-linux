//@ milestone: M5
// std::ops' operator traits (Add, Sub, Mul, Div, Rem, Neg, Not and the
// *Assign ones), implemented by user types and called by path and by
// method syntax; a defaulted `Rhs = Self`, an explicit Rhs, and Output.
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Not, Rem, RemAssign, Sub, SubAssign};

#[derive(Clone, Copy, Debug, PartialEq)]
struct V(i32, i32);

impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        V(self.0 + o.0, self.1 + o.1)
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        V(self.0 - o.0, self.1 - o.1)
    }
}
impl Mul<i32> for V {
    type Output = V;
    fn mul(self, k: i32) -> V {
        V(self.0 * k, self.1 * k)
    }
}
impl Div<i32> for V {
    type Output = V;
    fn div(self, k: i32) -> V {
        V(self.0 / k, self.1 / k)
    }
}
impl Rem<i32> for V {
    type Output = V;
    fn rem(self, k: i32) -> V {
        V(self.0 % k, self.1 % k)
    }
}
impl Neg for V {
    type Output = V;
    fn neg(self) -> V {
        V(-self.0, -self.1)
    }
}
impl Not for V {
    type Output = bool;
    fn not(self) -> bool {
        self.0 == 0 && self.1 == 0
    }
}
impl AddAssign for V {
    fn add_assign(&mut self, o: V) {
        self.0 += o.0;
        self.1 += o.1;
    }
}
impl SubAssign for V {
    fn sub_assign(&mut self, o: V) {
        self.0 -= o.0;
        self.1 -= o.1;
    }
}
impl MulAssign<i32> for V {
    fn mul_assign(&mut self, k: i32) {
        self.0 *= k;
        self.1 *= k;
    }
}
impl DivAssign<i32> for V {
    fn div_assign(&mut self, k: i32) {
        self.0 /= k;
        self.1 /= k;
    }
}
impl RemAssign<i32> for V {
    fn rem_assign(&mut self, k: i32) {
        self.0 %= k;
        self.1 %= k;
    }
}

fn sum<T: Add<Output = T>>(a: T, b: T) -> T {
    a.add(b)
}

fn main() {
    let a = V(7, -3);
    let b = V(2, 5);
    println!("{:?} {:?}", Add::add(a, b), a.sub(b));
    println!("{:?} {:?} {:?}", a.mul(3), Div::div(a, 2), a.rem(4));
    println!("{:?} {} {}", Neg::neg(a), a.not(), Not::not(V(0, 0)));
    let mut c = a;
    c.add_assign(b);
    AddAssign::add_assign(&mut c, V(1, 1));
    println!("{:?}", c);
    c.sub_assign(V(10, 0));
    c.mul_assign(-2);
    println!("{:?}", c);
    DivAssign::div_assign(&mut c, 3);
    c.rem_assign(3);
    println!("{:?}", c);
    println!("{:?} {}", sum(a, b), sum(a, b) == V(9, 2));
}
