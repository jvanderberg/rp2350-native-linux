// Host-only (std-tests/host style): G144's ToOwned and Cow, std-lite's
// against alloc's. One scenario is written once (a macro) and expanded
// over each crate's Cow, String and Vec; the transcripts must match,
// capacities included.
macro_rules! scenario {
    ($m:ident, $cow:ident, $string:ty, $vec:ty, $to_owned:path) => {
        mod $m {
            use super::*;
            pub fn run() -> std::string::String {
                let mut log = std::vec::Vec::<std::string::String>::new();
                fn esc(s: &str) -> $cow<'_, str> {
                    if s.contains('\t') {
                        let mut o = <$string>::new();
                        for c in s.chars() {
                            if c == '\t' { o.push_str("\\t") } else { o.push(c) }
                        }
                        $cow::Owned(o)
                    } else {
                        $cow::Borrowed(s)
                    }
                }
                let a = esc("tab\there");
                let b = esc("plain");
                log.push(std::format!("{} {:?} | {} {:?} | {} {}", &*a, &*a, &*b, &*b, matches!(a, $cow::Borrowed(_)), matches!(b, $cow::Borrowed(_))));
                log.push(std::format!("{} {}", std::format!("{}", a), std::format!("{:?}|{:>8}|", b, b)));
                log.push(std::format!("eq {} {} {} {} {}", a == b, b == *"plain", b == "plain", b == <$string>::from("plain"), *"plain" == b));
                log.push(std::format!("ord {:?} {:?} {}", a.partial_cmp(&b), b.cmp(&b.clone()), a < b));
                let mut c = b.clone();
                log.push(std::format!("clone borrowed {}", matches!(c, $cow::Borrowed(_))));
                c.to_mut().push_str("!!");
                log.push(std::format!("to_mut {} owned {} cap {}", &*c, matches!(c, $cow::Owned(_)), match &c { $cow::Owned(o) => o.capacity(), _ => 0 }));
                let mut s: $cow<'_, str> = $cow::Borrowed("");
                s += "first";
                log.push(std::format!("+= on empty: {} borrowed {}", &*s, matches!(s, $cow::Borrowed(_))));
                s += "";
                s += ", second";
                log.push(std::format!("{} owned {} cap {} len {}", &*s, matches!(s, $cow::Owned(_)), match &s { $cow::Owned(o) => o.capacity(), _ => 0 }, s.len()));
                let t = s.clone() + " third" + $cow::Borrowed(" fourth");
                log.push(std::format!("{} cap {}", &*t, match &t { $cow::Owned(o) => o.capacity(), _ => 0 }));
                let owned: $string = t.into_owned();
                log.push(std::format!("into_owned {} {}", owned.len(), owned.as_str()));
                let from1: $cow<'_, str> = $cow::from("lit");
                let base = <$string>::from("own");
                let from2: $cow<'_, str> = $cow::from(&base);
                let from3: $cow<'_, str> = $cow::from(<$string>::from("moved"));
                log.push(std::format!("from {} {} {} {} {} {}", &*from1, matches!(from1, $cow::Borrowed(_)), &*from2, matches!(from2, $cow::Borrowed(_)), &*from3, matches!(from3, $cow::Owned(_))));
                let back: $string = <$string>::from(from3);
                log.push(std::format!("String::from {}", back.as_str()));
                let d: $cow<'_, str> = Default::default();
                log.push(std::format!("default {:?} owned {}", &*d, matches!(d, $cow::Owned(_))));
                // slices
                let arr = [3u8, 1, 2];
                let mut v: $cow<'_, [u8]> = $cow::Borrowed(&arr[..]);
                log.push(std::format!("slice {:?} {} {}", &*v, v.len(), v[1]));
                v.to_mut().push(9);
                log.push(std::format!("after push {:?} owned {}", &*v, matches!(v, $cow::Owned(_))));
                let vv: $vec = v.into_owned();
                log.push(std::format!("vec {:?}", vv.as_slice()));
                // ToOwned on its own
                let n: i32 = $to_owned(&5i32);
                let st: $string = $to_owned("str");
                let sl: $vec = $to_owned(&[7u8, 8][..]);
                log.push(std::format!("to_owned {} {} {:?}", n, st.as_str(), sl.as_slice()));
                let mut target = <$string>::from("xxxxxxxxxxxxxxxx");
                super::clone_into_str("abc", &mut target);
                log.push(std::format!("clone_into {}", target.as_str()));
                log.join("\n")
            }
        }
    };
}

scenario!(alloc_side, StdCow, std::string::String, std::vec::Vec<u8>, std::borrow::ToOwned::to_owned);
scenario!(lite_side, LiteCow, stdlite::string::String, stdlite::vec::Vec<u8>, stdlite::borrow::ToOwned::to_owned);
use std::borrow::Cow as StdCow;
use stdlite::borrow::Cow as LiteCow;

trait CloneIntoStr<T> {
    fn go(s: &str, t: &mut T);
}
fn clone_into_str<T>(s: &str, t: &mut T)
where
    (): CloneIntoStr<T>,
{
    <() as CloneIntoStr<T>>::go(s, t)
}
impl CloneIntoStr<std::string::String> for () {
    fn go(s: &str, t: &mut std::string::String) {
        std::borrow::ToOwned::clone_into(s, t)
    }
}
impl CloneIntoStr<stdlite::string::String> for () {
    fn go(s: &str, t: &mut stdlite::string::String) {
        stdlite::borrow::ToOwned::clone_into(s, t)
    }
}

fn main() {
    let a = alloc_side::run();
    let l = lite_side::run();
    for (x, y) in a.lines().zip(l.lines()) {
        if x != y {
            println!("alloc: {}\nlite:  {}", x, y);
        }
    }
    assert_eq!(a.lines().count(), l.lines().count());
    println!("{}", if a == l { "cow_check: all lines agree" } else { "cow_check: DIFFERENT" });
    println!("{}", a);
}
