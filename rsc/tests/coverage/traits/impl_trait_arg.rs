//@ rank: 2
//@ item: fn notify(item: &impl Summary)
//@ src: Book 10.2
trait Summary { fn summarize(&self) -> String; }
struct A(i32);
impl Summary for A { fn summarize(&self) -> String { format!("A{}", self.0) } }
fn notify(item: &impl Summary) {
    println!("Breaking news! {}", item.summarize());
}
fn total(xs: impl IntoIterator<Item = i32>) -> i32 { xs.into_iter().sum() }
fn main() {
    notify(&A(3));
    println!("{} {}", total(vec![1, 2]), total(0..4));
}
