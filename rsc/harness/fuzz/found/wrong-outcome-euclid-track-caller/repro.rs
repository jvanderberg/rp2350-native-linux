// wrong-outcome (std): div_euclid and rem_euclid panic at std-lite's own location
// (std/num.rs's check_div: 291:1, 293:1, 297:1), where rustc's are #[track_caller] and
// report the caller's (line 9 here: 9:25). The same for a zero divisor of either and for
// MIN by -1. checked_div(0).unwrap() and plain `/` and `%` agree.
#[inline(never)]
fn id<T>(x: T) -> T { x }
fn main() {
    let a: i32 = id(0);
    println!("{}", 7i32.rem_euclid(a));
}
