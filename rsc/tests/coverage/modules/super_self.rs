//@ rank: 3
//@ item: super:: and self:: paths
//@ src: Book 7.3
mod outer {
    pub fn helper() -> &'static str { "outer helper" }
    pub mod inner {
        pub fn call() -> String {
            format!("{} / {}", super::helper(), self::local())
        }
        fn local() -> &'static str { "local" }
        pub fn root() -> i32 { crate::top() }
    }
}
fn top() -> i32 { 7 }
fn main() {
    println!("{} {}", outer::inner::call(), outer::inner::root());
}
