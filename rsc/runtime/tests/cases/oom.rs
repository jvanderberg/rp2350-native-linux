// Allocation failure: the message, then abort (no stdout flush).
fn main() {
    print!("partial");
    std::alloc::handle_alloc_error(std::alloc::Layout::from_size_align(4294967280, 1).unwrap());
}
