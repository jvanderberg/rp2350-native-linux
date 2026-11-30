// wrong-output (std): StepBy has no fold (core's spec_fold), so last() and count() go
// through next(), whose first item is iter.nth(0); core's fold takes the first item with
// iter.next(). Over Rev<Take<..>> with take(0) the two differ: nth(0) is Take::nth_back(0),
// which drains the inner iterator (core's does too), next() is Take::next_back, which calls
// nothing. rustc prints "r 0"; rsc prints fx 5, 4, 3, 2, 1 first. The same with .last()
// and step_by(3); .next() and take(2) agree.
fn main() {
    let w: Vec<u16> = vec![1, 2, 3, 4, 5];
    println!("r {:?}", w.iter().map(|x| { println!("fx {}", x); x }).take(0).rev().step_by(2).count());
}
