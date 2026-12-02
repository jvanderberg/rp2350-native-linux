//@ milestone: M6
// G242: const fn calls in const and static initializers: user const fns
// (generic, nested, arithmetic), std's (Cell, RefCell, UnsafeCell,
// Vec::new); a const with a call is computed at each use, a static's
// before main (in declaration order), and written through an UnsafeCell
use std::cell::{Cell, RefCell, UnsafeCell};
pub struct At { v: UnsafeCell<u32> }
unsafe impl Sync for At {}
impl At {
    pub const fn new(v: u32) -> At { At { v: UnsafeCell::new(v) } }
    pub fn add(&self, n: u32) -> u32 { unsafe { let p = self.v.get(); let o = *p; *p = o + n; o } }
    pub fn get(&self) -> u32 { unsafe { *self.v.get() } }
}
static COUNT: At = At::new(5);

#[derive(Debug, Clone, Copy, PartialEq)]
struct Dur { secs: u64, nanos: u32 }
impl Dur {
    const fn from_secs(secs: u64) -> Dur { Dur { secs, nanos: 0 } }
    const fn new(secs: u64, nanos: u32) -> Self { Self { secs, nanos } }
}
const TIMEOUT: Dur = Dur::from_secs(5);
const HALF: Dur = Dur::new(0, 500_000_000);

#[derive(Debug)]
struct Pair<A, B> { a: A, b: B }
const fn pair<A, B>(a: A, b: B) -> Pair<A, B> { Pair { a, b } }
const fn swap<A: Copy, B: Copy>(p: (A, B)) -> (B, A) { (p.1, p.0) }
const fn wrap(x: i32) -> Option<(i32, [i32; 2])> { Some((x, [x, -x])) }
const fn kib(n: usize) -> usize { n * 1024 }
const fn twice(n: usize) -> usize { kib(n) + kib(n) }
const BUF: usize = twice(2);
static TABLE: [u8; 4] = [kib(0) as u8; 4];
const P: Pair<u8, Pair<char, &str>> = pair(7, pair('x', "nested"));
const W: Option<(i32, [i32; 2])> = wrap(9);
const LIMITS: [Dur; 2] = [Dur::from_secs(1), Dur::new(2, 3)];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode { Off, Level(u8) }
const fn level(n: u8) -> Mode { Mode::Level(n) }
static MODE: Mode = level(3);

const INIT: Cell<u32> = Cell::new(3);
const RC: RefCell<(u8, char)> = RefCell::new((1, 'r'));
const EMPTY: RefCell<Vec<u8>> = RefCell::new(Vec::new());
pub struct Reg { items: UnsafeCell<Vec<u32>> }
unsafe impl Sync for Reg {}
static REG: Reg = Reg { items: UnsafeCell::new(Vec::new()) };
static FIRST: Dur = Dur::new(1, 2);
static SECOND: Dur = Dur::new(FIRST.secs + 1, 0);

fn main() {
    COUNT.add(2);
    COUNT.add(3);
    println!("{}", COUNT.get());
    println!("{:?} {:?} {}", TIMEOUT, HALF, TIMEOUT == Dur::from_secs(5));
    println!("{:?} {:?}", P, W);
    println!("{:?} {:?} {:?}", LIMITS, MODE, MODE != Mode::Off);
    let c = INIT;
    c.set(c.get() + 1);
    println!("{} {}", c.get(), INIT.get());
    let r = RC;
    r.borrow_mut().0 += 1;
    let fresh = *RC.borrow();
    println!("{:?} {:?}", r.borrow(), fresh);
    let s = swap((1u8, 'z'));
    println!("{:?} {:?}", s, wrap(-2));
    println!("{} {:?}", BUF, TABLE);
    let e = EMPTY;
    e.borrow_mut().push(9);
    let fresh_len = EMPTY.borrow().len();
    println!("{:?} {}", e.borrow(), fresh_len);
    unsafe { (*REG.items.get()).push(4); (*REG.items.get()).push(5); }
    println!("{:?} {:?} {:?}", unsafe { &*REG.items.get() }, FIRST, SECOND);
}
