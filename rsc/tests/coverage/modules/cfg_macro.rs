//@ rank: 3
//@ item: cfg!(debug_assertions), #[cfg(...)] on fns
//@ src: RBE 17.3
#[cfg(target_pointer_width = "32")]
fn width() -> u32 { 32 }
#[cfg(target_pointer_width = "64")]
fn width() -> u32 { 64 }
#[cfg(not(target_os = "linux"))]
fn os() -> &'static str { "other" }
#[cfg(target_os = "linux")]
fn os() -> &'static str { "linux" }
fn main() {
    println!("{} {}", width(), os());
    println!("{}", cfg!(debug_assertions) || !cfg!(debug_assertions));
    if cfg!(target_os = "linux") { println!("on linux"); }
}
