//@ milestone: M6
// WORKAROUND COPY of tests/ports/traits_math.rs, edited only to get past these
// rsc gaps (rsc/tests/ports/STATUS.md): S37 = 3.7 str, R1 = 3.7.4, P7 = G38, P36 = G82, P37 = G77, P38 = G89, P39 = G91, P40 = G90, ICE1 = G86.
// Remove it when tests/ports/traits_math.rs passes as written.
// traits_math: traits and generics the way a numeric library uses them.
// A Rational type with the operator traits, Ord, Display, FromStr, Sum and
// Product; a Num trait with associated consts implemented for i64, f64
// and Rational; generic Vec2<T> and Matrix<T> with Add/Mul/Index; a
// polynomial with Horner evaluation and derivative; and a Shape trait
// with default methods used through generics.
use std::cmp::Ordering;
use std::fmt;
use std::iter::{Product, Sum};
use std::ops::{Add, AddAssign, Div, Index, IndexMut, Mul, Neg, Sub};
use std::str::FromStr;

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 {
        a.abs()
    } else {
        gcd(b, a % b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Rational {
    num: i64,
    den: i64,
}

impl Rational {
    fn new(num: i64, den: i64) -> Rational {
        assert!(den != 0, "zero denominator");
        let g = gcd(num, den).max(1);
        let s = if den < 0 { -1 } else { 1 };
        Rational { num: s * num / g, den: s * den / g }
    }
    fn recip(self) -> Rational {
        Rational::new(self.den, self.num)
    }
}

impl fmt::Display for Rational {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.den == 1 {
            write!(f, "{}", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}

impl FromStr for Rational {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let (n, d) = s.split_once('/').unwrap_or((s, "1"));
        let n = n.trim().parse::<i64>().map_err(|e| format!("{:?}: {}", s, e))?;
        let d = d.trim().parse::<i64>().map_err(|e| format!("{:?}: {}", s, e))?;
        if d == 0 {
            return Err(format!("{:?}: zero denominator", s));
        }
        Ok(Rational::new(n, d))
    }
}

impl Add for Rational {
    type Output = Rational;
    fn add(self, o: Rational) -> Rational {
        Rational::new(self.num * o.den + o.num * self.den, self.den * o.den)
    }
}
impl Sub for Rational {
    type Output = Rational;
    fn sub(self, o: Rational) -> Rational {
        self + -o
    }
}
impl Mul for Rational {
    type Output = Rational;
    fn mul(self, o: Rational) -> Rational {
        Rational::new(self.num * o.num, self.den * o.den)
    }
}
impl Div for Rational {
    type Output = Rational;
    fn div(self, o: Rational) -> Rational {
        self * o.recip()
    }
}
impl Neg for Rational {
    type Output = Rational;
    fn neg(self) -> Rational {
        Rational { num: -self.num, den: self.den }
    }
}
impl AddAssign for Rational {
    fn add_assign(&mut self, o: Rational) {
        *self = *self + o;
    }
}
impl Ord for Rational {
    fn cmp(&self, o: &Rational) -> Ordering {
        (self.num * o.den).cmp(&(o.num * self.den))
    }
}
impl PartialOrd for Rational {
    fn partial_cmp(&self, o: &Rational) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Sum for Rational {
    fn sum<I: Iterator<Item = Rational>>(iter: I) -> Rational {
        iter.fold(Rational::zero(), |a, b| a + b)
    }
}
impl<'a> Product<&'a Rational> for Rational {
    fn product<I: Iterator<Item = &'a Rational>>(iter: I) -> Rational {
        iter.fold(Rational::one(), |a, b| a * *b)
    }
}
impl From<i64> for Rational {
    fn from(n: i64) -> Rational {
        Rational::new(n, 1)
    }
}

trait Num: Copy + PartialEq + fmt::Display + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> {
    fn zero() -> Self;
    fn one() -> Self;
    fn from_i64(n: i64) -> Self;
}

impl Num for i64 {
    fn zero() -> i64 { 0 }
    fn one() -> i64 { 1 }
    fn from_i64(n: i64) -> i64 {
        n
    }
}
impl Num for f64 {
    fn zero() -> f64 { 0.0 }
    fn one() -> f64 { 1.0 }
    fn from_i64(n: i64) -> f64 {
        n as f64
    }
}
impl Num for Rational {
    fn zero() -> Rational { Rational { num: 0, den: 1 } }
    fn one() -> Rational { Rational { num: 1, den: 1 } }
    fn from_i64(n: i64) -> Rational {
        n.into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Vec2<T> {
    x: T,
    y: T,
}

impl<T: Num> Add for Vec2<T> {
    type Output = Vec2<T>;
    fn add(self, o: Self) -> Self {
        Vec2 { x: self.x + o.x, y: self.y + o.y }
    }
}
impl<T: Num> Mul<T> for Vec2<T> {
    type Output = Vec2<T>;
    fn mul(self, k: T) -> Self {
        Vec2 { x: self.x * k, y: self.y * k }
    }
}
impl<T: Num> Vec2<T> {
    fn dot(self, o: Self) -> T {
        self.x * o.x + self.y * o.y
    }
    fn cross(self, o: Self) -> T {
        self.x * o.y - self.y * o.x
    }
}
impl<T: fmt::Display> fmt::Display for Vec2<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Matrix<T> {
    n: usize,
    cells: Vec<T>,
}

impl<T: Num> Matrix<T> {
    fn identity(n: usize) -> Self {
        let mut m = Matrix { n, cells: vec![T::zero(); n * n] };
        for i in 0..n {
            m[(i, i)] = T::one();
        }
        m
    }
    fn from_rows(rows: &[Vec<i64>]) -> Self {
        let n = rows.len();
        Matrix { n, cells: rows.iter().flat_map(|r| r.iter().map(|&v| T::from_i64(v))).collect() }
    }
    fn pow(&self, mut e: u32) -> Self {
        let mut base = self.clone();
        let mut acc = Matrix::identity(self.n);
        while e > 0 {
            if e & 1 == 1 {
                acc = Mul::mul(&acc, &base);
            }
            base = Mul::mul(&base, &base);
            e >>= 1;
        }
        acc
    }
    fn trace(&self) -> T {
        (0..self.n).fold(T::zero(), |a, i| a + self[(i, i)])
    }
}

impl<T> Index<(usize, usize)> for Matrix<T> {
    type Output = T;
    fn index(&self, rc: (usize, usize)) -> &T {
        let (r, c) = rc;
        &self.cells[r * self.n + c]
    }
}
impl<T> IndexMut<(usize, usize)> for Matrix<T> {
    fn index_mut(&mut self, rc: (usize, usize)) -> &mut T {
        let (r, c) = rc;
        &mut self.cells[r * self.n + c]
    }
}
impl<'a, T: Num> Mul for &'a Matrix<T> {
    type Output = Matrix<T>;
    fn mul(self, o: &'a Matrix<T>) -> Matrix<T> {
        let n = self.n;
        let mut out = Matrix { n, cells: vec![T::zero(); n * n] };
        for i in 0..n {
            for j in 0..n {
                let mut s = T::zero();
                for k in 0..n {
                    s = s + self[(i, k)] * o[(k, j)];
                }
                out[(i, j)] = s;
            }
        }
        out
    }
}
impl<T: fmt::Display> fmt::Display for Matrix<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for r in 0..self.n {
            let row: Vec<String> = (0..self.n).map(|c| format!(" {:>9}", self.cells[r * self.n + c].to_string())).collect();
            writeln!(f, "[{}]", join(&row, ""))?;
        }
        Ok(())
    }
}

/// Coefficients, lowest degree first.
#[derive(Debug, Clone)]
struct Poly<T>(Vec<T>);

impl<T: Num> Poly<T> {
    fn eval(&self, x: T) -> T {
        self.0.iter().rev().fold(T::zero(), |acc, &c| acc * x + c)
    }
    fn derivative(&self) -> Poly<T> {
        Poly(self.0.iter().enumerate().skip(1).map(|(i, &c)| c * T::from_i64(i as i64)).collect())
    }
}

impl<T: Num> fmt::Display for Poly<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let terms: Vec<String> = self
            .0
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, c)| **c != T::zero())
            .map(|(i, c)| match i {
                0 => format!("{}", c),
                1 => format!("{}x", c),
                _ => format!("{}x^{}", c, i),
            })
            .collect();
        if terms.is_empty() {
            write!(f, "0")
        } else {
            write!(f, "{}", join(&terms, " + "))
        }
    }
}

