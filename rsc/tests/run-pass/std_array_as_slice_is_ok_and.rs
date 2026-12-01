//@ milestone: M6
// G188: [T; N]::as_slice and as_mut_slice (a slice of the whole array, by
// ref and by mut ref, N = 0 included); G164: Result::is_ok_and and
// is_err_and (each closure called once, or not at all).
fn main() {
    let a = [3, 1, 2];
    let s = a.as_slice();
    println!("{:?} {} {:?}", s, s.len(), s.iter().max());
    let mut b = [5u8, 6, 7, 8];
    b.as_mut_slice()[1] = 60;
    b.as_mut_slice().reverse();
    println!("{:?} {:?}", b, b.as_slice().first());
    let e: [String; 0] = [];
    println!("{:?} {}", e.as_slice(), e.as_slice().is_empty());
    let w = [String::from("x"), String::from("yz")];
    println!("{:?}", w.as_slice().concat());
    let ok: Result<i32, String> = Ok(4);
    let err: Result<i32, String> = Err(String::from("bad"));
    let mut calls = 0;
    println!("{} {}", ok.clone().is_ok_and(|x| { calls += 1; x > 3 }), err.clone().is_ok_and(|x| { calls += 1; x > 3 }));
    println!("{} {}", ok.clone().is_err_and(|e| { calls += 10; e.is_empty() }), err.clone().is_err_and(|e| { calls += 10; e.len() == 3 }));
    println!("{} {}", "12".parse::<u8>().is_ok_and(|n| n == 12), "x".parse::<u8>().is_err_and(|_| true));
    println!("{}", calls);
}
