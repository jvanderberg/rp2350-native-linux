// Host-only: std-lite's Rc, Weak, Cell and RefCell (std/rc.rs, cell.rs)
// against std's, over random runs of clone/drop/downgrade/upgrade/
// make_mut/try_unwrap/get_mut on a pool of handles: the counts, the
// values, and when each value drops. Built and run by ../run.sh.

use std::cell::Cell as CCell;
use stdlite::option::Option as SOption;
use stdlite::result::Result as SResult;

thread_local! {
    /// Each library's drops so far, as a hash of their order.
    static DROPS: [CCell<u64>; 2] = [CCell::new(0), CCell::new(0)];
}

/// A value, and which library's Rc holds it (0 std-lite, 1 std).
#[derive(Clone, Debug, PartialEq)]
struct D(u32, usize);
impl Drop for D {
    fn drop(&mut self) {
        DROPS.with(|d| d[self.1].set(d[self.1].get().wrapping_mul(31).wrapping_add(self.0 as u64 + 1)));
    }
}
fn drops(lib: usize) -> u64 {
    DROPS.with(|d| d[lib].replace(0))
}

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

type SR = stdlite::rc::Rc<D>;
type SW = stdlite::rc::Weak<D>;
type CR = std::rc::Rc<D>;
type CW = std::rc::Weak<D>;

fn main() {
    let mut steps = 0;
    for seed in 0..200u64 {
        let mut r = Rng(seed);
        let mut s: Vec<Option<SR>> = Vec::new();
        let mut c: Vec<Option<CR>> = Vec::new();
        let mut sw: Vec<SW> = Vec::new();
        let mut cw: Vec<CW> = Vec::new();
        let mut next = 0;
        for _ in 0..300 {
            let i = r.below(8) as usize;
            while s.len() <= i {
                s.push(None);
                c.push(None);
            }
            let out = match r.below(9) {
                0 => {
                    next += 1;
                    s[i] = Some(stdlite::rc::Rc::new(D(next, 0)));
                    c[i] = Some(std::rc::Rc::new(D(next, 1)));
                    (String::new(), String::new())
                }
                1 => {
                    let j = r.below(s.len() as u64) as usize;
                    s[i] = s[j].clone();
                    c[i] = c[j].clone();
                    (String::new(), String::new())
                }
                2 => {
                    s[i] = None;
                    c[i] = None;
                    (String::new(), String::new())
                }
                3 => {
                    if let (Some(a), Some(b)) = (&s[i], &c[i]) {
                        sw.push(stdlite::rc::Rc::downgrade(a));
                        cw.push(std::rc::Rc::downgrade(b));
                    }
                    (String::new(), String::new())
                }
                4 if !sw.is_empty() => {
                    let k = r.below(sw.len() as u64) as usize;
                    let a = match sw[k].upgrade() {
                        SOption::Some(x) => Some(x),
                        SOption::None => None,
                    };
                    let b = cw[k].upgrade();
                    let o = (format!("{:?} {} {}", a.as_ref().map(|x| x.0), sw[k].strong_count(), sw[k].weak_count()), format!("{:?} {} {}", b.as_ref().map(|x| x.0), cw[k].strong_count(), cw[k].weak_count()));
                    s[i] = a;
                    c[i] = b;
                    o
                }
                5 if !sw.is_empty() => {
                    let k = r.below(sw.len() as u64) as usize;
                    sw.swap_remove(k);
                    cw.swap_remove(k);
                    (String::new(), String::new())
                }
                6 => match (s[i].take(), c[i].take()) {
                    (Some(a), Some(b)) => {
                        let x = match stdlite::rc::Rc::try_unwrap(a) {
                            SResult::Ok(v) => format!("ok {}", v.0),
                            SResult::Err(a) => {
                                s[i] = Some(a);
                                String::from("err")
                            }
                        };
                        let y = match std::rc::Rc::try_unwrap(b) {
                            Ok(v) => format!("ok {}", v.0),
                            Err(b) => {
                                c[i] = Some(b);
                                String::from("err")
                            }
                        };
                        (x, y)
                    }
                    _ => (String::new(), String::new()),
                },
                7 => match (&mut s[i], &mut c[i]) {
                    (Some(a), Some(b)) => {
                        next += 1;
                        stdlite::rc::Rc::make_mut(a).0 = next;
                        std::rc::Rc::make_mut(b).0 = next;
                        (String::new(), String::new())
                    }
                    _ => (String::new(), String::new()),
                },
                _ => match (&mut s[i], &mut c[i]) {
                    (Some(a), Some(b)) => {
                        let x = match stdlite::rc::Rc::get_mut(a) {
                            SOption::Some(v) => v.0 as i64,
                            SOption::None => -1,
                        };
                        let y = match std::rc::Rc::get_mut(b) {
                            Some(v) => v.0 as i64,
                            None => -1,
                        };
                        (format!("{}", x), format!("{}", y))
                    }
                    _ => (String::new(), String::new()),
                },
            };
            assert_eq!(out.0, out.1, "seed {} step {}", seed, steps);
            assert_eq!(drops(0), drops(1), "the drops at seed {} step {}", seed, steps);
            for k in 0..s.len() {
                let a = s[k].as_ref().map(|x| (x.0, stdlite::rc::Rc::strong_count(x), stdlite::rc::Rc::weak_count(x)));
                let b = c[k].as_ref().map(|x| (x.0, std::rc::Rc::strong_count(x), std::rc::Rc::weak_count(x)));
                assert_eq!(a, b, "seed {} step {} slot {}", seed, steps, k);
            }
            steps += 1;
        }
        // the drops so far happened at the same steps, in the same order
        drop(s);
        drop(c);
        assert_eq!(drops(0), drops(1), "the final drops, seed {}", seed);
        drop(sw);
        drop(cw);
    }
    // RefCell's flag through Ref::clone and nested borrows
    let rc = stdlite::cell::RefCell::new(1);
    {
        let a = rc.borrow();
        let b = stdlite::cell::Ref::clone(&a);
        assert!(rc.try_borrow_mut().is_err());
        drop(a);
        assert!(rc.try_borrow_mut().is_err());
        drop(b);
    }
    assert!(rc.try_borrow_mut().is_ok());
    assert_eq!(stdlite::intrinsics::live_blocks(), 0, "a block leaked");
    println!("rc_check ok ({} steps)", steps);
}
