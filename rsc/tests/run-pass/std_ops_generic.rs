//@ milestone: M5
// The operator traits at the primitives, through generic fns: core's set
// (compiler-known, as clone and eq) for every int and float (Add..Rem and
// the *Assigns), Neg for the signed ones and floats, Not for the ints and
// bool, all 138 reached; and std-lite's String Add<&str> and
// AddAssign<&str> behind a bound.
use std::fmt::Display;
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Not, Rem, RemAssign, Sub, SubAssign};

fn sum<T: Add<Output = T>>(a: T, b: T) -> T {
    a + b
}

fn arith<T>(a: T, b: T)
where
    T: Add<Output = T> + Sub<Output = T> + Mul<Output = T> + Div<Output = T> + Rem<Output = T> + Copy + Display,
{
    println!("{} {} {} {} {}", a + b, a - b, a * b, a / b, a % b);
}

fn assign<T>(a: T, b: T) -> T
where
    T: AddAssign + SubAssign + MulAssign + DivAssign + RemAssign + Copy,
{
    let mut x = a;
    x += b;
    x *= b;
    x -= a;
    x /= b;
    x %= a;
    x
}

fn neg<T: Neg<Output = T>>(a: T) -> T {
    -a
}

fn not<T: Not<Output = T>>(a: T) -> T {
    !a
}

fn total<T: AddAssign + Copy>(xs: &[T], zero: T) -> T {
    let mut t = zero;
    for i in 0..xs.len() {
        t += xs[i];
    }
    t
}

fn bang<T: Add<&'static str, Output = T>>(a: T) -> T {
    a + "!"
}

fn shout<T: AddAssign<&'static str>>(a: &mut T) {
    *a += "?";
}

fn main() {
    println!("{} {} {}", sum(2i32, 3), sum(1.5f64, 2.25), sum(250u8, 5));

    arith(12i8, -5);
    arith(-300i16, 7);
    arith(-100000i32, 7);
    arith(10000000000i64, -7);
    arith(-77isize, 5);
    arith(20u8, 7);
    arith(600u16, 7);
    arith(400000u32, 7);
    arith(1800000000000u64, 7);
    arith(77usize, 5);
    arith(7.5f32, 2.0);
    arith(-7.5f64, 2.0);

    println!(
        "{} {} {} {} {} {} {} {} {} {} {} {}",
        assign(9i8, 4),
        assign(9i16, 4),
        assign(9i32, 4),
        assign(9i64, 4),
        assign(9isize, 4),
        assign(9u8, 4),
        assign(9u16, 4),
        assign(9u32, 4),
        assign(9u64, 4),
        assign(9usize, 4),
        assign(9.0f32, 4.0),
        assign(9.0f64, 4.0)
    );

    println!(
        "{} {} {} {} {} {} {}",
        neg(5i8),
        neg(-5i16),
        neg(5i32),
        neg(i64::MAX),
        neg(5isize),
        neg(0.5f32),
        neg(-2.5f64)
    );

    println!(
        "{} {} {} {} {} {} {} {} {} {} {} {}",
        not(5i8),
        not(-5i16),
        not(0i32),
        not(1i64),
        not(-1isize),
        not(5u8),
        not(5u16),
        not(0u32),
        not(1u64),
        not(0usize) as u32, // usize::MAX differs by target: compare its low 32 bits
        not(true),
        not(false)
    );

    let v = vec![1i32, 2, 3, 4];
    let w = vec![0.5f64, 0.25];
    println!("{} {}", total(&v, 0), total(&w, 1.0));

    let s = bang(String::from("hi"));
    let mut t = String::from("what");
    shout(&mut t);
    shout(&mut t);
    println!("{} {}", s, t);
}
