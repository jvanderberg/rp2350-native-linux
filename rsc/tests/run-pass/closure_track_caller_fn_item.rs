//@ milestone: M6
// G88: a `#[track_caller]` fn item passed as a generic `F: Fn..` and
// called through the Fn traits (`.map(Result::unwrap)`): it gets a
// location (the Fn call's; rustc's is core's Fn impl).
#[track_caller]
fn check(x: i32) -> i32 { if x < 0 { panic!("negative") } x * 2 }
fn apply<F: Fn(i32) -> i32>(f: F, x: i32) -> i32 { f(x) }
fn apply_mut<F: FnMut(i32) -> i32>(mut f: F, x: i32) -> i32 { f(x) }
fn apply_ref<F: Fn(i32) -> i32>(f: &F, x: i32) -> i32 { f(x) }
fn main() {
    println!("{} {} {}", apply(check, 3), apply_mut(check, 4), apply_ref(&check, 5));
    // (`text.lines()` once std-lite has it)
    let ns: Vec<i32> = ["1", "2", "30"].iter().map(|l| l.parse::<i32>()).map(Result::unwrap).collect();
    println!("{:?}", ns);
    let os: Vec<i32> = vec![Some(1), Some(7)].into_iter().map(Option::unwrap).collect();
    println!("{:?}", os);
    let ds: Vec<i32> = vec![1, 2].into_iter().map(check).collect();
    println!("{:?}", ds);
    println!("{}", apply(check, -1));
}
