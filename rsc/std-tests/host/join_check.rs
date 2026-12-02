// Host-only: G38's join and concat against alloc's, by path: the strings
// and their capacities, for String, &str, Vec<T> and &[T] items. Built
// and run by ../run.sh.
use stdlite::slice::{SliceConcatExt, StrJoinExt};
use stdlite::string::String as SString;

fn main() {
    let mut n = 0;
    let pool = ["", "a", "bc", "déf", "🦀", "  "];
    for len in 0..5usize {
        for start in 0..pool.len() {
            let items: Vec<&str> = (0..len).map(|i| pool[(start + i * 2) % pool.len()]).collect();
            let sitems: Vec<SString> = items.iter().map(|s| SString::from(*s)).collect();
            let citems: Vec<String> = items.iter().map(|s| String::from(*s)).collect();
            for sep in ["", ", ", "€"] {
                let a = StrJoinExt::join(&sitems[..], sep);
                let b = citems.join(sep);
                assert_eq!((a.as_str(), a.capacity()), (b.as_str(), b.capacity()), "join {:?} {:?}", items, sep);
                let a = StrJoinExt::join(&items[..], sep);
                let b = items.join(sep);
                assert_eq!((a.as_str(), a.capacity()), (b.as_str(), b.capacity()));
                n += 2;
            }
            let a = SliceConcatExt::concat(&sitems[..]);
            let b = citems.concat();
            assert_eq!((a.as_str(), a.capacity()), (b.as_str(), b.capacity()));
            let a = SliceConcatExt::concat(&items[..]);
            let b = items.concat();
            assert_eq!((a.as_str(), a.capacity()), (b.as_str(), b.capacity()));
            // Vec<T> and &[T] items: their bytes
            let vb: Vec<stdlite::vec::Vec<u8>> = items
                .iter()
                .map(|s| {
                    let mut v = stdlite::vec::Vec::new();
                    for x in s.bytes() {
                        v.push(x);
                    }
                    v
                })
                .collect();
            let cb: Vec<Vec<u8>> = items.iter().map(|s| s.as_bytes().to_vec()).collect();
            let a = SliceConcatExt::concat(&vb[..]);
            let b = cb.concat();
            assert_eq!((a.as_slice(), a.capacity()), (&b[..], b.capacity()));
            let rs: Vec<&[u8]> = items.iter().map(|s| s.as_bytes()).collect();
            let a = SliceConcatExt::concat(&rs[..]);
            let b = rs.concat();
            assert_eq!((a.as_slice(), a.capacity()), (&b[..], b.capacity()));
            // join by &T and &[T], on Vec<T> and &[T] items; &String seps
            let a = StrJoinExt::join(&vb[..], &b'-');
            let b = cb.join(&b'-');
            assert_eq!((a.as_slice(), a.capacity()), (&b[..], b.capacity()));
            for sep in [&b""[..], &b"<>"[..]] {
                let a = StrJoinExt::join(&vb[..], sep);
                let b = cb.join(sep);
                assert_eq!((a.as_slice(), a.capacity()), (&b[..], b.capacity()), "join {:?} {:?}", items, sep);
                let a = StrJoinExt::join(&rs[..], sep);
                let b = rs.join(sep);
                assert_eq!((a.as_slice(), a.capacity()), (&b[..], b.capacity()));
            }
            let a = StrJoinExt::join(&rs[..], &0u8);
            let b = rs.join(&0u8);
            assert_eq!((a.as_slice(), a.capacity()), (&b[..], b.capacity()));
            let ssep = SString::from("::");
            let a = StrJoinExt::join(&sitems[..], &ssep);
            let b = citems.join("::");
            assert_eq!((a.as_str(), a.capacity()), (b.as_str(), b.capacity()));
            let a = StrJoinExt::join(&items[..], &ssep);
            assert_eq!((a.as_str(), a.capacity()), (b.as_str(), b.capacity()));
            n += 10;
        }
    }
    println!("join_check: {} cases", n);
}
