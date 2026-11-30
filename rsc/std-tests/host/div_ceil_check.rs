// Host-only (std-tests/host style): G143's div_ceil, next_multiple_of and
// checked_next_multiple_of, std-lite's by path against core's, for every
// unsigned type over edge values; panics compared by message.
use std::panic::{catch_unwind, AssertUnwindSafe};
use stdlite::num::UnsignedExt;

fn msg<T>(r: std::thread::Result<T>) -> Result<T, String> {
    r.map_err(|e| e.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| e.downcast_ref::<String>().cloned()).unwrap_or_default())
}

fn std_opt<T>(o: stdlite::option::Option<T>) -> Option<T> {
    match o {
        stdlite::option::Option::Some(v) => Some(v),
        stdlite::option::Option::None => None,
    }
}

macro_rules! check {
    ($t:ty) => {{
        let vals: [$t; 9] = [0, 1, 2, 3, 7, 8, <$t>::MAX / 2, <$t>::MAX - 1, <$t>::MAX];
        let mut n = 0;
        for &a in &vals {
            for &b in &vals {
                let core = msg(catch_unwind(|| a.div_ceil(b)));
                let lite = msg(catch_unwind(AssertUnwindSafe(|| UnsignedExt::div_ceil(a, b))));
                assert_eq!(core, lite, "{}::div_ceil({}, {})", stringify!($t), a, b);
                let core = msg(catch_unwind(|| a.next_multiple_of(b)));
                let lite = msg(catch_unwind(AssertUnwindSafe(|| UnsignedExt::next_multiple_of(a, b))));
                assert_eq!(core, lite, "{}::next_multiple_of({}, {})", stringify!($t), a, b);
                assert_eq!(a.checked_next_multiple_of(b), std_opt(UnsignedExt::checked_next_multiple_of(a, b)), "{}::checked_next_multiple_of({}, {})", stringify!($t), a, b);
                n += 3;
            }
        }
        println!("{:<5} {} cases agree", stringify!($t), n);
    }};
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    check!(u8);
    check!(u16);
    check!(u32);
    check!(u64);
    check!(usize);
    let _ = std::panic::take_hook();
    println!("panics: {:?} / {:?} / {:?}",
        msg(catch_unwind(|| 1u8.div_ceil(0))).unwrap_err(),
        msg(catch_unwind(|| 1u8.next_multiple_of(0))).unwrap_err(),
        msg(catch_unwind(|| 255u8.next_multiple_of(2))).unwrap_err());
}
