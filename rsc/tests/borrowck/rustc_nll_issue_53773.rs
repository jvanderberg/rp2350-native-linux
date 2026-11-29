//@ milestone: M5
//@ expect: E0713
// From rustc's tests/ui/nll/issue-53773.rs (rust-lang/rust 8bab26f4f68e, MIT/Apache-2.0),
// with its //@ directives and //~ annotations removed.
struct Archive;
struct ArchiveIterator<'a> {
    x: &'a Archive,
}
struct ArchiveChild<'a> {
    x: &'a Archive,
}

struct A {
    raw: &'static mut Archive,
}
struct Iter<'a> {
    raw: &'a mut ArchiveIterator<'a>,
}
struct C<'a> {
    raw: &'a mut ArchiveChild<'a>,
}

impl A {
    pub fn iter(&self) -> Iter<'_> {
        panic!()
    }
}
impl Drop for A {
    fn drop(&mut self) {}
}
impl<'a> Drop for C<'a> {
    fn drop(&mut self) {}
}

impl<'a> Iterator for Iter<'a> {
    type Item = C<'a>;
    fn next(&mut self) -> Option<C<'a>> {
        panic!()
    }
}

fn error(archive: &A) {
    let mut members: Vec<&mut ArchiveChild<'_>> = vec![];
    for child in archive.iter() {
        members.push(child.raw);
    }
    members.len();
}

fn main() {}
