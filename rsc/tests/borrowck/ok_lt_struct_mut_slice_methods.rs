//@ milestone: M3
//@ expect: accept
// A struct holding `&'a mut [i32]`, used through methods; the array is
// usable again once the struct is done.
struct Buf<'a> {
    data: &'a mut [i32],
    len: usize,
}

impl<'a> Buf<'a> {
    fn push(&mut self, v: i32) {
        if self.len < self.data.len() {
            self.data[self.len] = v;
            self.len += 1;
        }
    }

    fn sum(&self) -> i32 {
        let mut s = 0;
        for i in 0..self.len {
            s += self.data[i];
        }
        s
    }
}

fn main() {
    let mut arr = [0; 4];
    let mut b = Buf { data: &mut arr, len: 0 };
    b.push(3);
    b.push(4);
    let s = b.sum();
    arr[3] = s;
    println!("{} {}", arr[0], arr[3]);
}
