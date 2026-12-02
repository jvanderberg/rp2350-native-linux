//! `std::time` (G141): `Duration` as core 1.97's, `{secs: u64, nanos:
//! u32}` with `nanos < 1_000_000_000`. Not here: `Instant` and `SystemTime`
//! (docs/rsc-coverage.md row 36, by design), the u128 forms (`as_millis`,
//! `as_micros`, `as_nanos`, `from_nanos_u128`: G142), and the float
//! conversions into a Duration (`from_secs_f64` and the rest, `mul_f64`,
//! `div_f64`, `try_from_secs_*`: core's exact rounding, not yet).
//! `as_secs_f64`, `as_secs_f32` and `div_duration_f64`/`_f32` are here.
//! The panics are core's messages; core's ops aren't #[track_caller]
//! (but Div's), so a panic in one reports std-lite's location, as README's
//! Known differences say.

use super::clone::Clone;
use super::default::Default;
use super::hash::{Hash, Hasher};
use super::iter::{Iterator, Sum};
use super::num::IntExt;
use super::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Sub, SubAssign};
use super::option::Option::{self, None, Some};

const NANOS_PER_SEC: u32 = 1_000_000_000;
const NANOS_PER_MILLI: u32 = 1_000_000;
const NANOS_PER_MICRO: u32 = 1_000;
const MILLIS_PER_SEC: u64 = 1_000;
const MICROS_PER_SEC: u64 = 1_000_000;
const SECS_PER_MINUTE: u64 = 60;
const MINS_PER_HOUR: u64 = 60;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Duration {
    secs: u64,
    nanos: u32,
}

impl Duration {
    pub const ZERO: Duration = Duration { secs: 0, nanos: 0 };
    pub const MAX: Duration = Duration { secs: 0xFFFF_FFFF_FFFF_FFFF, nanos: 999_999_999 };

    /// core's: whole seconds of `nanos` carried into `secs`.
    pub fn new(secs: u64, nanos: u32) -> Duration {
        if nanos < NANOS_PER_SEC {
            return Duration { secs, nanos };
        }
        let secs = match IntExt::checked_add(secs, (nanos / NANOS_PER_SEC) as u64) {
            Some(s) => s,
            None => panic!("overflow in Duration::new"),
        };
        Duration { secs, nanos: nanos % NANOS_PER_SEC }
    }

    pub fn from_secs(secs: u64) -> Duration {
        Duration { secs, nanos: 0 }
    }

    pub fn from_millis(millis: u64) -> Duration {
        Duration { secs: millis / MILLIS_PER_SEC, nanos: (millis % MILLIS_PER_SEC) as u32 * NANOS_PER_MILLI }
    }

    pub fn from_micros(micros: u64) -> Duration {
        Duration { secs: micros / MICROS_PER_SEC, nanos: (micros % MICROS_PER_SEC) as u32 * NANOS_PER_MICRO }
    }

    pub fn from_nanos(nanos: u64) -> Duration {
        let per = NANOS_PER_SEC as u64;
        Duration { secs: nanos / per, nanos: (nanos % per) as u32 }
    }

    /// 1.91's duration_constructors_lite.
    pub fn from_mins(mins: u64) -> Duration {
        if mins > 0xFFFF_FFFF_FFFF_FFFF / SECS_PER_MINUTE {
            panic!("overflow in Duration::from_mins");
        }
        Duration::from_secs(mins * SECS_PER_MINUTE)
    }

    pub fn from_hours(hours: u64) -> Duration {
        if hours > 0xFFFF_FFFF_FFFF_FFFF / (SECS_PER_MINUTE * MINS_PER_HOUR) {
            panic!("overflow in Duration::from_hours");
        }
        Duration::from_secs(hours * MINS_PER_HOUR * SECS_PER_MINUTE)
    }

    pub fn is_zero(&self) -> bool {
        self.secs == 0 && self.nanos == 0
    }

    pub fn as_secs(&self) -> u64 {
        self.secs
    }

    pub fn subsec_millis(&self) -> u32 {
        self.nanos / NANOS_PER_MILLI
    }

    pub fn subsec_micros(&self) -> u32 {
        self.nanos / NANOS_PER_MICRO
    }

    pub fn subsec_nanos(&self) -> u32 {
        self.nanos
    }

    pub fn as_secs_f64(&self) -> f64 {
        (self.secs as f64) + (self.nanos as f64) / (NANOS_PER_SEC as f64)
    }