trait Shape {
    fn name(&self) -> String;
    fn area(&self) -> f64;
    fn perimeter(&self) -> f64;
    fn describe(&self) -> String {
        format!("{} with area {:.3} and perimeter {:.3}", self.name(), self.area(), self.perimeter())
    }
    fn is_bigger_than<S: Shape>(&self, other: &S) -> bool
    where
        Self: Sized,
    {
        self.area() > other.area()
    }
}

struct Rect {
    w: f64,
    h: f64,
}
struct Triangle {
    a: Vec2<f64>,
    b: Vec2<f64>,
    c: Vec2<f64>,
}

impl Shape for Rect {
    fn name(&self) -> String {
        if self.w == self.h { "square".into() } else { format!("{}x{} rect", self.w, self.h) }
    }
    fn area(&self) -> f64 {
        self.w * self.h
    }
    fn perimeter(&self) -> f64 {
        2.0 * (self.w + self.h)
    }
}

impl Shape for Triangle {
    fn name(&self) -> String {
        "triangle".to_string()
    }
    fn area(&self) -> f64 {
        let ab = Vec2 { x: self.b.x - self.a.x, y: self.b.y - self.a.y };
        let ac = Vec2 { x: self.c.x - self.a.x, y: self.c.y - self.a.y };
        ab.cross(ac).abs() / 2.0
    }
    fn perimeter(&self) -> f64 {
        // Manhattan lengths, to stay away from sqrt.
        let d = |p: Vec2<f64>, q: Vec2<f64>| (p.x - q.x).abs() + (p.y - q.y).abs();
        d(self.a, self.b) + d(self.b, self.c) + d(self.c, self.a)
    }
}

