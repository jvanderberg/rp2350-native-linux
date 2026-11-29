#[derive(Clone, PartialEq)]
struct D1 {
}
struct H0 {
    g0: D1,
    g1: &'static str,
}
impl Clone for H0 {
    fn clone(&self) -> Self {
        H0 { g0: self.g0.clone(), g1: self.g1.clone() }
    }
}
fn main() {
}