    pub fn as_secs_f32(&self) -> f32 {
        (self.secs as f32) + (self.nanos as f32) / (NANOS_PER_SEC as f32)
    }

    /// core 1.80's div_duration: both as f64 seconds, divided.
    pub fn div_duration_f64(self, rhs: Duration) -> f64 {
        let per = NANOS_PER_SEC as f64;
        let a = (self.secs as f64) * per + (self.nanos as f64);
        let b = (rhs.secs as f64) * per + (rhs.nanos as f64);
        a / b
    }

    pub fn div_duration_f32(self, rhs: Duration) -> f32 {
        let per = NANOS_PER_SEC as f32;
        let a = (self.secs as f32) * per + (self.nanos as f32);
        let b = (rhs.secs as f32) * per + (rhs.nanos as f32);
        a / b
    }

    pub fn checked_add(self, rhs: Duration) -> Option<Duration> {
        let mut secs = match IntExt::checked_add(self.secs, rhs.secs) {
            Some(s) => s,
            None => return None,
        };
        let mut nanos = self.nanos + rhs.nanos;
        if nanos >= NANOS_PER_SEC {
            nanos -= NANOS_PER_SEC;
            secs = match IntExt::checked_add(secs, 1) {
                Some(s) => s,
                None => return None,
            };
        }
        Some(Duration { secs, nanos })
    }

    pub fn checked_sub(self, rhs: Duration) -> Option<Duration> {
        let mut secs = match IntExt::checked_sub(self.secs, rhs.secs) {
            Some(s) => s,
            None => return None,
        };
        let nanos = if self.nanos >= rhs.nanos {
            self.nanos - rhs.nanos
        } else {
            secs = match IntExt::checked_sub(secs, 1) {
                Some(s) => s,
                None => return None,
            };
            self.nanos + NANOS_PER_SEC - rhs.nanos
        };
        Some(Duration { secs, nanos })
    }

    /// core's: the nanoseconds multiplied as u64, which can't overflow.
    pub fn checked_mul(self, rhs: u32) -> Option<Duration> {
        let per = NANOS_PER_SEC as u64;
        let total_nanos = self.nanos as u64 * rhs as u64;
        let extra_secs = total_nanos / per;
        let nanos = (total_nanos % per) as u32;
        match IntExt::checked_mul(self.secs, rhs as u64) {
            Some(s) => match IntExt::checked_add(s, extra_secs) {
                Some(secs) => Some(Duration { secs, nanos }),
                None => None,
            },
            None => None,
        }
    }

    pub fn checked_div(self, rhs: u32) -> Option<Duration> {
        if rhs == 0 {
            return None;
        }
        let (secs, extra_secs) = (self.secs / (rhs as u64), self.secs % (rhs as u64));
        let (nanos, extra_nanos) = (self.nanos / rhs, self.nanos % rhs);
        let nanos = nanos + ((extra_secs * (NANOS_PER_SEC as u64) + extra_nanos as u64) / (rhs as u64)) as u32;
        Some(Duration { secs, nanos })
    }

    pub fn saturating_add(self, rhs: Duration) -> Duration {
        match self.checked_add(rhs) {
            Some(d) => d,
            None => Duration::MAX,
        }
    }

    pub fn saturating_sub(self, rhs: Duration) -> Duration {
        match self.checked_sub(rhs) {
            Some(d) => d,
            None => Duration::ZERO,
        }
    }

    pub fn saturating_mul(self, rhs: u32) -> Duration {
        match self.checked_mul(rhs) {
            Some(d) => d,
            None => Duration::MAX,
        }
    }

    /// 1.81's: the difference, whichever is larger.
    pub fn abs_diff(self, other: Duration) -> Duration {
        match self.checked_sub(other) {
            Some(d) => d,
            None => match other.checked_sub(self) {
                Some(d) => d,
                None => panic!("called `Option::unwrap()` on a `None` value"),
            },
        }
    }
}

impl Default for Duration {
    fn default() -> Duration {
        Duration::ZERO
    }
}

/// core's derive: by secs, then nanos. In a module of its own, as
/// rc.rs's: `Option` here is the prelude's, the one PartialOrd names
/// (core's in the host build).
mod ord {
    use super::super::cmp::{Ord, Ordering, PartialOrd};
    use super::Duration;

