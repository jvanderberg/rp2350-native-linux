use std::collections::VecDeque;
fn main() {
    let mut q: VecDeque<u8> = VecDeque::new();
    q.push_back(1);
    q.push_front(0);
    println!("{:?}", q.into_iter().collect::<Vec<u8>>());
}