fn largest<'a, S: Shape>(shapes: &'a [S]) -> Option<&'a S> {
    shapes.iter().fold(None, |best: Option<&'a S>, s| match best { Some(b) if b.area() >= s.area() => Some(b), _ => Some(s) })
}

fn sum_all<T: Num>(xs: &[T]) -> T {
    xs.iter().fold(T::zero(), |a, &b| a + b)
}

fn main() {
    let parsed: Vec<Rational> = "1/2 -3/4 6/8 5 2/-6".split(' ').map(|s| s.parse().unwrap()).collect();
    let shown: Vec<String> = parsed.iter().map(|r| r.to_string()).collect();
    println!("parsed {}", join(&shown, ", "));
    let total: Rational = parsed.iter().copied().sum();
    let prod: Rational = parsed.iter().product();
    let mut sorted = parsed.clone();
    sorted.sort();
    println!("sum {} product {} min {} max {}", total, prod, sorted[0], sorted.last().unwrap());
    let mut acc = Rational::zero();
    for k in 1..=10 {
        acc += Rational::new(1, k * (k + 1));
    }
    println!("telescoping sum = {}, 1/3 - 1/2 = {}, (2/3)/(4/9) = {}", acc, Rational::new(1, 3) - Rational::new(1, 2), Rational::new(2, 3) / Rational::new(4, 9));
    for bad in ["1/0", "x/2", "3/"] {
        println!("{:?}", bad.parse::<Rational>());
    }

    let v = Vec2 { x: 3i64, y: 4 };
    let w = Vec2 { x: Rational::new(1, 2), y: Rational::new(-1, 3) };
    println!("{} + {} = {}, *2 = {}, dot {}, cross {}", v, v, v + v, v * 2, v.dot(v), v.cross(Vec2 { x: 1, y: 0 }));
    println!("{} * 3/2 = {}, dot {}", w, w * Rational::new(3, 2), w.dot(w));

    let fib: Matrix<i64> = Matrix::from_rows(&[vec![1, 1], vec![1, 0]]);
    let f40 = fib.pow(40);
    println!("fib^40:\n{}fib(40) = {}, trace {}", f40, f40[(0, 1)], f40.trace());
    let hilbert = Matrix { n: 3, cells: (0..9).map(|i| Rational::new(1, (i / 3 + i % 3 + 1) as i64)).collect() };
    print!("hilbert^2:\n{}", &hilbert * &hilbert);
    let rot: Matrix<f64> = Matrix::from_rows(&[vec![0, -1], vec![1, 0]]);
    println!("rot^4 == I: {}, rot^2 trace {}", rot.pow(4) == Matrix::identity(2), rot.pow(2).trace());

    let p = Poly(vec![-6i64, 11, -6, 1]); // (x-1)(x-2)(x-3)
    let roots: Vec<i64> = (-5..6).filter(|&x| p.eval(x) == 0).collect();
    println!("p = {}, p' = {}, p'' = {}, roots {:?}", p, p.derivative(), p.derivative().derivative(), roots);
    let q = Poly(vec![Rational::new(1, 2), Rational::zero(), Rational::new(-3, 4)]);
    println!("q = {}, q(2/3) = {}, q' = {}", q, q.eval(Rational::new(2, 3)), q.derivative());
    println!("sums: {} {} {}", sum_all(&[1i64, 2, 3]), sum_all(&[0.5f64, 0.25]), sum_all(&parsed));

    let rects = [Rect { w: 2.0, h: 3.0 }, Rect { w: 2.5, h: 2.5 }, Rect { w: 1.0, h: 5.5 }];
    let tri = Triangle { a: Vec2 { x: 0.0, y: 0.0 }, b: Vec2 { x: 4.0, y: 0.0 }, c: Vec2 { x: 1.0, y: 3.0 } };
    for r in &rects {
        println!("{}", r.describe());
    }
    println!("{}", tri.describe());
    if let Some(big) = largest(&rects) {
        println!("largest rect: {}; bigger than the triangle: {}", big.name(), big.is_bigger_than(&tri));
    }
}
fn join(v: &[String], sep: &str) -> String { let mut o = String::new(); for (i, s) in v.iter().enumerate() { if i > 0 { o.push_str(sep); } o.push_str(s); } o }