    impl PartialOrd for Duration {
        fn partial_cmp(&self, other: &Duration) -> Option<Ordering> {
            Some(Ord::cmp(self, other))
        }
    }

    impl Ord for Duration {
        fn cmp(&self, other: &Duration) -> Ordering {
            match Ord::cmp(&self.secs, &other.secs) {
                Ordering::Equal => Ord::cmp(&self.nanos, &other.nanos),
                o => o,
            }
        }
    }
}

/// core's derive: secs, then nanos (a u32: core's Nanoseconds is one).
impl Hash for Duration {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.secs.hash(state);
        self.nanos.hash(state);
    }
}

impl Add for Duration {
    type Output = Duration;
    fn add(self, rhs: Duration) -> Duration {
        match self.checked_add(rhs) {
            Some(d) => d,
            None => panic!("overflow when adding durations"),
        }
    }
}

impl AddAssign for Duration {
    fn add_assign(&mut self, rhs: Duration) {
        *self = *self + rhs;
    }
}

impl Sub for Duration {
    type Output = Duration;
    fn sub(self, rhs: Duration) -> Duration {
        match self.checked_sub(rhs) {
            Some(d) => d,
            None => panic!("overflow when subtracting durations"),
        }
    }
}

impl SubAssign for Duration {
    fn sub_assign(&mut self, rhs: Duration) {
        *self = *self - rhs;
    }
}

impl Mul<u32> for Duration {
    type Output = Duration;
    fn mul(self, rhs: u32) -> Duration {
        match self.checked_mul(rhs) {
            Some(d) => d,
            None => panic!("overflow when multiplying duration by scalar"),
        }
    }
}

impl Mul<Duration> for u32 {
    type Output = Duration;
    fn mul(self, rhs: Duration) -> Duration {
        rhs * self
    }
}

impl MulAssign<u32> for Duration {
    fn mul_assign(&mut self, rhs: u32) {
        *self = *self * rhs;
    }
}

impl Div<u32> for Duration {
    type Output = Duration;
    #[track_caller]
    fn div(self, rhs: u32) -> Duration {
        match self.checked_div(rhs) {
            Some(d) => d,
            None => panic!("divide by zero error when dividing duration by scalar"),
        }
    }
}

impl DivAssign<u32> for Duration {
    #[track_caller]
    fn div_assign(&mut self, rhs: u32) {
        *self = *self / rhs;
    }
}

/// core's sum_durations: whole seconds as they come, the nanoseconds in a
/// u64 carried into the seconds only when it would overflow.
fn sum_of<I: Iterator<Item = Duration>>(iter: I) -> Duration {
    let per = NANOS_PER_SEC as u64;
    let mut total_secs: u64 = 0;
    let mut total_nanos: u64 = 0;
    let mut iter = iter;
    loop {
        let entry = match iter.next() {
            Some(e) => e,
            None => break,
        };
        total_secs = match IntExt::checked_add(total_secs, entry.secs) {
            Some(s) => s,
            None => panic!("overflow in iter::sum over durations"),
        };
        total_nanos = match IntExt::checked_add(total_nanos, entry.nanos as u64) {
            Some(n) => n,
            None => {
                total_secs = match IntExt::checked_add(total_secs, total_nanos / per) {
                    Some(s) => s,
                    None => panic!("overflow in iter::sum over durations"),
                };
                (total_nanos % per) + entry.nanos as u64
            }
        };
    }
    total_secs = match IntExt::checked_add(total_secs, total_nanos / per) {
        Some(s) => s,
        None => panic!("overflow in iter::sum over durations"),
    };
    Duration::new(total_secs, (total_nanos % per) as u32)
}

/// `&Duration` items as Durations (iter.rs's Copied is its own).
struct ByValue<I> {
    it: I,
}

impl<'a, I: Iterator<Item = &'a Duration>> Iterator for ByValue<I> {
    type Item = Duration;
    fn next(&mut self) -> Option<Duration> {
        match self.it.next() {
            Some(d) => Some(*d),
            None => None,
        }
    }
}

impl Sum for Duration {
    fn sum<I: Iterator<Item = Duration>>(iter: I) -> Duration {
        sum_of(iter)
    }
}

impl<'a> Sum<&'a Duration> for Duration {
    fn sum<I: Iterator<Item = &'a Duration>>(iter: I) -> Duration {
        sum_of(ByValue { it: iter })
    }
}

