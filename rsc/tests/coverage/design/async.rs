//@ rank: 3
//@ item: async fn (no executor in std; probed as declared only)
//@ src: Book 17
//@ by-design: async
async fn compute() -> i32 { 42 }
fn main() {
    let _f = compute();
    println!("declared");
}
