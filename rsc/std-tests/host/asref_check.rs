// Host-only: G70's AsRef and AsMut impls (std/str.rs, string.rs, slice.rs,
// vec.rs, boxed.rs, rc.rs) against core's and alloc's, by path, through
// generic functions bound as user code binds them, and the reference
// forwarding impls. Built and run by ../run.sh.
use stdlite::convert::{AsMut as SAsMut, AsRef as SAsRef};
use stdlite::string::String as SString;
use stdlite::vec::Vec as SVec;

fn len_s<S: SAsRef<str> + ?Sized>(s: &S) -> (usize, String) {
    let x = s.as_ref();
    (x.len(), x.to_string())
}

fn bytes_s<S: SAsRef<[u8]> + ?Sized>(s: &S) -> Vec<u8> {
    s.as_ref().to_vec()
}

fn zero_first<S: SAsMut<[u32]> + ?Sized>(s: &mut S) {
    if let Some(x) = s.as_mut().first_mut() {
        *x = 0;
    }
}

fn main() {
    let mut n = 0;
    for t in ["", "a", "héllo", "🦀 x"] {
        let st = SString::from(t);
        let ct = String::from(t);
        assert_eq!(len_s(t), (AsRef::<str>::as_ref(t).len(), t.to_string()));
        assert_eq!(len_s(&st), (AsRef::<str>::as_ref(&ct).len(), ct.clone()));
        assert_eq!(len_s(&&st), len_s(&st));
        assert_eq!(bytes_s(t), AsRef::<[u8]>::as_ref(t).to_vec());
        assert_eq!(bytes_s(&st), AsRef::<[u8]>::as_ref(&ct).to_vec());
        let mut m = SString::from(t);
        let ms: &mut str = SAsMut::<str>::as_mut(&mut m);
        ms.make_ascii_uppercase();
        assert_eq!(m.as_str(), t.to_ascii_uppercase());
        n += 6;
    }
    let mut v: SVec<u32> = SVec::new();
    v.push(5);
    v.push(6);
    let cv = vec![5u32, 6];
    assert_eq!(SAsRef::<[u32]>::as_ref(&v), AsRef::<[u32]>::as_ref(&cv));
    assert_eq!(SAsRef::<[u32]>::as_ref(v.as_slice()), AsRef::<[u32]>::as_ref(&cv[..]));
    assert_eq!(SAsRef::<SVec<u32>>::as_ref(&v).len(), AsRef::<Vec<u32>>::as_ref(&cv).len());
    zero_first(&mut v);
    zero_first(v.as_mut_slice());
    zero_first(&mut &mut v);
    assert_eq!(v[0], 0);
    let b = stdlite::boxed::Box::new(9u8);
    assert_eq!(*SAsRef::<u8>::as_ref(&b), *AsRef::<u8>::as_ref(&Box::new(9u8)));
    let r = stdlite::rc::Rc::new(4i64);
    assert_eq!(*SAsRef::<i64>::as_ref(&r), 4);
    println!("asref_check: {} cases", n + 7);
}
