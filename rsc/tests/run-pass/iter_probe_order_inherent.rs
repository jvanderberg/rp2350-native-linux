//@ milestone: M6
// G121: in a generic fn, a trait impl for `&mut T` (or `&T`) whose bound
// fails was taken at the receiver's own autoderef step, ahead of the
// inherent method one step on (rustc drops it: its bound fails).
// Std-free; each of the three shapes rsc rejected or mis-resolved.
trait Other {}
trait Mine {
    fn as_ref(&self) -> u32;
}
impl<T: Other> Mine for &mut T {
    fn as_ref(&self) -> u32 {
        7
    }
}

// the forwarding shape (CONVERT's AsRef for &mut T / &T)
trait Fwd<U: ?Sized> {
    fn as_mut2(&self) -> &U;
}
impl<T: ?Sized + Fwd<U>, U: ?Sized> Fwd<U> for &mut T {
    fn as_mut2(&self) -> &U {
        <T as Fwd<U>>::as_mut2(*self)
    }
}
impl<T: ?Sized + Fwd<U>, U: ?Sized> Fwd<U> for &T {
    fn as_mut2(&self) -> &U {
        <T as Fwd<U>>::as_mut2(*self)
    }
}

struct Opt<T>(Option<T>);
impl<T> Opt<T> {
    fn as_mut2(&self) -> Option<&T> {
        self.0.as_ref()
    }
}

fn first<T: Copy>(c: &mut Option<T>) -> bool {
    c.as_ref().is_some()
}

fn second<T: Copy>(c: &mut Opt<T>) -> bool {
    c.as_mut2().is_some()
}

fn third<T: Copy>(c: &Opt<T>) -> bool {
    c.as_mut2().is_some()
}

fn main() {
    let mut o: Option<u32> = Some(3);
    let mut p = Opt(Some(4u8));
    println!("{} {} {}", first(&mut o), second(&mut p), third(&p));
}