/// In a module of its own, as rc.rs's ord: `Option` here is the
/// prelude's, the one Formatter's accessors return (core's in the host
/// build).
mod debug {
    use super::super::fmt;
    use super::super::string::String;
    use super::{Duration, NANOS_PER_MICRO, NANOS_PER_MILLI, NANOS_PER_SEC};

    /// core's Debug: the largest unit of s, ms, µs and ns with a nonzero
    /// integer part (0ns for zero), as a decimal (trailing zeros dropped, or
    /// `precision` digits rounded half to even), `+` with sign_plus, padded to
    /// `width` with `fill` (left by default).
    impl fmt::Debug for Duration {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let prefix = if f.sign_plus() { "+" } else { "" };
            let n = self.nanos;
            if self.secs > 0 {
                fmt_decimal(f, self.secs, n, NANOS_PER_SEC / 10, prefix, "s")
            } else if n >= NANOS_PER_MILLI {
                fmt_decimal(f, (n / NANOS_PER_MILLI) as u64, n % NANOS_PER_MILLI, NANOS_PER_MILLI / 10, prefix, "ms")
            } else if n >= NANOS_PER_MICRO {
                fmt_decimal(f, (n / NANOS_PER_MICRO) as u64, n % NANOS_PER_MICRO, NANOS_PER_MICRO / 10, prefix, "µs")
            } else {
                fmt_decimal(f, n as u64, 0, 1, prefix, "ns")
            }
        }
    }

    /// core's fmt_decimal: `integer_part` and `frac / (divisor * 10)`. The
    /// text is built first, then written with core's padding (Formatter's
    /// `padding`, a u16 count), not through `pad`.
    fn fmt_decimal(f: &mut fmt::Formatter<'_>, integer_part: u64, frac: u32, divisor: u32, prefix: &str, postfix: &str) -> fmt::Result {
        let mut frac = frac;
        let mut divisor = divisor;
        let prec = f.precision();
        let max = match prec {
            Some(p) => p,
            None => 9,
        };
        let mut buf = [b'0'; 9];
        let mut pos = 0;
        while frac > 0 && pos < max {
            buf[pos] = b'0' + (frac / divisor) as u8;
            frac %= divisor;
            divisor /= 10;
            pos += 1;
        }
        // Rounding: up when the rest is over half; at exactly half, only when
        // the last digit kept is odd (ties to even). `over`: the integer
        // part is u64::MAX + 1 (core's None).
        let mut int = integer_part;
        let mut over = false;
        if frac > 0 && frac >= divisor * 5 {
            let tie = frac == divisor * 5;
            let odd = if pos > 0 { (buf[pos - 1] - b'0') % 2 == 1 } else { integer_part % 2 == 1 };
            if !tie || odd {
                let mut i = pos;
                let mut carry = true;
                while carry && i > 0 {
                    i -= 1;
                    if buf[i] < b'9' {
                        buf[i] += 1;
                        carry = false;
                    } else {
                        buf[i] = b'0';
                    }
                }
                if carry {
                    if integer_part == 0xFFFF_FFFF_FFFF_FFFF {
                        over = true;
                    } else {
                        int = integer_part + 1;
                    }
                }
            }
        }
        let end = match prec {
            Some(p) => {
                if p < 9 {
                    p
                } else {
                    9
                }
            }
            None => pos,
        };
        let mut s = String::new();
        s.push_str(prefix);
        if over {
            s.push_str("18446744073709551616");
        } else {
            s.push_str(&format!("{}", int));
        }
        if end > 0 {
            s.push('.');
            for k in 0..end {
                s.push(buf[k] as char);
            }
            // a precision over 9: zeros
            let w = match prec {
                Some(p) => p,
                None => pos,
            };
            for _ in end..w {
                s.push('0');
            }
        }
        s.push_str(postfix);
        let width = match f.width() {
            Some(w) => w,
            None => return f.write_str(&s),
        };
        let len = s.chars().count();
        if width <= len {
            return f.write_str(&s);
        }
        let pad = (width - len) as u16 as usize;
        let left = match f.align() {
            Some(fmt::Alignment::Right) => pad,
            Some(fmt::Alignment::Center) => pad / 2,
            _ => 0,
        };
        let fill = f.fill();
        let mut out = String::new();
        for _ in 0..left {
            out.push(fill);
        }
        out.push_str(&s);
        for _ in left..pad {
            out.push(fill);
        }
        f.write_str(&out)
    }
}
