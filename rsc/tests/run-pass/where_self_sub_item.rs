//@ milestone: M6
// G189: a method's `where Self: Sub` (Sub: Base): Sub's Item, through its
// supertrait, is the trait's own Self::Item (Iterator::rposition's
// `Self: ExactSizeIterator + DoubleEndedIterator`)
trait Base {
    type Item;
    fn get(&mut self) -> Option<Self::Item>;
    fn first_where<P: FnMut(Self::Item) -> bool>(&mut self, mut p: P) -> bool
    where
        Self: Sized + Sub,
    {
        match self.get_back() {
            Some(x) => p(x),
            None => false,
        }
    }
    fn both(&mut self) -> Option<(Self::Item, Self::Item)>
    where
        Self: Sub,
    {
        let a = self.get()?;
        let b = self.get_back()?;
        Some((a, b))
    }
}
trait Sub: Base {
    fn get_back(&mut self) -> Option<Self::Item>;
}
struct S(u8);
impl Base for S {
    type Item = u8;
    fn get(&mut self) -> Option<u8> {
        Some(self.0)
    }
}
impl Sub for S {
    fn get_back(&mut self) -> Option<u8> {
        Some(self.0 + 1)
    }
}
struct W<T>(T);
impl<T: Base> W<T> {
    fn pair(&mut self) -> Option<(T::Item, T::Item)>
    where
        T: Sub,
    {
        let a = self.0.get()?;
        let b = self.0.get_back()?;
        Some((a, b))
    }
}
fn main() {
    println!("{}", S(4).first_where(|x| x == 5));
    println!("{}", S(4).first_where(|x| x == 4));
    println!("{:?}", S(7).both());
    println!("{:?}", W(S(1)).pair());
}
