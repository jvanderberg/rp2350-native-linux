//@ milestone: M6
// G32 (L): a default method's `where Self: Tr<Item = (A, B)>` restates
// Self's own trait with its Item known, as std's unzip needs: calls on
// self in the body see `(A, B)`.
trait It {
    type Item;
    fn next(&mut self) -> Option<Self::Item>;
    fn firsts<A, B>(mut self) -> Option<A>
    where
        Self: Sized + It<Item = (A, B)>,
    {
        match self.next() {
            Some((a, _)) => Some(a),
            None => None,
        }
    }
    fn unz<A, B>(mut self) -> (Vec<A>, Vec<B>)
    where
        Self: Sized + It<Item = (A, B)>,
    {
        let mut a = Vec::new();
        let mut b = Vec::new();
        while let Some((x, y)) = self.next() {
            a.push(x);
            b.push(y);
        }
        (a, b)
    }
    fn count_all(mut self) -> usize
    where
        Self: Sized,
    {
        let mut n = 0;
        while self.next().is_some() {
            n += 1;
        }
        n
    }
}

struct P(u32);

impl It for P {
    type Item = (u32, char);
    fn next(&mut self) -> Option<(u32, char)> {
        if self.0 >= 7 {
            return None;
        }
        self.0 += 1;
        Some((self.0, (b'a' + self.0 as u8) as char))
    }
}

fn main() {
    println!("{:?}", P(4).firsts());
    println!("{:?}", P(4).unz());
    println!("{}", P(0).count_all());
}
