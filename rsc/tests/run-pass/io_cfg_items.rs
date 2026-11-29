//@ milestone: M6
// G83: `#[cfg(..)]` on items, impl items and statements is evaluated
// for the board's target (linux, arm, 32-bit, unix, debug_assertions):
// `test`, `windows` and unknown names are off; `not`, `any`, `all`.
#[cfg(test)]
fn mode() -> &'static str {
    "test"
}
#[cfg(not(test))]
fn mode() -> &'static str {
    "normal"
}
#[cfg(all(target_os = "linux", target_pointer_width = "32"))]
const OS: &str = "linux32";
#[cfg(not(all(target_os = "linux", target_pointer_width = "32")))]
const OS: &str = "other";
#[cfg(any(windows, target_arch = "x86_64"))]
fn arch() -> u8 {
    64
}
#[cfg(not(any(windows, target_arch = "x86_64")))]
fn arch() -> u8 {
    32
}
struct S;
impl S {
    #[cfg(debug_assertions)]
    fn dbg(&self) -> bool {
        true
    }
    #[cfg(not(debug_assertions))]
    fn dbg(&self) -> bool {
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn t() {
        assert_eq!(mode(), "test");
        undefined_thing();
    }
}
fn main() {
    #[cfg(feature = "verbose")]
    println!("verbose");
    #[cfg(unix)]
    println!("unix");
    #[cfg(windows)]
    let x = 1;
    #[cfg(not(windows))]
    let x = 2;
    println!("{} {} {} {} {}", mode(), OS, arch(), S.dbg(), x);
}
