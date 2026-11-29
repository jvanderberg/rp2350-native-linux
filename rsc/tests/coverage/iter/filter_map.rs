//@ rank: 2
//@ item: filter_map
//@ src: std
fn main() {
    let strs = ["1", "two", "3", "", "5"];
    let nums: Vec<i32> = strs.iter().filter_map(|s| s.parse().ok()).collect();
    println!("{:?}", nums);
    let opts = vec![Some(1), None, Some(3)];
    let vals: Vec<i32> = opts.into_iter().flatten().collect();
    println!("{:?}", vals);
}
