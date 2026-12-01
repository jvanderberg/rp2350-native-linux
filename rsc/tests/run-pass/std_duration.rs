//@ milestone: M6
//@ std-lite: oracle-only
// G141: std::time::Duration as event_sim (rsc/tests/ports) uses it, and
// core 1.97's Debug under width, precision, fill, sign and rounding.
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::time::Duration;

fn main() {
    let mut t = Duration::ZERO;
    for gap in [6609u64, 3295, 3032, 15187] {
        t += Duration::from_millis(gap);
        print!("{:?} ", t);
    }
    println!();
    let close = Duration::from_secs(60 * 50);
    let waits = [Duration::from_millis(15_732), Duration::from_micros(92_044_000), Duration::ZERO, Duration::from_nanos(1_500)];
    let total: Duration = waits.iter().sum();
    println!("total {:?}, mean {:.1?}, longest {:?}, close {:>9?}", total, total / waits.len() as u32, waits.iter().max().unwrap(), close);
    println!("[{:>9?}] [{:<9?}] [{:^9?}] [{:*>12.3?}] [{:+?}] [{:.0?}] [{:.12?}]", Duration::from_millis(40), Duration::from_millis(40), Duration::from_millis(40), Duration::new(2, 5_000_000), Duration::from_micros(7), Duration::from_millis(2500), Duration::from_nanos(1));
    println!("ties: {:.0?} {:.0?} {:.1?} {:.1?} {:?}", Duration::from_millis(500), Duration::from_millis(1500), Duration::from_millis(250), Duration::from_millis(350), Duration::MAX);
    let mut heap = BinaryHeap::new();
    for (i, ms) in [300u64, 100, 200, 100].iter().enumerate() {
        heap.push(Reverse((Duration::from_millis(*ms), i)));
    }
    let order: Vec<String> = std::iter::from_fn(|| heap.pop().map(|Reverse((d, i))| format!("{}@{:?}", i, d))).collect();
    println!("{}", order.join(" "));
    let busy = Duration::new(2758, 500_000_000);
    println!("util {:.1}%, {}s + {}ms, {:?} {:?} {:?}", busy.as_secs_f64() / 3686.166 * 100.0, busy.as_secs(), busy.subsec_millis(), busy.checked_sub(close), close.checked_sub(busy), busy.saturating_sub(close));
    println!("{:?} {:?} {:?} {:?}", busy * 3, busy / 7, busy.abs_diff(close), Duration::from_mins(90).checked_add(Duration::from_hours(1)));
    println!("{} {}", busy < close, Duration::from_secs(1) == Duration::from_millis(1000));
}
